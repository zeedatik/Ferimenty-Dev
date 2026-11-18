//! Etapa `assemble`: arma el `RenderPlan` (render-plan) y lo entrega al `VideoAssembler`. Versionado
//! `video_vN.mp4` autoincremental; una sola pasada final. No toma puerta de recurso pesado (CPU).

use crate::core::{Ctx, Outcome};
use crate::stages::{issue, validation};
use ferimenty_domain::logic::hash::{audio_is_stale, png_is_stale};
use ferimenty_domain::logic::state;
use ferimenty_domain::{FerimentyError, PipelineState, Project, Stage};
use ferimenty_ports::{AssembleRequest, ProgressSink};
use ferimenty_render_plan as rp;
use ferimenty_scene::COMPILER_VERSION;
use serde_json::json;
use tokio::sync::mpsc;

struct ChanSink(mpsc::UnboundedSender<(u32, u32, String)>);

impl ProgressSink for ChanSink {
    fn emit(&self, step: u32, total: u32, message: &str) {
        let _ = self.0.send((step, total, message.to_string()));
    }
}

fn next_video_number(names: &[String]) -> u32 {
    names
        .iter()
        .filter_map(|n| {
            let rest = n.strip_prefix("video_v")?;
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse::<u32>().ok()
        })
        .max()
        .unwrap_or(0)
        + 1
}

pub(crate) async fn run(ctx: &Ctx, p: &mut Project) -> Result<Outcome, FerimentyError> {
    let inner = &ctx.inner;
    if p.beats.is_empty() {
        return Err(validation(vec![issue(
            "no_beats",
            "/beats",
            "el proyecto no tiene beats",
            None,
        )]));
    }
    // Todo beat necesita audio y PNG vigentes: un MP4 con artefactos obsoletos se desincroniza.
    let tts_version = inner.d.tts.version();
    let mut problems = Vec::new();
    for (i, b) in p.beats.iter().enumerate() {
        let path = format!("/beats/{i}");
        match (&b.audio, b.escena.as_ref().and_then(|e| e.png.as_ref())) {
            (None, _) => problems.push(issue(
                "missing_audio",
                &path,
                format!("{} no tiene audio", b.id),
                Some("ejecuta la etapa voice"),
            )),
            (_, None) => problems.push(issue(
                "missing_scene",
                &path,
                format!("{} no tiene PNG de escena", b.id),
                Some("ejecuta la etapa scenes"),
            )),
            _ => {
                if audio_is_stale(b, &p.ajustes, &tts_version) {
                    problems.push(issue(
                        "stale_audio",
                        &path,
                        format!("el audio de {} está obsoleto", b.id),
                        Some("regenera el audio del beat"),
                    ));
                }
                if png_is_stale(b, &p.ajustes, COMPILER_VERSION) {
                    problems.push(issue(
                        "stale_scene",
                        &path,
                        format!("el PNG de {} está obsoleto", b.id),
                        Some("regenera la escena del beat"),
                    ));
                }
            }
        }
    }
    if !problems.is_empty() {
        return Err(validation(problems));
    }

    let mut inputs = Vec::with_capacity(p.beats.len());
    for b in &p.beats {
        let (audio, sc) = (
            b.audio.as_ref().expect("validado"),
            b.escena.as_ref().expect("validado"),
        );
        let png = sc.png.as_ref().expect("validado");
        inputs.push(rp::BeatInput {
            beat_id: b.id.to_string(),
            png: inner.path(&p.id, &png.ruta).await?,
            wav: inner.path(&p.id, &audio.ruta).await?,
            png_sha256: png.sha256.clone(),
            wav_sha256: audio.sha256.clone(),
            audio_duration_s: audio.duracion_real_seg,
            words: audio.palabras.clone(),
            fx: rp::ClipFx::from_scene(
                &sc.spec.camera,
                sc.spec.transition_in.kind,
                sc.spec.framing.as_ref(),
            ),
        });
    }
    let renders = inner.d.artifacts.list_renders(&p.id).await?;
    let n = next_video_number(&renders.iter().map(|r| r.nombre.clone()).collect::<Vec<_>>());
    let out_rel = format!("renders/video_v{n}.mp4");
    let out_mp4 = inner.path(&p.id, &out_rel).await?;
    let ass_rel = format!("work/video_v{n}.ass");
    let ass_path = inner.path(&p.id, &ass_rel).await?;

    let built = rp::build_plan(rp::PlanInput {
        aspect: p.ajustes.estilo.aspecto,
        fps: inner.cfg.fps,
        beats: inputs,
        incluir_subtitulos: p.ajustes.incluir_subtitulos,
        partes_video: p.ajustes.partes_video,
        caption_style: rp::CaptionStyle::default(),
        ass_path: ass_path.clone(),
        fonts_dir: None,
    });
    for w in &built.warnings {
        ctx.warn(Stage::Assemble, "timing", w.clone()).await;
    }
    if let Some(ass) = &built.ass {
        inner
            .d
            .artifacts
            .put_bytes(&p.id, &ass_rel, ass.as_bytes())
            .await?;
    }

    let (tx, mut rx) = mpsc::unbounded_channel();
    let sink = ChanSink(tx);
    let req = AssembleRequest {
        plan: built.plan,
        out_mp4,
    };
    let work = async move {
        let r = inner.d.assembler.assemble(req, &sink, &ctx.cancel).await;
        drop(sink);
        r
    };
    let drain = async {
        while let Some((step, total, msg)) = rx.recv().await {
            ctx.progress(Stage::Assemble, step, total, msg, None).await;
        }
    };
    let (res, ()) = tokio::join!(work, drain);
    let res = res?;
    if res.report["audio_present"] == json!(false) {
        ctx.warn(
            Stage::Assemble,
            "no_audio",
            "el video ensamblado no tiene pista de audio",
        )
        .await;
    }

    // Estado: primer MP4 -> ENSAMBLADO; re-ensamblado con ediciones desde el último MP4 -> EDITADO.
    let edited = match inner.last_assembled_version(&p.id).await {
        Some(v) => p.version > v,
        None => false,
    };
    let to = if p.estado == PipelineState::ImagenesListas {
        PipelineState::Ensamblado
    } else {
        state::state_after_assemble(edited)
    };
    ctx.change_state(p, to).await?;
    inner.save(p).await?;
    Ok(Outcome::done(json!({
        "video": out_rel,
        "duration_s": res.duration_s,
        "parts": res.parts.iter().map(|x| x.display().to_string()).collect::<Vec<_>>(),
        "report": res.report,
        "assembled_version": p.version,
    })))
}
