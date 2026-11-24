//! Etapa `assemble`: arma el `RenderPlan` (render-plan) y lo entrega al `VideoAssembler`. Versionado
//! `video_vN.mp4` autoincremental; una sola pasada final. No toma puerta de recurso pesado (CPU).

use crate::core::{Ctx, Outcome};
use crate::stages::{issue, validation};
use ferimenty_domain::logic::hash::{audio_is_stale, png_is_stale};
use ferimenty_domain::logic::state;
use ferimenty_domain::{CameraMove, FerimentyError, PipelineState, Project, Stage};
use ferimenty_ports::{AssembleRequest, AssembleResult, ExportFormat, ExportVideos, ProgressSink};
use ferimenty_render_plan as rp;
use ferimenty_scene::COMPILER_VERSION;
use serde_json::json;
use std::path::PathBuf;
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

async fn source_inputs(ctx: &Ctx, p: &Project) -> Result<Vec<rp::BeatInput>, FerimentyError> {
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
        if let Some((split, _)) = b.active_split()
            && split
                .scene_after
                .as_ref()
                .and_then(|s| s.png.as_ref())
                .is_none()
        {
            problems.push(issue(
                "missing_scene",
                &path,
                format!("{} no tiene PNG para el segundo plano", b.id),
                Some("ejecuta la etapa scenes"),
            ));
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
        let second = if let Some((split, cut_sec)) = b.active_split() {
            let shot = split.scene_after.as_ref().expect("validado");
            let png = shot.png.as_ref().expect("validado");
            Some(rp::SecondImage {
                png: inner.path(&p.id, &png.ruta).await?,
                png_sha256: png.sha256.clone(),
                cut_sec,
                fx: rp::ClipFx::from_scene(
                    &shot.spec.camera,
                    ferimenty_domain::TransitionKind::Cut,
                    shot.spec.framing.as_ref(),
                ),
            })
        } else {
            None
        };
        inputs.push(rp::BeatInput {
            beat_id: b.id.to_string(),
            png: inner.path(&p.id, &png.ruta).await?,
            wav: inner.path(&p.id, &audio.ruta).await?,
            png_sha256: png.sha256.clone(),
            wav_sha256: audio.sha256.clone(),
            audio_duration_s: audio.duracion_real_seg,
            words: audio.palabras.clone(),
            second,
            fx: rp::ClipFx::from_scene(
                &sc.spec.camera,
                sc.spec.transition_in.kind,
                sc.spec.framing.as_ref(),
            ),
        });
    }
    Ok(inputs)
}

struct Output {
    format: ExportFormat,
    parts: u32,
    subtitles: bool,
    video: String,
    ass: String,
}

async fn render(
    ctx: &Ctx,
    inputs: Vec<rp::BeatInput>,
    output: &Output,
    progress: (u32, u32),
) -> Result<AssembleResult, FerimentyError> {
    let inner = &ctx.inner;
    let out_mp4 = inner.path(&ctx.pid, &output.video).await?;
    let ass_path = inner.path(&ctx.pid, &output.ass).await?;
    let built = rp::build_plan(rp::PlanInput {
        aspect: output.format.aspecto,
        resolution: output.format.resolucion,
        fps: inner.cfg.fps,
        beats: inputs,
        incluir_subtitulos: output.subtitles,
        partes_video: output.parts,
        caption_style: rp::CaptionStyle::default(),
        ass_path,
        fonts_dir: None,
    });
    for w in &built.warnings {
        ctx.warn(Stage::Assemble, "timing", w.clone()).await;
    }
    if let Some(ass) = &built.ass {
        inner
            .d
            .artifacts
            .put_bytes(&ctx.pid, &output.ass, ass.as_bytes())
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
        let (index, count) = progress;
        while let Some((step, total, msg)) = rx.recv().await {
            ctx.progress(
                Stage::Assemble,
                index * total + step,
                count * total,
                msg,
                None,
            )
            .await;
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
    Ok(res)
}

pub(crate) async fn run(ctx: &Ctx, p: &mut Project) -> Result<Outcome, FerimentyError> {
    let inner = &ctx.inner;
    let inputs = source_inputs(ctx, p).await?;
    let renders = inner.d.artifacts.list_renders(&p.id).await?;
    let n = next_video_number(&renders.iter().map(|r| r.nombre.clone()).collect::<Vec<_>>());
    let output = Output {
        format: ExportFormat {
            aspecto: p.ajustes.estilo.aspecto,
            resolucion: p.ajustes.estilo.resolucion,
        },
        parts: p.ajustes.partes_video,
        subtitles: p.ajustes.incluir_subtitulos,
        video: format!("renders/video_v{n}.mp4"),
        ass: format!("work/video_v{n}.ass"),
    };
    let res = render(ctx, inputs, &output, (0, 1)).await?;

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
        "video": output.video,
        "duration_s": res.duration_s,
        "parts": res.parts.iter().map(|x| x.display().to_string()).collect::<Vec<_>>(),
        "report": res.report,
        "assembled_version": p.version,
    })))
}

pub(crate) async fn export(
    ctx: &Ctx,
    p: &Project,
    request: ExportVideos,
) -> Result<Outcome, FerimentyError> {
    let inputs = source_inputs(ctx, p).await?;
    let subtitles = request
        .incluir_subtitulos
        .unwrap_or(p.ajustes.incluir_subtitulos);
    let mut staged = Vec::new();
    let result = render_exports(ctx, p, request, &inputs, subtitles, &mut staged).await;
    // El MP4 de trabajo sobra una vez publicado el enlace; los clips de `.clips` se conservan para
    // que la próxima exportación del mismo formato reutilice las escenas que no cambiaron.
    for path in staged {
        let _ = tokio::fs::remove_file(path).await;
    }
    result
}

async fn render_exports(
    ctx: &Ctx,
    p: &Project,
    request: ExportVideos,
    inputs: &[rp::BeatInput],
    subtitles: bool,
    staged: &mut Vec<PathBuf>,
) -> Result<Outcome, FerimentyError> {
    let count = request.formatos.len() as u32;
    let mut files = Vec::new();
    let mut output_files = Vec::new();
    for (index, format) in request.formatos.into_iter().enumerate() {
        let (width, height) = format.size();
        let name = format!("export_{width}x{height}_{}.mp4", ctx.job_id);
        // Una carpeta por resolución: su caché de clips sobrevive entre exportaciones.
        let work = format!("work/exports/{width}x{height}");
        let output = Output {
            format,
            parts: 1,
            subtitles,
            video: format!("{work}/{name}"),
            ass: format!("{work}/{width}x{height}.ass"),
        };
        let mut beats = inputs.to_vec();
        if format.aspecto != p.ajustes.estilo.aspecto {
            for beat in &mut beats {
                beat.fx.movement = CameraMove::None;
                if let Some(second) = &mut beat.second {
                    second.fx.movement = CameraMove::None;
                }
            }
        }
        let result = render(ctx, beats, &output, (index as u32, count)).await?;
        staged.extend(result.parts.iter().cloned());
        let [source] = result.parts.as_slice() else {
            return Err(FerimentyError::Internal(
                "La exportación debe producir exactamente un MP4".into(),
            ));
        };
        let dest = ctx.inner.path(&ctx.pid, &format!("renders/{name}")).await?;
        files.push((source.clone(), dest));
        output_files.push(json!({
            "nombre": name,
            "aspecto": format.aspecto,
            "resolucion": { "ancho": width, "alto": height },
            "clips_total": result.report["clips_total"],
            "clips_reused": result.report["clips_reused"],
        }));
    }
    if ctx.cancelled() {
        return Ok(Outcome::canceled());
    }
    publish_exports(files).await?;
    Ok(Outcome::done(
        json!({"exportaciones": output_files, "incluir_subtitulos": subtitles}),
    ))
}

async fn publish_exports(files: Vec<(PathBuf, PathBuf)>) -> Result<(), FerimentyError> {
    let mut published: Vec<PathBuf> = Vec::new();
    for (source, dest) in files {
        // Un enlace dentro del directorio del proyecto publica el archivo completo sin reemplazar.
        if let Err(error) = tokio::fs::hard_link(&source, &dest).await {
            for path in published {
                let _ = tokio::fs::remove_file(path).await;
            }
            return Err(FerimentyError::Internal(format!("exportación: {error}")));
        }
        published.push(dest);
    }
    Ok(())
}
