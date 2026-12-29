//! Etapa `assemble`: arma el `RenderPlan` (render-plan) y lo entrega al `VideoAssembler`. Versionado
//! `video_vN.mp4` autoincremental; una sola pasada final. No toma puerta de recurso pesado (CPU).

use crate::core::{Ctx, Outcome};
use crate::stages::scenes::{editorial_title, tokens_for};
use crate::stages::{issue, validation};
use crate::tags;
use ferimenty_domain::logic::hash::{audio_is_stale, png_is_stale};
use ferimenty_domain::logic::state;
use ferimenty_domain::{
    Beat, CameraMove, FerimentyError, PipelineState, Project, RenderEngine, SceneDirection,
    SceneOrigin, SceneState, Stage,
};
use ferimenty_ports::{
    AssembleRequest, AssembleResult, ExportFormat, ExportVideos, FrameSource, GateGuard,
    MotionRequest, ProgressSink, RawClip, RawFrames,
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

// Keep soundtrack, subtitle clock, preview and cache on the same time base.
pub(crate) fn assembly_pace(p: &Project) -> f32 {
    let requested = p.ajustes.video_pace();
    if p.ajustes.animacion != Some(ferimenty_domain::Animation::ThreeD) {
        return requested;
    }
    let Some(total) = p
        .beats
        .iter()
        .map(|b| b.audio.as_ref().map(|a| a.duracion_real_seg))
        .sum::<Option<f32>>()
    else {
        return requested;
    };
    fit_pace(requested, total, p.duracion_objetivo_seg)
}
/// La duración objetivo nunca frena el ritmo pedido: solo puede acelerarlo hasta un 8 % más (sin
/// pasar del máximo real) para clavar el objetivo.
fn fit_pace(requested: f32, total: f32, target: f32) -> f32 {
    use ferimenty_domain::logic::timeline::{MAX_USER_SPEED, video_pace};
    let exact = total / target;
    let ceiling = (requested * 1.08).min(video_pace(Some(MAX_USER_SPEED)));
    if exact > requested && exact <= ceiling {
        exact
    } else {
        requested
    }
}
#[test]
fn correct_small_3d_duration_drift() {
    assert!((223.88158 / fit_pace(1.177, 223.88158, 180.) - 180.).abs() < 0.001);
    assert_eq!(fit_pace(1., 300., 180.), 1.);
    // Un objetivo más largo que la voz no frena el video.
    assert_eq!(fit_pace(1.15, 122.57, 130.), 1.15);
}
#[test]
fn the_target_duration_never_cancels_the_base_pace() {
    let base = ferimenty_domain::logic::timeline::video_pace(Some(1.0));
    // Video 3D real: 122,57 s de voz para 120 s salía a 1,021x.
    assert_eq!(fit_pace(base, 122.57, 120.), 1.15);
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
    let with_3d = crate::scene3d::beats_with_documents(inner, p).await;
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
                Some(if with_3d.contains(&i) {
                    "en 3D performance revisa preview_scene_3d y confirma document.reviewed con RGB24. Para otros motores o formatos genera el respaldo con submit_scene_spec level=full"
                } else {
                    "ejecuta la etapa scenes"
                }),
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

    // El video acelerado se genera desde el origen (menos fotogramas y `atempo` en la voz): no se
    // descartan ni duplican fotogramas de un video ya codificado.
    let pace = assembly_pace(&p);
    let mut inputs = Vec::with_capacity(p.beats.len());
    for b in &p.beats {
        inputs.push(beat_input(inner, p, b, pace).await?);
    }
    Ok(inputs)
}

/// Call after verifying that the beat has current audio, scene and PNG.
pub(crate) async fn beat_input(
    inner: &crate::core::Inner,
    p: &Project,
    b: &Beat,
    pace: f32,
) -> Result<rp::BeatInput, FerimentyError> {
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
            cut_sec: cut_sec / pace,
            fx: rp::ClipFx::from_scene(
                &shot.spec.camera,
                ferimenty_domain::TransitionKind::Cut,
                shot.spec.framing.as_ref(),
            ),
        })
    } else {
        None
    };
    Ok(rp::BeatInput {
        beat_id: b.id.to_string(),
        png: inner.path(&p.id, &png.ruta).await?,
        wav: inner.path(&p.id, &audio.ruta).await?,
        png_sha256: png.sha256.clone(),
        wav_sha256: audio.sha256.clone(),
        audio_duration_s: audio.duracion_real_seg / pace,
        tempo: pace,
        words: audio
            .palabras
            .iter()
            .cloned()
            .map(|mut w| {
                w.inicio_seg /= pace;
                w.fin_seg /= pace;
                w
            })
            .collect(),
        second,
        motion: None,
        fx: rp::ClipFx::from_scene(
            &sc.spec.camera,
            sc.spec.transition_in.kind,
            sc.spec.framing.as_ref(),
        ),
        montage: None,
    })
}

pub(crate) fn clip_tag_3d(
    inner: &crate::core::Inner,
    data: &str,
    raw: bool,
    size: (u32, u32),
    fps: u32,
    pace: f32,
) -> String {
    let aa = std::env::var("FERIMENTY_3D_AA").unwrap_or_default();
    let route = if raw { "rgb24" } else { "jpeg" };
    let engine = inner.d.motion.engine_3d_version();
    let source = format!(
        "ferimenty-3d/4:{engine}:{route}:{aa}:{}:{data}",
        pace.to_bits()
    );
    rp::motion_tag(&source, size, fps)
}

/// Secuencia de fotogramas que el motor `animated_html` debe tener lista antes de codificar un clip.
pub(crate) struct PendingMotion {
    /// Índice del beat (y del clip) en el plan.
    index: usize,
    beat_id: String,
    scene_3d: Option<String>,
    html: String,
    frames: u32,
    dir: PathBuf,
    size: (u32, u32),
    /// Toma 3D que va del motor a FFmpeg por tubería, sin JPEG.
    raw: bool,
    /// La captura falló y el clip quedó en imagen estática.
    failed: std::sync::atomic::AtomicBool,
    /// Un tramo de montaje no tiene imagen de respaldo: si falla, falla el ensamblado.
    strict: bool,
}

impl PendingMotion {
    /// Tramo de un montaje propio.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn segment(
        index: usize,
        id: &str,
        scene_3d: Option<String>,
        html: String,
        frames: u32,
        dir: PathBuf,
        size: (u32, u32),
        raw: bool,
    ) -> Self {
        Self {
            index,
            beat_id: id.to_owned(),
            scene_3d,
            html,
            frames,
            dir,
            size,
            raw,
            failed: Default::default(),
            strict: true,
        }
    }

    pub(crate) fn is_3d(&self) -> bool {
        self.scene_3d.is_some()
    }
}

/// HTML animado de la escena 2D `i` durante `frames` fotogramas, para un tramo de montaje.
pub(crate) fn segment_motion(
    p: &Project,
    i: usize,
    frames: u32,
    fps: u32,
    wav: &[u8],
) -> Result<(String, (u32, u32)), FerimentyError> {
    // Suelta de su sitio en la historia: no enlaza posiciones con la escena anterior.
    let lone = rp::continuity::link_shots(&(0..p.beats.len()).map(|_| None).collect::<Vec<_>>());
    compile_motion(&lone[i], wav, p, &tokens_for(&p.ajustes.estilo)?, i, frames, fps)
}

const MOTION_DONE: &str = ".complete";

pub(crate) async fn voice_bytes(path: &std::path::Path) -> Vec<u8> {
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
                // La animación se calcula en el tiempo del audio original.
                seconds: n as f32 / fps as f32 * assembly_pace(&p),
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
    let pace = assembly_pace(&p);
    let mut plan = rp::motion_for_spec(
        spec,
        frames as f32 / fps as f32 * pace,
        scene
            .direction
            .as_ref()
            .and_then(|d| d.visual_action.as_ref()),
    );
    if let Some(action) = scene
        .direction
        .as_ref()
        .and_then(|d| d.visual_action.as_ref())
    {
        let figures: Vec<(String, String)> = spec
            .props
            .iter()
            .filter(|p| ferimenty_playbook::objects::sheet(&p.id).is_some_and(|s| s.persona))
            .map(|p| {
                let hide = ferimenty_playbook::objects::hide_held_style(&p.id);
                (p.id.clone(), hide)
            })
            .collect();
        let items = ferimenty_scene::element_items(spec, action);
        plan.act(spec, action, &items, &figures);
    }
    if animates_mouth(p, beat, scene)
        && let Some(audio) = &beat.audio
    {
        plan.sync_voice(wav, &audio.palabras, beat.emocion);
    }
    cut.time(&mut plan);
    plan.pace = pace;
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
    let pace = assembly_pace(&p);
    // Incluir los planos posteriores ya sonorizados para que la vista previa
    // recorra la misma porción de la trayectoria que la exportación.
    let mut secs = secs;
    secs.extend(
        p.beats[i + 1..]
            .iter()
            .map_while(|b| b.audio.as_ref().map(|a| a.duracion_real_seg)),
    );
    let secs: Vec<f32> = secs.iter().map(|s| s / pace).collect();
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
    let (mut html, size) = compile_motion(&links[i], &wav, &p, &tokens, i, frames, fps)?;
    if let Some(scene) = p.beats[i].escena.as_ref() {
        html = app
            .with_face_review(&p, &p.beats[i], &scene.spec, html)
            .await;
    }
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
    allow_raw: bool,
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
    // Keep prior beats so any clip can reconstruct positions and ownership on a cache miss.
    let eligible: Vec<bool> = p
        .beats
        .iter()
        .enumerate()
        .map(|(i, b)| {
            b.active_split().is_none()
                && b.escena.is_some()
                && frames[i] <= inner.cfg.motion_max_frames
        })
        .collect();
    let mut docs = if ctx.use_3d {
        let wavs: Vec<PathBuf> = inputs.iter().map(|b| b.wav.clone()).collect();
        crate::scene3d::for_assembly(ctx, p, &wavs, &eligible).await?
    } else {
        Vec::new()
    };
    // La vía entra en la clave de caché: se decide antes de consultarla.
    let raw = allow_raw
        && docs.iter().any(Option::is_some)
        && inner.d.assembler.accepts_raw_frames()
        && inner.d.motion.reads_rgb24().await;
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
        let scene_3d = docs.get_mut(i).and_then(Option::take);
        let (html, size) = if scene_3d.is_some() {
            (String::new(), p.ajustes.estilo.size())
        } else {
            compile_motion(
                &links[i],
                &voice_bytes(&inputs[i].wav).await,
                p,
                &tokens,
                i,
                frames[i],
                fps,
            )?
        };
        let tag = match &scene_3d {
            Some(data) => clip_tag_3d(inner, data, raw, size, fps, inputs[i].tempo),
            None => rp::motion_tag(&html, size, fps),
        };
        let dir = inner.path(&ctx.pid, &format!("{base}/{i}")).await?;
        inputs[i].motion = Some(rp::MotionInput {
            frames_dir: dir.clone(),
            tag,
        });
        pending.push(PendingMotion {
            index: i,
            beat_id: beat.id.to_string(),
            raw: raw && scene_3d.is_some(),
            scene_3d,
            html,
            frames: frames[i],
            dir,
            size,
            failed: Default::default(),
            strict: false,
        });
    }
    if ctx.require_3d {
        let flat: Vec<String> = pending
            .iter()
            .filter(|c| c.scene_3d.is_none())
            .map(|c| p.beats[c.index].id.scene_id())
            .collect();
        if flat.len() == pending.len() {
            return Err(crate::scene3d::missing(
                "El proyecto está en Animado 3D y ninguna escena pudo usar 3D: no se ensambla en 2D sin tu permiso. Revisa los avisos del trabajo.",
            ));
        }
        if !flat.is_empty() {
            ctx.warn(
                Stage::Assemble,
                "3d_partial",
                format!(
                    "Estas escenas no tienen 3D y salen en 2D: {}.",
                    flat.join(", ")
                ),
            )
            .await;
        }
    }
    // Lo último que puede fallar aquí: desde la reserva, quien llama la cierra siempre.
    if pending.iter().any(|p| p.scene_3d.is_some())
        && let Some(quota) = inner.quota()
    {
        quota.reserve_3d(&p.id).await?;
    }
    Ok(pending)
}

/// Cierra la reserva 3D: se consume solo si el video se produjo con al menos una escena 3D.
async fn finish_3d(ctx: &Ctx, pending: &[PendingMotion], produced: bool) {
    use std::sync::atomic::Ordering;
    if pending.iter().any(|p| p.scene_3d.is_some())
        && let Some(quota) = ctx.inner.quota()
    {
        let with_3d = pending
            .iter()
            .any(|p| p.scene_3d.is_some() && !p.failed.load(Ordering::Relaxed));
        quota.finish_3d(&ctx.pid, produced && with_3d).await;
    }
}

/// Nombres del reparto 3D. Con una IA externa `define_beats` deja en el proyecto el reparto de
/// relleno (ids del catálogo que nadie dice): entonces mandan los de la memoria aprobada que sí
/// aparecen en la narración.
pub(crate) fn cast_names(p: &Project) -> Vec<String> {
    use ferimenty_domain::logic::script_checks::name_in_text;
    let said = |name: &str| {
        p.beats
            .iter()
            .any(|b| name_in_text(&b.texto_narracion, name))
    };
    let project: Vec<String> = p
        .personajes
        .iter()
        .map(|c| c.nombre.trim().to_string())
        .collect();
    let filler = p
        .personajes
        .iter()
        .all(|c| c.nombre == c.symbol_id && !said(&c.nombre));
    if !filler {
        return project;
    }
    let mut named: Vec<String> = Vec::new();
    if let Some(memory) = p
        .guion
        .approved_version()
        .and_then(|v| v.continuity.as_ref())
    {
        for name in std::iter::once(&memory.protagonist.name)
            .chain(memory.characters.iter().map(|c| &c.name))
        {
            let name = name.trim().to_lowercase();
            if said(&name) && !named.contains(&name) {
                named.push(name);
            }
        }
    }
    if named.len() >= 2 {
        named.truncate(2);
        named
    } else {
        project
    }
}

/// Guion compacto v3 del proyecto: reparto, frases y la dirección de cada toma.
pub(crate) fn story_script(p: &Project) -> Option<serde_json::Value> {
    if p.beats.len() > 128 {
        return None;
    }
    let cast = cast_names(p);
    if cast.len() != 2 {
        return None;
    }
    let cast: Vec<_> = cast.iter().map(String::as_str).collect();
    // La indicación sustituye a la frase en el motor: solo cuando la frase no nombra a nadie del
    // reparto y la indicación sí. Si no, una dirección genérica borraría las acciones narradas.
    let names_cast = |text: &str| {
        cast.iter()
            .any(|n| ferimenty_domain::logic::script_checks::name_in_text(text, n))
    };
    let beats: Vec<_> = p.beats.iter().map(|b| b.texto_narracion.as_str()).collect();
    let mut doc = script_3d(&cast, &beats)?;
    let cues: Vec<_> = p
        .beats
        .iter()
        .map(|b| {
            b.escena
                .as_ref()
                .and_then(|s| s.direction.as_ref())
                .filter(|_| !names_cast(&b.texto_narracion))
                .map(|d| d.action.trim().chars().take(140).collect::<String>())
                .filter(|cue| names_cast(cue))
                .unwrap_or_default()
        })
        .collect();
    if cues.iter().any(|s| !s.is_empty()) {
        doc["actions"] = json!(cues);
        if doc.to_string().len() > 65536 {
            doc.as_object_mut()?.remove("actions");
        }
    }
    Some(doc)
}

/// La toma `i` del guion: efectos y, si alguien habla, su articulación. El segundo valor es un aviso.
pub(crate) async fn shot_document(
    inner: &crate::core::Inner,
    p: &Project,
    script: &serde_json::Value,
    i: usize,
    wav: Option<&std::path::Path>,
) -> Result<(String, Option<String>), FerimentyError> {
    let beat = &p.beats[i];
    let mut warning = None;
    let mut doc = script.clone();
    doc["shot"] = json!(i);
    if let Some(fx) = auto_effects(&beat.texto_narracion) {
        doc["effects"] = fx;
        if doc.to_string().len() > 65536 {
            doc.as_object_mut()
                .expect("script object")
                .remove("effects");
        }
    }
    // Curves span the original audio. The renderer samples normalized time after tempo changes.
    let cast = cast_names(p);
    let names = cast.iter().map(String::as_str).collect::<Vec<_>>();
    let speaker = dialogue_speaker(
        p.ajustes.modo_voz,
        beat.voz.is_some(),
        &beat.texto_narracion,
        &beat.personajes_presentes,
        &names,
    );
    if wav.is_some()
        && let Some(speech) = crate::scene3d::mouth::kept(inner, &p.id, &beat.id).await
    {
        doc["speech"] = speech;
        if doc.to_string().len() > 65536 {
            doc.as_object_mut().expect("script object").remove("speech");
        }
    } else if let Some(speaker) = speaker
        && let Some(audio) = &beat.audio
        && let Some(wav) = wav
        && let Some((curve, _)) = rp::voice_curve_3d(
            audio.duracion_real_seg,
            &voice_bytes(wav).await,
            &audio.palabras,
        )
    {
        let count = curve.len();
        doc["speech"] = json!({"speaker":speaker,"curve":curve});
        let rel = format!("assets/3d/{}.phones.json", beat.id);
        if inner.d.artifacts.exists(&p.id, &rel).await {
            use tokio::io::AsyncReadExt;
            let path = inner.path(&p.id, &rel).await?;
            let mut data = Vec::new();
            let mut applied = false;
            if let Ok(file) = tokio::fs::File::open(path).await
                && file.take(65537).read_to_end(&mut data).await.is_ok()
            {
                applied = attach_phones(
                    &mut doc,
                    &data,
                    &audio.sha256,
                    audio.duracion_real_seg,
                    count,
                );
            }
            if !applied {
                warning = Some(format!(
                    "Se omitió {rel}. Revisa el hash de voz, los intervalos IPA y el límite de 64 KiB. Se usa la curva automática."
                ));
            }
        }
        if doc.to_string().len() > 65536 {
            doc.as_object_mut().expect("script object").remove("speech");
        }
    }
    Ok((doc.to_string(), warning))
}

pub(crate) fn attach_phones(
    doc: &mut serde_json::Value,
    bytes: &[u8],
    hash: &str,
    seconds: f32,
    count: usize,
) -> bool {
    if bytes.len() > 65536 || hash.is_empty() || !(1..=2400).contains(&count) {
        return false;
    }
    let Ok(mut track) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return false;
    };
    if track["sha256"] != hash || track.as_object().is_none_or(|fields| fields.len() != 2) {
        return false;
    }
    let Ok(phones) = serde_json::from_value::<Vec<(u32, u32, String)>>(track["phones"].take())
    else {
        return false;
    };
    let duration = (seconds * 1000.).ceil() as u32;
    if phones.is_empty()
        || duration.div_ceil(25) as usize != count
        || !ferimenty_scene::phones_3d::valid(&phones, duration)
    {
        return false;
    }
    let mut candidate = doc.clone();
    candidate["speech"]["phones"] = json!(phones);
    candidate["speech"]["duration_ms"] = json!(duration);
    if candidate.to_string().len() > ferimenty_scene::models_3d::MAX_EXPANDED_BYTES {
        return false;
    }
    *doc = candidate;
    true
}

#[test]
fn timed_phones_require_matching_voice_and_valid_intervals() {
    let mut d = json!({"speech":{"speaker":1,"curve":[[90,2],[70,2]]}});
    let original = d.clone();
    let data = br#"{"sha256":"voice","phones":[[0,20,"m"],[20,45,"a"]]}"#;
    assert!(!attach_phones(&mut d, data, "other", 0.05, 2));
    assert!(!attach_phones(&mut d, data, "voice", 0.04, 2));
    assert_eq!(d, original);
    assert!(attach_phones(&mut d, data, "voice", 0.05, 2));
    assert_eq!(d["speech"]["phones"][1][2], "a");
    assert_eq!(d["speech"]["speaker"], 1);
}

// Local, conservative cues. Explicit scene files bypass the heuristic.
pub(crate) fn dialogue_speaker(
    mode: Option<ferimenty_domain::VoiceMode>,
    own: bool,
    text: &str,
    present: &[String],
    names: &[&str],
) -> Option<usize> {
    use ferimenty_domain::VoiceMode;
    if mode == Some(VoiceMode::Narrator) {
        return None;
    }
    let identify = |name: &str| {
        names
            .iter()
            .position(|n| n.trim().to_lowercase() == name.trim().to_lowercase())
    };
    if let Some((label, _)) = text.split_once(':') {
        if let Some(i) = identify(label) {
            return Some(i);
        }
        if matches!(
            label.trim().to_lowercase().as_str(),
            "narrador" | "narradora" | "voz en off"
        ) {
            return None;
        }
    }
    if mode == Some(VoiceMode::Characters)
        && own
        && let [name] = present
    {
        return identify(name);
    }
    None
}
fn auto_effects(text: &str) -> Option<serde_json::Value> {
    let lower = text.to_lowercase();
    let has = |options: &[&str]| {
        lower
            .split(|c: char| !c.is_alphanumeric())
            .any(|s| options.contains(&s))
    };
    if has(&["no", "sin", "nunca", "without", "not"]) {
        return None;
    }
    let floor = if lower.contains("bajo el agua") || has(&["submarino", "submarina", "underwater"])
    {
        "water"
    } else if has(&["charco", "charcos", "puddle", "puddles"]) || lower.contains("asfalto mojado") {
        "wet"
    } else if has(&["asfalto", "asphalt"]) {
        "asphalt"
    } else {
        "plain"
    };
    let fog = if has(&["niebla", "neblina", "fog", "mist"]) {
        38
    } else {
        0
    };
    (fog > 0 || floor != "plain").then(|| json!({"floor":floor,"fog":fog}))
}

fn script_3d(cast: &[&str], beats: &[&str]) -> Option<serde_json::Value> {
    if cast.len() != 2
        || cast.iter().any(|s| s.trim().is_empty())
        || cast[0].to_lowercase() == cast[1].to_lowercase()
        || beats.is_empty()
        || beats.len() > 128
        || beats.iter().any(|s| s.trim().is_empty())
    {
        return None;
    }
    let doc = json!({"v":3,"cast":cast,"beats":beats,"shot":127});
    (doc.to_string().len() <= 65536).then_some(doc)
}

async fn cleanup_motion(pending: &[PendingMotion]) {
    for pm in pending {
        let _ = tokio::fs::remove_dir_all(&pm.dir).await;
    }
}

/// Captura los fotogramas que faltan. Devuelve los beats cuya captura falló (se codifican con el
/// clip estático) y, si quedan tomas por tubería, el turno para que nadie se cuele antes de ellas.
/// La cancelación se propaga.
async fn capture_motion(
    ctx: &Ctx,
    req: &AssembleRequest,
    pending: &[PendingMotion],
    assets_dir: &std::path::Path,
    progress: (u32, u32),
) -> Result<(Vec<usize>, Option<GateGuard>), FerimentyError> {
    let inner = &ctx.inner;
    let mut guard = None;
    let mut failed = Vec::new();
    let (index, count) = progress;
    let scenes = pending.len() as u32;
    for (n, pm) in pending.iter().enumerate() {
        if ctx.cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        if pm.raw
            || pm.dir.join(MOTION_DONE).is_file()
            || inner.d.assembler.clip_is_cached(req, pm.index).await
        {
            continue;
        }
        if guard.is_none() {
            guard = Some(inner.gate(tags::CHROMIUM).await?);
        }
        let (tx, mut rx) = mpsc::unbounded_channel();
        let sink = ChanSink(tx);
        let motion_req = motion_request(ctx, pm, assets_dir);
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
            // Una toma 3D exigida no se cambia por una imagen fija.
            Err(e) if pm.strict || (ctx.require_3d && pm.scene_3d.is_some()) => return Err(e),
            Err(e) => {
                ctx.warn(
                    Stage::Assemble,
                    "motion_failed",
                    format!("{}: {e}; se usa la imagen estática", pm.beat_id),
                )
                .await;
                let _ = tokio::fs::remove_dir_all(&pm.dir).await;
                pm.failed.store(true, std::sync::atomic::Ordering::Relaxed);
                failed.push(pm.index);
            }
        }
    }
    Ok((failed, guard.filter(|_| pending.iter().any(|p| p.raw))))
}

fn motion_request(ctx: &Ctx, pm: &PendingMotion, assets_dir: &std::path::Path) -> MotionRequest {
    MotionRequest {
        scene_3d: pm.scene_3d.clone(),
        html: pm.html.clone(),
        assets_dir: assets_dir.to_path_buf(),
        width: pm.size.0,
        height: pm.size.1,
        fps: ctx.inner.cfg.fps.max(1),
        frames: pm.frames,
        out_dir: pm.dir.clone(),
    }
}

/// Arranca el motor solo cuando el ensamblador no tiene el clip. El turno pesado se toma una vez
/// y lo suelta la última toma que falta; ante un error cae con esta estructura.
struct RawScenes<'a> {
    ctx: &'a Ctx,
    pending: &'a [PendingMotion],
    assets_dir: PathBuf,
    /// Última toma sin caché prevista.
    last: Option<usize>,
    turn: std::sync::Mutex<Option<GateGuard>>,
}

/// La última toma por tubería que habrá que renderizar. Dos clips de igual clave comparten archivo.
async fn last_raw_miss(
    ctx: &Ctx,
    req: &AssembleRequest,
    pending: &[PendingMotion],
) -> Option<usize> {
    let mut seen = std::collections::HashSet::new();
    let mut last = None;
    for pm in pending.iter().filter(|p| p.raw) {
        if !ctx.inner.d.assembler.clip_is_cached(req, pm.index).await
            && seen.insert(&req.plan.clips[pm.index].cache_key)
        {
            last = Some(pm.index);
        }
    }
    last
}

#[async_trait::async_trait]
impl FrameSource for RawScenes<'_> {
    async fn open(&self, index: usize) -> Result<Option<RawClip>, FerimentyError> {
        let Some(pm) = self.pending.iter().find(|p| p.raw && p.index == index) else {
            return Ok(None);
        };
        let held = self.turn.lock().unwrap().take();
        let turn = match held {
            Some(turn) => turn,
            None => self.ctx.inner.gate(tags::CHROMIUM).await?,
        };
        let stream = self
            .ctx
            .inner
            .d
            .motion
            .open_rgb24(motion_request(self.ctx, pm, &self.assets_dir))
            .await?;
        let turn = if self.last == Some(index) {
            Some(turn)
        } else {
            *self.turn.lock().unwrap() = Some(turn);
            None
        };
        Ok(Some(RawClip {
            width: pm.size.0,
            height: pm.size.1,
            frames: pm.frames,
            stream: Box::new(Turn {
                stream,
                _turn: turn,
            }),
        }))
    }
}

/// La última toma se lleva el turno y lo suelta al cerrarse, antes de la pasada final.
struct Turn {
    stream: Box<dyn RawFrames>,
    _turn: Option<GateGuard>,
}

#[async_trait::async_trait]
impl RawFrames for Turn {
    async fn read(&mut self, buf: &mut [u8]) -> Result<usize, FerimentyError> {
        self.stream.read(buf).await
    }
    async fn finish(&mut self) -> Result<(), FerimentyError> {
        self.stream.finish().await
    }
    async fn abort(&mut self) {
        self.stream.abort().await;
    }
}

struct Output {
    format: ExportFormat,
    parts: u32,
    subtitles: bool,
    video: String,
    ass: String,
    /// Mezcla de un montaje propio.
    soundtrack: Option<PathBuf>,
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
    let has_rgb = pending.iter().any(|pm| pm.raw);
    let build = |beats: Vec<rp::BeatInput>| {
        // Los tramos de un montaje llevan sus textos dentro del clip: así cada uno se reutiliza por separado.
        let builder = if has_rgb || output.soundtrack.is_some() {
            rp::plan::build_rgb_plan
        } else {
            rp::build_plan
        };
        builder(rp::PlanInput {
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
            soundtrack: output.soundtrack.clone(),
        })
    };
    let mut built = build(inputs.clone());
    let mut turn = None;
    if !pending.is_empty() {
        let assets_dir = inner.path(&ctx.pid, "assets").await?;
        let _ = tokio::fs::create_dir_all(&assets_dir).await;
        let probe = AssembleRequest {
            plan: built.plan.clone(),
            out_mp4: out_mp4.clone(),
        };
        let (failed, held) = capture_motion(ctx, &probe, pending, &assets_dir, progress).await?;
        turn = held;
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
    let raw = if pending.iter().any(|p| p.raw) {
        let last = last_raw_miss(ctx, &req, pending).await;
        Some(RawScenes {
            ctx,
            pending,
            assets_dir: inner.path(&ctx.pid, "assets").await?,
            last,
            turn: std::sync::Mutex::new(turn.filter(|_| last.is_some())),
        })
    } else {
        None
    };
    let work = async move {
        let r = match &raw {
            Some(source) => {
                inner
                    .d
                    .assembler
                    .assemble_raw(req, source, &sink, &ctx.cancel)
                    .await
            }
            None => inner.d.assembler.assemble(req, &sink, &ctx.cancel).await,
        };
        drop((raw, sink));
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
    for beat in res.report["static_clips"].as_array().into_iter().flatten() {
        ctx.warn(
            Stage::Assemble,
            "motion_static",
            format!(
                "{}: la escena animada no cambia entre fotogramas",
                beat.as_str().unwrap_or_default()
            ),
        )
        .await;
    }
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

/// Lo que se va a unir: las escenas del proyecto o, si lo hay, su montaje propio.
struct Sources {
    inputs: Vec<rp::BeatInput>,
    pending: Vec<PendingMotion>,
    /// Mezcla y subtítulos de la voz del montaje.
    montage: Option<(PathBuf, bool)>,
}

impl Sources {
    fn soundtrack(&self) -> Option<PathBuf> {
        self.montage.as_ref().map(|m| m.0.clone())
    }

    fn subtitles(&self, project: bool) -> bool {
        self.montage.as_ref().map_or(project, |m| m.1)
    }

    async fn cleanup(&self) {
        cleanup_motion(&self.pending).await;
        if let Some((mix, _)) = &self.montage {
            let _ = tokio::fs::remove_file(mix).await;
        }
    }
}

async fn sources(
    ctx: &Ctx,
    p: &Project,
    allow_raw: bool,
    export: bool,
) -> Result<Sources, FerimentyError> {
    let base = format!("work/motion/{}", ctx.job_id);
    let imported = if export {
        crate::import_svc::as_montage(&ctx.inner, &p.id).await
    } else {
        None
    };
    let montage = match imported {
        Some(doc) => Some(doc),
        None => crate::montage_svc::load(&ctx.inner, &p.id).await?,
    };
    if let Some(doc) = montage {
        let ready = crate::montage_svc::prepare(ctx, p, &doc, &base, allow_raw).await?;
        if ready.limited_db > 6. {
            ctx.warn(
                Stage::Assemble,
                "montage_loud",
                format!(
                    "La mezcla se pasaba {:.0} dB y se limitó: baja gain_db o master_db para que respire.",
                    ready.limited_db
                ),
            )
            .await;
        }
        return Ok(Sources {
            inputs: ready.inputs,
            pending: ready.pending,
            montage: Some((ready.soundtrack, ready.captions)),
        });
    }
    let mut inputs = source_inputs(ctx, p).await?;
    let pending = prepare_motion(ctx, p, &mut inputs, &base, allow_raw).await?;
    Ok(Sources {
        inputs,
        pending,
        montage: None,
    })
}

pub(crate) async fn run(ctx: &Ctx, p: &mut Project) -> Result<Outcome, FerimentyError> {
    let inner = &ctx.inner;
    let sources = sources(ctx, p, true, false).await?;
    let pending = &sources.pending;
    let renders = inner.d.artifacts.list_renders(&p.id).await?;
    let n = next_video_number(&renders.iter().map(|r| r.nombre.clone()).collect::<Vec<_>>());
    let output = Output {
        format: ExportFormat {
            aspecto: p.ajustes.estilo.aspecto,
            resolucion: p.ajustes.estilo.resolucion,
        },
        parts: if sources.montage.is_some() { 1 } else { p.ajustes.partes_video },
        subtitles: sources.subtitles(p.ajustes.incluir_subtitulos),
        video: format!("renders/video_v{n}.mp4"),
        ass: format!("work/video_v{n}.ass"),
        soundtrack: sources.soundtrack(),
    };
    let res = render(ctx, sources.inputs.clone(), &output, (0, 1), pending).await;
    finish_3d(ctx, pending, res.is_ok()).await;
    sources.cleanup().await;
    let res = res?;
    if sources.montage.is_some() {
        // Las fuentes de cada versión se conservan aunque el montaje siga cambiando.
        let from = inner.path(&p.id, crate::montage_svc::MONTAGE).await?;
        let to = inner.path(&p.id, &format!("montajes/v{n}/montaje.json")).await?;
        if let Err(e) = crate::montage_svc::copy_into(&from, &to).await {
            ctx.warn(Stage::Assemble, "montage_copy", e.to_string()).await;
        }
    }

    // Estado: primer MP4 -> ENSAMBLADO; re-ensamblado con ediciones desde el último MP4 -> EDITADO.
    let edited = match inner.last_assembled_version(&p.id).await {
        Some(v) => p.version > v,
        None => false,
    };
    if sources.montage.is_some() && state::rank(p.estado) < state::rank(PipelineState::Ensamblado) {
        // Un montaje propio no recorre las etapas de escenas.
        let from = std::mem::replace(&mut p.estado, PipelineState::Ensamblado);
        ctx.emit(ferimenty_domain::EventKind::StateChanged { from, to: p.estado })
            .await;
    } else {
        let to = if p.estado == PipelineState::ImagenesListas {
            PipelineState::Ensamblado
        } else {
            state::state_after_assemble(edited)
        };
        ctx.change_state(p, to).await?;
    }
    inner.save(p).await?;
    let delivered = match inner.path(&p.id, &output.video).await {
        Ok(path) => {
            let name = output
                .video
                .rsplit('/')
                .next()
                .unwrap_or("video.mp4")
                .to_owned();
            deliver_copies(ctx, p, &[(path, name)]).await
        }
        Err(e) => json!({"error": e.to_string()}),
    };
    let variants = crate::core::App {
        inner: inner.clone(),
    }
    .start_requested_variants(p)
    .await;
    Ok(Outcome::done(json!({
        "video": output.video,
        "duration_s": res.duration_s,
        "parts": res.parts.iter().map(|x| x.display().to_string()).collect::<Vec<_>>(),
        "report": res.report,
        "montage": sources.montage.is_some(),
        "assembled_version": p.version,
        "entrega": delivered,
        "versiones_por_idioma": variants,
    })))
}

/// Copia los videos terminados a la carpeta de entrega del usuario, si hay una. Un fallo no rompe el trabajo:
/// el video sigue en el proyecto y la causa queda en el resultado del trabajo.
async fn deliver_copies(ctx: &Ctx, p: &Project, files: &[(PathBuf, String)]) -> serde_json::Value {
    let Some(root) = &ctx.inner.cfg.delivery_dir else {
        return serde_json::Value::Null;
    };
    match crate::delivery::deliver(root, &p.id.to_string(), &p.nombre, files).await {
        Ok(folder) => json!({"carpeta": folder.display().to_string()}),
        Err(e) => json!({"error": e.to_string()}),
    }
}

pub(crate) async fn export(
    ctx: &Ctx,
    p: &Project,
    request: ExportVideos,
) -> Result<Outcome, FerimentyError> {
    // Los fotogramas del motor animado son temporales por trabajo; los clips ya codificados viven
    // en la caché `.clips` de cada resolución (su clave incluye la etiqueta de movimiento).
    // Con varios formatos conviene JPEG: el motor renderiza una vez y se reutiliza.
    let single = request.formatos.len() == 1;
    let sources = sources(ctx, p, single, true).await?;
    let mut staged = Vec::new();
    let result = render_exports(ctx, p, request, &sources, &mut staged).await;
    let produced = matches!(&result, Ok(o) if !o.canceled);
    finish_3d(ctx, &sources.pending, produced).await;
    sources.cleanup().await;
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
    sources: &Sources,
    staged: &mut Vec<PathBuf>,
) -> Result<Outcome, FerimentyError> {
    let (inputs, pending) = (&sources.inputs, &sources.pending);
    let subtitles = request
        .incluir_subtitulos
        .unwrap_or_else(|| sources.subtitles(p.ajustes.incluir_subtitulos));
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
            soundtrack: sources.soundtrack(),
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
    let copies: Vec<(PathBuf, String)> = files
        .iter()
        .map(|(_, dest)| {
            let name = dest
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            (dest.clone(), name)
        })
        .collect();
    publish_exports(files).await?;
    let delivered = deliver_copies(ctx, p, &copies).await;
    Ok(Outcome::done(json!({
        "exportaciones": output_files,
        "incluir_subtitulos": subtitles,
        "entrega": delivered,
    })))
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

/// El dibujo externo declara su propio movimiento (`motion.rig`) y no se toca. En el propio, la
/// boca solo sigue al audio si hay una figura y es quien habla. La decisión cambia el HTML y, con
/// él, la clave de caché del clip.
fn animates_mouth(p: &Project, beat: &Beat, scene: &SceneState) -> bool {
    scene.spec.art.is_none()
        && !scene.spec.cast.is_empty()
        && speaks_on_screen(p, beat, scene.direction.as_ref())
}

/// La boca solo sigue al audio si la figura es quien habla: la voz en off no la mueve.
fn speaks_on_screen(p: &Project, beat: &Beat, direction: Option<&SceneDirection>) -> bool {
    use ferimenty_playbook::protagonist::says_speaking;
    let note = direction.and_then(|d| d.user_note.as_deref());
    let own_voice =
        p.ajustes.modo_voz == Some(ferimenty_domain::VoiceMode::Characters) && beat.voz.is_some();
    own_voice
        || [
            Some(p.prompt_inicial.as_str()),
            Some(beat.texto_narracion.as_str()),
            note,
        ]
        .into_iter()
        .flatten()
        .any(says_speaking)
}

#[cfg(test)]
mod auto_3d_tests {
    use super::script_3d;
    #[test]
    fn narrator_is_never_the_visible_actor() {
        use ferimenty_domain::VoiceMode::*;
        let who = |mode, own, line, cast: &[String]| {
            super::dialogue_speaker(Some(mode), own, line, cast, &["Paz", "León"])
        };
        let one = ["Paz".to_owned()];
        assert_eq!(who(Narrator, true, "Paz: hola", &one), None);
        assert_eq!(who(Characters, false, "Paz salta", &one), None);
        assert_eq!(who(Characters, true, "Narrador: salta", &one), None);
        assert_eq!(who(Characters, true, "Hola", &one), Some(0));
        assert_eq!(who(Characters, true, "LEÓN: hola", &one), Some(1));
        assert_eq!(who(Characters, true, "Hola", &[]), None);
    }
    #[test]
    fn surface_hints_are_local_and_conservative() {
        use super::auto_effects;
        assert!(auto_effects("Sol bebe agua.").is_none());
        assert!(auto_effects("Sin charcos.").is_none());
        assert_eq!(
            auto_effects("Lía caminó entre charcos y niebla.").unwrap()["floor"],
            "wet"
        );
        assert_eq!(auto_effects("Bajo el agua.").unwrap()["floor"], "water");
    }
    #[test]
    fn preserves_script_and_rejects_invalid_cast() {
        let beats = ["Lía se acercó.", "Lía entregó la pelota a Teo."];
        let doc = script_3d(&["Lía", "Teo"], &beats).unwrap();
        assert_eq!(doc["beats"][1], beats[1]);
        assert_eq!(doc["cast"][0], "Lía");
        assert!(script_3d(&["Lía", "lía"], &beats).is_none());
        assert!(script_3d(&["Lía", "Teo"], &[&"a".repeat(65536)]).is_none());
    }
}
