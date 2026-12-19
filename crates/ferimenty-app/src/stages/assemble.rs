//! Etapa `assemble`: arma el `RenderPlan` (render-plan) y lo entrega al `VideoAssembler`. Versionado
//! `video_vN.mp4` autoincremental; una sola pasada final. No toma puerta de recurso pesado (CPU).

use crate::core::{Ctx, Outcome};
use crate::stages::scenes::{editorial_title, tokens_for};
use crate::stages::{issue, validation};
use crate::tags;
use ferimenty_domain::logic::hash::{audio_is_stale, png_is_stale};
use ferimenty_domain::logic::state;
use ferimenty_domain::{
    CameraMove, FerimentyError, PipelineState, Project, RenderEngine, SceneOrigin, Stage,
};
use ferimenty_ports::{
    AssembleRequest, AssembleResult, ExportFormat, ExportVideos, MotionRequest, ProgressSink,
};
use ferimenty_render_plan as rp;
use ferimenty_scene::{AssetCatalog, COMPILER_VERSION, compile_to_html_with_title};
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
            motion: None,
            fx: rp::ClipFx::from_scene(
                &sc.spec.camera,
                sc.spec.transition_in.kind,
                sc.spec.framing.as_ref(),
            ),
        });
    }
    Ok(inputs)
}

/// Secuencia de fotogramas que el motor `animated_html` debe tener lista antes de codificar un clip.
pub(crate) struct PendingMotion {
    /// Índice del beat (y del clip) en el plan.
    index: usize,
    beat_id: String,
    html: String,
    frames: u32,
    dir: PathBuf,
    size: (u32, u32),
}

const MOTION_DONE: &str = ".complete";

async fn voice_bytes(path: &std::path::Path) -> Vec<u8> {
    if tokio::fs::metadata(path)
        .await
        .is_ok_and(|m| m.len() <= 24 * 1024 * 1024)
    {
        return tokio::fs::read(path).await.unwrap_or_default();
    }
    Vec::new()
}

// Un gesto de soltar narrado puede no tener representación en el catálogo.
fn releases_object(text: &str) -> bool {
    text.to_lowercase()
        .split(|c: char| !c.is_alphabetic())
        .any(|w| {
            matches!(
                w,
                "suelta"
                    | "soltó"
                    | "deja"
                    | "dejó"
                    | "guarda"
                    | "guardó"
                    | "pierde"
                    | "perdió"
                    | "arroja"
                    | "arrojó"
                    | "tira"
                    | "tiró"
            )
        })
}

fn shot_links(p: &Project, frames: &[u32], fps: u32, limit: u32) -> Vec<rp::continuity::Cut> {
    let shots = p
        .beats
        .iter()
        .zip(frames)
        .map(|(beat, &n)| {
            let scene = beat.escena.as_ref()?;
            if beat.active_split().is_some()
                || n > limit
                || n == 0
                || (scene.spec.props.is_empty() && releases_object(&beat.texto_narracion))
                || !matches!(scene.origen, SceneOrigin::Llm | SceneOrigin::Plantilla)
                || scene.direction.as_ref().is_some_and(|d| {
                    d.user_note.is_some()
                        || d.data_point.is_some()
                        || d.visual_action
                            .as_ref()
                            .is_some_and(|a| a.source == ferimenty_domain::ActionSource::User)
                })
            {
                return None;
            }
            Some(rp::continuity::Shot {
                scene: &scene.spec,
                names: &beat.personajes_presentes,
                seconds: n as f32 / fps as f32,
            })
        })
        .collect::<Vec<_>>();
    rp::continuity::link_shots(&shots)
}

fn compile_motion(
    cut: &rp::continuity::Cut,
    wav: &[u8],
    p: &Project,
    tokens: &ferimenty_scene::StyleTokens,
    i: usize,
    frames: u32,
    fps: u32,
) -> Result<(String, (u32, u32)), FerimentyError> {
    let beat = &p.beats[i];
    let scene = beat
        .escena
        .as_ref()
        .ok_or_else(|| FerimentyError::NotFound(beat.id.to_string()))?;
    let mut adjusted;
    let spec = if cut.linked()
        && cut.source() != i
        && let Some(base) = &p.beats[cut.source()].escena
    {
        adjusted = scene.spec.clone();
        cut.apply(&base.spec, &mut adjusted);
        &adjusted
    } else {
        &scene.spec
    };
    let catalog = AssetCatalog::embedded();
    let size = p.ajustes.estilo.size();
    let show_title = editorial_title(
        i == 0,
        beat,
        spec,
        scene.direction.as_ref(),
        scene.origen == SceneOrigin::Manual,
    );
    let compiled = compile_to_html_with_title(spec, tokens, catalog, size, show_title);
    let mut plan = rp::motion_for_spec(
        spec,
        frames as f32 / fps as f32,
        scene
            .direction
            .as_ref()
            .and_then(|d| d.visual_action.as_ref()),
    );
    if scene.spec.art.is_none()
        && !scene.spec.cast.is_empty()
        && let Some(audio) = &beat.audio
    {
        plan.sync_voice(wav, &audio.palabras, beat.emocion);
    }
    cut.time(&mut plan);
    let html = rp::animate_html(&compiled.html, &plan);
    Ok((html, compiled.expected_size))
}

pub(crate) async fn preview_motion(
    app: &crate::core::App,
    id: &ferimenty_domain::ProjectId,
    beat: &ferimenty_domain::BeatId,
    options: ferimenty_ports::PreviewOptions,
) -> Result<ferimenty_ports::MotionPreview, FerimentyError> {
    let ferimenty_ports::PreviewOptions {
        compare_detail,
        times,
        max_px,
        contacts,
        actors,
    } = options;
    let inner = &app.inner;
    let mut p = inner.load(id).await?;
    let i = p
        .beats
        .iter()
        .position(|b| &b.id == beat)
        .ok_or_else(|| FerimentyError::NotFound(beat.to_string()))?;
    let bad = |msg: &str| validation(vec![issue("preview_unavailable", "/times", msg, None)]);
    if p.ajustes.render_engine != RenderEngine::AnimatedHtml || p.beats[i].active_split().is_some()
    {
        return Err(bad(
            "se requiere animated_html y una escena sin corte interno",
        ));
    }
    if contacts.iter().any(|c| c.interval[0] > c.interval[1]) {
        return Err(bad("intervalo de contacto invertido"));
    }
    let secs = p.beats[..=i]
        .iter()
        .map(|b| {
            b.audio
                .as_ref()
                .map(|a| a.duracion_real_seg)
                .ok_or_else(|| bad("genera primero la voz para sincronizar los fotogramas"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let fps = inner.cfg.fps.max(1);
    // Incluir los planos posteriores ya sonorizados para que la vista previa
    // recorra la misma porción de la trayectoria que la exportación.
    let mut secs = secs;
    secs.extend(
        p.beats[i + 1..]
            .iter()
            .map_while(|b| b.audio.as_ref().map(|a| a.duracion_real_seg)),
    );
    let all_frames = rp::snap_frames(&secs, fps);
    let links = shot_links(&p, &all_frames, fps, inner.cfg.motion_max_frames);
    let frames = all_frames[i];
    if frames > inner.cfg.motion_max_frames {
        return Err(bad(
            "esta escena supera el límite de animación y se exportaría estática",
        ));
    }
    let tokens = tokens_for(&p.ajustes.estilo)?;
    let wav = if let Some(audio) = &p.beats[i].audio {
        voice_bytes(&inner.path(id, &audio.ruta).await?).await
    } else {
        Vec::new()
    };
    let baseline = if compare_detail {
        if times.len() > 4 {
            return Err(bad("máximo cuatro instantes para la comparación"));
        }
        let get_rig = |project: &mut Project| {
            project.beats[i]
                .escena
                .as_mut()?
                .spec
                .art
                .as_mut()?
                .motion
                .as_mut()?
                .rig
                .as_mut()
                .and_then(|r| r.as_object_mut())
                .map(|r| {
                    r.insert("hide_titles".into(), json!(true));
                    let original = r.clone();
                    for field in ["eyes", "landmarks", "parallax"] {
                        r.remove(field);
                    }
                    original
                })
        };
        let original = get_rig(&mut p).ok_or_else(|| bad("la comparación requiere motion.rig"))?;
        let (html, _) = compile_motion(&links[i], &wav, &p, &tokens, i, frames, fps)?;
        if let Some(motion) = p.beats[i]
            .escena
            .as_mut()
            .and_then(|s| s.spec.art.as_mut())
            .and_then(|a| a.motion.as_mut())
        {
            motion.rig = Some(serde_json::Value::Object(original));
        }
        Some(html)
    } else {
        None
    };
    let samples: Vec<u32> = times
        .iter()
        .map(|t| ((t * f64::from(frames)).floor() as u32).min(frames - 1))
        .collect();
    let (html, size) = compile_motion(&links[i], &wav, &p, &tokens, i, frames, fps)?;
    let assets_dir = inner.path(id, "assets").await?;
    let _guard = inner.gate(tags::CHROMIUM).await?;
    let base = if let Some(html) = baseline {
        Some(
            inner
                .d
                .motion
                .preview_motion(ferimenty_ports::MotionPreviewRequest {
                    html,
                    size,
                    assets_dir: assets_dir.clone(),
                    fps,
                    frames,
                    samples: samples.clone(),
                    max_px,
                    contacts: vec![],
                    actors: vec![],
                })
                .await?,
        )
    } else {
        None
    };
    let mut preview = inner
        .d
        .motion
        .preview_motion(ferimenty_ports::MotionPreviewRequest {
            html,
            size,
            assets_dir,
            fps,
            frames,
            samples,
            max_px,
            contacts,
            actors,
        })
        .await?;
    if let Some(base) = base {
        if base.frames.len() != preview.frames.len() {
            return Err(bad("comparación incompleta"));
        }
        preview.frames = base
            .frames
            .into_iter()
            .zip(preview.frames)
            .flat_map(|(a, b)| [a, b])
            .collect();
        preview.report["image_order"] = json!(["base", "animated"]);
        preview.report["titles_hidden_for_comparison"] = json!(true);
    }
    preview.report["spec_hash"] = json!(p.beats[i].escena.as_ref().map(|s| &s.spec_hash));
    preview.report["project_revision"] = json!(p.version);
    Ok(preview)
}

/// Motor `animated_html`: compila cada escena a su HTML animado y deja en `inputs` la secuencia que
/// FFmpeg debe codificar. Los beats con segundo plano y los más largos que `motion_max_frames` usan
/// el clip estático. La captura se hace después, solo para los clips que no estén en caché.
async fn prepare_motion(
    ctx: &Ctx,
    p: &Project,
    inputs: &mut [rp::BeatInput],
    base: &str,
) -> Result<Vec<PendingMotion>, FerimentyError> {
    if p.ajustes.render_engine != RenderEngine::AnimatedHtml {
        return Ok(Vec::new());
    }
    let inner = &ctx.inner;
    let fps = inner.cfg.fps.max(1);
    let secs: Vec<f32> = inputs.iter().map(|b| b.audio_duration_s).collect();
    let frames = rp::snap_frames(&secs, fps);

    let tokens = tokens_for(&p.ajustes.estilo)?;
    let links = shot_links(p, &frames, fps, inner.cfg.motion_max_frames);
    let mut pending = Vec::new();
    for (i, beat) in p.beats.iter().enumerate() {
        if beat.active_split().is_some() {
            continue;
        }
        let Some(_) = beat.escena.as_ref() else {
            continue;
        };
        if frames[i] > inner.cfg.motion_max_frames {
            ctx.warn(
                Stage::Assemble,
                "motion_too_long",
                format!(
                    "{} dura {} fotogramas (máximo {}): usa el clip de imagen estática",
                    beat.id, frames[i], inner.cfg.motion_max_frames
                ),
            )
            .await;
            continue;
        }
        let (html, size) = compile_motion(
            &links[i],
            &voice_bytes(&inputs[i].wav).await,
            p,
            &tokens,
            i,
            frames[i],
            fps,
        )?;
        let tag = rp::motion_tag(&html, size, fps);
        let dir = inner.path(&ctx.pid, &format!("{base}/{i}")).await?;
        inputs[i].motion = Some(rp::MotionInput {
            frames_dir: dir.clone(),
            tag,
        });
        pending.push(PendingMotion {
            index: i,
            beat_id: beat.id.to_string(),
            html,
            frames: frames[i],
            dir,
            size,
        });
    }
    Ok(pending)
}

async fn cleanup_motion(pending: &[PendingMotion]) {
    for pm in pending {
        let _ = tokio::fs::remove_dir_all(&pm.dir).await;
    }
}

/// Captura los fotogramas que faltan. Devuelve los beats cuya captura falló (se codifican con el
/// clip estático); la cancelación se propaga.
async fn capture_motion(
    ctx: &Ctx,
    req: &AssembleRequest,
    pending: &[PendingMotion],
    assets_dir: &std::path::Path,
    progress: (u32, u32),
) -> Result<Vec<usize>, FerimentyError> {
    let inner = &ctx.inner;
    let mut guard = None;
    let mut failed = Vec::new();
    let (index, count) = progress;
    let scenes = pending.len() as u32;
    for (n, pm) in pending.iter().enumerate() {
        if ctx.cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        if pm.dir.join(MOTION_DONE).is_file()
            || inner.d.assembler.clip_is_cached(req, pm.index).await
        {
            continue;
        }
        if guard.is_none() {
            guard = Some(inner.gate(tags::CHROMIUM).await?);
        }
        let (tx, mut rx) = mpsc::unbounded_channel();
        let sink = ChanSink(tx);
        let motion_req = MotionRequest {
            html: pm.html.clone(),
            assets_dir: assets_dir.to_path_buf(),
            width: pm.size.0,
            height: pm.size.1,
            fps: inner.cfg.fps.max(1),
            frames: pm.frames,
            out_dir: pm.dir.clone(),
        };
        let work = async {
            let r = inner
                .d
                .motion
                .capture_frames(motion_req, &sink, &ctx.cancel)
                .await;
            drop(sink);
            r
        };
        let drain = async {
            while let Some((_, _, msg)) = rx.recv().await {
                ctx.progress(
                    Stage::Assemble,
                    index * scenes + n as u32,
                    count * scenes,
                    format!("escena {}: {msg}", pm.beat_id),
                    None,
                )
                .await;
            }
        };
        let (res, ()) = tokio::join!(work, drain);
        match res {
            Ok(r) => {
                if r.frames > 1 && r.distinct_frames <= 1 {
                    ctx.warn(
                        Stage::Assemble,
                        "motion_static",
                        format!(
                            "{}: la escena animada no cambia entre fotogramas",
                            pm.beat_id
                        ),
                    )
                    .await;
                }
                let _ = tokio::fs::write(pm.dir.join(MOTION_DONE), b"ok").await;
            }
            Err(FerimentyError::Cancelled) => return Err(FerimentyError::Cancelled),
            Err(e) => {
                ctx.warn(
                    Stage::Assemble,
                    "motion_failed",
                    format!("{}: {e}; se usa la imagen estática", pm.beat_id),
                )
                .await;
                let _ = tokio::fs::remove_dir_all(&pm.dir).await;
                failed.push(pm.index);
            }
        }
    }
    drop(guard);
    Ok(failed)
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
    mut inputs: Vec<rp::BeatInput>,
    output: &Output,
    progress: (u32, u32),
    pending: &[PendingMotion],
) -> Result<AssembleResult, FerimentyError> {
    let inner = &ctx.inner;
    let out_mp4 = inner.path(&ctx.pid, &output.video).await?;
    let ass_path = inner.path(&ctx.pid, &output.ass).await?;
    let build = |beats: Vec<rp::BeatInput>| {
        rp::build_plan(rp::PlanInput {
            aspect: output.format.aspecto,
            resolution: output.format.resolucion,
            fps: inner.cfg.fps,
            beats,
            incluir_subtitulos: output.subtitles,
            brand_watermark: inner.cfg.brand_watermark,
            partes_video: output.parts,
            caption_style: rp::CaptionStyle::default(),
            ass_path: ass_path.clone(),
            fonts_dir: None,
        })
    };
    let mut built = build(inputs.clone());
    if !pending.is_empty() {
        let assets_dir = inner.path(&ctx.pid, "assets").await?;
        let _ = tokio::fs::create_dir_all(&assets_dir).await;
        let probe = AssembleRequest {
            plan: built.plan.clone(),
            out_mp4: out_mp4.clone(),
        };
        let failed = capture_motion(ctx, &probe, pending, &assets_dir, progress).await?;
        if !failed.is_empty() {
            for i in failed {
                inputs[i].motion = None;
            }
            built = build(inputs);
        }
    }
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
    let mut inputs = source_inputs(ctx, p).await?;
    let motion_base = format!("work/motion/{}", ctx.job_id);
    let pending = prepare_motion(ctx, p, &mut inputs, &motion_base).await?;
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
    let res = render(ctx, inputs, &output, (0, 1), &pending).await;
    cleanup_motion(&pending).await;
    let res = res?;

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
    let mut inputs = source_inputs(ctx, p).await?;
    let subtitles = request
        .incluir_subtitulos
        .unwrap_or(p.ajustes.incluir_subtitulos);
    // Los fotogramas del motor animado son temporales por trabajo; los clips ya codificados viven
    // en la caché `.clips` de cada resolución (su clave incluye la etiqueta de movimiento).
    let motion_base = format!("work/motion/{}", ctx.job_id);
    let pending = match prepare_motion(ctx, p, &mut inputs, &motion_base).await {
        Ok(pending) => pending,
        Err(e) => return Err(e),
    };
    let mut staged = Vec::new();
    let result = render_exports(ctx, p, request, &inputs, subtitles, &mut staged, &pending).await;
    cleanup_motion(&pending).await;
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
    pending: &[PendingMotion],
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
        let result = render(ctx, beats, &output, (index as u32, count), pending).await?;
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
