//! Montaje propio del video: la IA entrega tramos, pistas y marcas (`montaje.json`), Ferimenty guarda los archivos
//! de la persona dentro del proyecto y el botón normal de ensamblar lo reconstruye. Cada tramo es un clip con su
//! propia clave de caché: cambiar uno, o solo la mezcla, no vuelve a renderizar los demás.

use crate::core::{App, Ctx, Inner};
use crate::scene3d::{self, SegmentVoice};
use crate::stages::assemble::{self, PendingMotion};
use crate::stages::{issue, validation};
use ferimenty_domain::logic::hash::audio_is_stale;
use ferimenty_domain::logic::media_kind::{self, MediaKind};
use ferimenty_domain::logic::montage::{
    self, Facts, Level, MediaEntry, Montage, PitchDoc, StoredMedia, Timeline,
};
use ferimenty_domain::{
    AlignedWord, CancelToken, FerimentyError, PlanCut, Project, ProjectId, RenderEngine,
    ValidationIssue,
};
use ferimenty_ports::MotionPreview;
use ferimenty_render_plan as rp;
use rp::mix;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) const MONTAGE: &str = "montaje.json";
/// Todo el documento guardado, con los documentos 3D de sus tramos.
const MAX_BYTES: usize = 48 * 1024 * 1024;
const MAX_MEDIA_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Segundos de cada archivo en los que se buscan golpes.
const ONSET_SECONDS: f64 = 900.;

fn io(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(format!("montaje: {e}"))
}

fn bad(path: &str, message: impl Into<String>, hint: &str) -> FerimentyError {
    validation(vec![issue("montage_invalid", path, message, Some(hint))])
}

pub(crate) async fn has_montage(inner: &Inner, id: &ProjectId) -> bool {
    inner.d.artifacts.exists(id, MONTAGE).await
}

pub(crate) async fn load(inner: &Inner, id: &ProjectId) -> Result<Option<Montage>, FerimentyError> {
    if !has_montage(inner, id).await {
        return Ok(None);
    }
    let path = inner.path(id, MONTAGE).await?;
    let bytes = tokio::fs::read(path).await.map_err(io)?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|e| bad("/montaje", format!("El montaje guardado no se puede leer: {e}"), "Entrégalo de nuevo con submit_montage."))
}

/// Un archivo que la persona o su IA señalan por ruta absoluta: regular, sin enlaces simbólicos y con tope.
pub(crate) async fn local_file(
    path: &str,
    field: &str,
    max: u64,
) -> Result<PathBuf, FerimentyError> {
    let hint = "Escribe la ruta absoluta de un archivo de este equipo.";
    let file = Path::new(path);
    if !file.is_absolute() || path.contains('\0') {
        return Err(bad(field, format!("«{path}» no es una ruta absoluta."), hint));
    }
    let meta = tokio::fs::symlink_metadata(file)
        .await
        .map_err(|_| bad(field, format!("No existe {path}."), hint))?;
    if !meta.is_file() {
        return Err(bad(field, format!("{path} no es un archivo normal."), hint));
    }
    if meta.len() == 0 || meta.len() > max {
        return Err(bad(
            field,
            format!("{path} está vacío o pasa de {} MB.", max / 1_048_576),
            "Recorta o comprime el archivo.",
        ));
    }
    Ok(file.to_path_buf())
}

/// Huella sin cargar el archivo entero en memoria.
pub(crate) async fn file_sha256(path: PathBuf) -> Result<String, FerimentyError> {
    tokio::task::spawn_blocking(move || {
        ferimenty_domain::logic::hash::sha256_read(std::fs::File::open(path)?)
    })
        .await
        .map_err(|e| FerimentyError::Internal(e.to_string()))?
        .map_err(io)
}

/// Copia sin dejar nunca un archivo a medias.
pub(crate) async fn copy_into(from: &Path, to: &Path) -> Result<(), FerimentyError> {
    if tokio::fs::try_exists(to).await.unwrap_or(false) {
        return Ok(());
    }
    if let Some(dir) = to.parent() {
        tokio::fs::create_dir_all(dir).await.map_err(io)?;
    }
    let tmp = to.with_extension("copia.tmp");
    tokio::fs::copy(from, &tmp).await.map_err(io)?;
    tokio::fs::rename(&tmp, to).await.map_err(io)
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

async fn decode(
    inner: &Inner,
    id: &ProjectId,
    media: &Path,
    (from, seconds, tempo): (f64, f64, f64),
    cancel: &CancelToken,
) -> Result<Vec<mix::Frame>, FerimentyError> {
    let out = Scratch(
        inner
            .path(id, &format!("work/audio/{}.f32", inner.d.ids.new_id()))
            .await?,
    );
    inner
        .d
        .assembler
        .decode_audio(media, from, seconds, tempo, &out.0, cancel)
        .await?;
    let bytes = tokio::fs::read(&out.0).await.map_err(io)?;
    Ok(mix::from_f32le(&bytes))
}

/// Guarda el archivo en `medios/`, lo mide y busca sus golpes.
async fn ingest(
    inner: &Inner,
    id: &ProjectId,
    name: &str,
    path: &str,
) -> Result<StoredMedia, FerimentyError> {
    let field = format!("/media/{name}");
    let source = local_file(path, &field, MAX_MEDIA_BYTES).await?;
    let Some(kind) = media_kind::kind(&source) else {
        return Err(bad(
            &field,
            format!("{path}: formato no admitido."),
            "Usa wav, mp3, m4a, aac, flac, ogg, opus, mp4, mov, m4v, webm, mkv, png o jpg.",
        ));
    };
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let sha256 = file_sha256(source.clone()).await?;
    let file = format!("medios/{}.{ext}", &sha256[..24]);
    let mut out = StoredMedia {
        file: file.clone(),
        name: source
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        sha256,
        kind: match kind {
            MediaKind::Audio => "audio",
            MediaKind::Video => "video",
            MediaKind::Image => "image",
        }
        .into(),
        seconds: 0.,
        has_audio: false,
        size: None,
        onsets: Vec::new(),
    };
    if kind == MediaKind::Image {
        let bytes = tokio::fs::read(&source).await.map_err(io)?;
        let (w, h) = ferimenty_scene::image_metrics::dimensions(&bytes)
            .map_err(|e| bad(&field, e, "Usa un PNG o JPG válido."))?;
        out.size = Some((w, h));
    } else {
        let info = inner.d.assembler.probe(&source).await.map_err(|e| {
            bad(&field, format!("{path} no se puede leer: {e}"), "Expórtalo de nuevo.")
        })?;
        if (kind == MediaKind::Audio && !info.has_audio) || (kind == MediaKind::Video && !info.has_video) {
            return Err(bad(&field, format!("{path} no contiene lo que dice su extensión."), "Expórtalo de nuevo."));
        }
        out.seconds = f64::from(info.duration_s);
        out.has_audio = info.has_audio;
        out.size = info.width.zip(info.height).filter(|_| kind == MediaKind::Video);
        if info.has_audio {
            let samples = decode(
                inner,
                id,
                &source,
                (0., out.seconds.min(ONSET_SECONDS), 1.),
                &CancelToken::new(),
            )
            .await?;
            out.onsets = tokio::task::spawn_blocking(move || mix::onsets(&samples, 256))
                .await
                .map_err(|e| FerimentyError::Internal(e.to_string()))?
                .into_iter()
                .map(|(t, s)| ((t * 1000.).round() / 1000., (s * 100.).round() / 100.))
                .collect();
        }
    }
    copy_into(&source, &inner.path(id, &file).await?).await?;
    Ok(out)
}

fn beat_index(p: &Project, scene: &str) -> Option<usize> {
    p.beats
        .iter()
        .position(|b| b.id.scene_id() == scene || b.id.as_str() == scene)
}

/// Duración de cada voz con el ritmo del proyecto. Sin voz todavía, la estimada (`pending`).
fn voices(p: &Project) -> (BTreeMap<String, f64>, Vec<String>) {
    let pace = f64::from(p.ajustes.video_pace());
    let mut pending = Vec::new();
    let mut out = BTreeMap::new();
    for b in &p.beats {
        let id = b.id.scene_id();
        let seconds = match &b.audio {
            Some(a) => f64::from(a.duracion_real_seg),
            None => {
                pending.push(id.clone());
                f64::from(b.duracion_estimada_seg)
            }
        };
        out.insert(id, seconds / pace);
        out.insert(b.id.to_string(), seconds / pace);
    }
    (out, pending)
}

fn solve(inner: &Inner, p: &Project, doc: &Montage) -> Result<Timeline, FerimentyError> {
    let shape = montage::check(doc);
    if !shape.is_empty() {
        return Err(validation(shape));
    }
    let (voices, _) = voices(p);
    let facts = Facts {
        fps: inner.cfg.fps.max(1),
        voices: &voices,
    };
    let timeline = montage::solve(doc, &facts).map_err(validation)?;
    let max = f64::from(inner.cfg.motion_max_frames) / f64::from(facts.fps);
    let long: Vec<ValidationIssue> = doc
        .segments
        .iter()
        .zip(&timeline.segments)
        .enumerate()
        .filter(|(_, (s, t))| s.media.is_none() && t.end - t.start > max + 1e-6)
        .map(|(i, (s, t))| {
            issue(
                "montage_invalid",
                &format!("/segments/{i}"),
                format!("El tramo «{}» dura {:.1} s; una toma animada admite hasta {max:.0} s.", s.id, t.end - t.start),
                Some("Divídelo en dos tramos."),
            )
        })
        .collect();
    if long.is_empty() { Ok(timeline) } else { Err(validation(long)) }
}

fn voices_used(doc: &Montage) -> Vec<String> {
    let mut out: Vec<String> = doc.tracks().into_iter().filter_map(|t| t.voice).collect();
    out.sort();
    out.dedup();
    out
}

fn has_3d(doc: &Montage) -> bool {
    doc.segments.iter().any(|s| s.document.is_some())
}

/// Lo que impide ensamblar el montaje, junto.
pub(crate) async fn missing(
    inner: &Inner,
    p: &Project,
    doc: &Montage,
) -> Result<Vec<ValidationIssue>, FerimentyError> {
    let mut out = Vec::new();
    let tts = inner.d.tts.version();
    let mut silent = Vec::new();
    for scene in voices_used(doc) {
        match beat_index(p, &scene) {
            None => out.push(issue("montage_invalid", "/audio", format!("No existe la escena {scene}."), None)),
            Some(i) => {
                let b = &p.beats[i];
                if b.audio.is_none() || audio_is_stale(b, &p.ajustes, &tts) {
                    silent.push(b.id.scene_id());
                }
            }
        }
    }
    if !silent.is_empty() {
        out.push(issue(
            "missing_audio",
            "/beats",
            format!("Falta la voz vigente de {}.", silent.join(", ")),
            Some("generate_voice y espera con get_job(job_id, wait_seconds=50)."),
        ));
    }
    let mut unapproved = Vec::new();
    for (i, s) in doc.segments.iter().enumerate() {
        let Some(scene) = &s.scene else { continue };
        let path = format!("/segments/{i}/scene");
        let Some(b) = beat_index(p, scene) else {
            out.push(issue("montage_invalid", &path, format!("No existe la escena {scene}."), None));
            continue;
        };
        match scene3d::scene_document(inner, p, b).await? {
            Some((_, true)) => {}
            Some((_, false)) => unapproved.push(p.beats[b].id.scene_id()),
            None if p.beats[b].escena.as_ref().is_some_and(|e| e.png.is_some()) => {}
            None => out.push(issue(
                "missing_scene",
                &path,
                format!("La escena {scene} no tiene documento 3D ni imagen."),
                Some("Entrégala con submit_scene_3d o usa `document` en el tramo."),
            )),
        }
    }
    if !unapproved.is_empty() {
        out.push(issue(
            "3d_preview_required",
            "/segments",
            format!("Falta aprobar la vista vigente de {}.", unapproved.join(", ")),
            Some("preview_scene_3d y approve_scenes_3d."),
        ));
    }
    for m in doc.media.values() {
        if let MediaEntry::Stored(m) = m
            && !inner.d.artifacts.exists(&p.id, &m.file).await
        {
            out.push(issue(
                "montage_media_missing",
                "/media",
                format!("Falta {} en el proyecto ({}).", m.file, m.name),
                Some("Vuelve a entregar el montaje con la ruta del archivo."),
            ));
        }
    }
    Ok(out)
}

/// Lo que recibe el ensamblado: un clip por tramo, sus capturas y la mezcla.
pub(crate) struct Prepared {
    pub inputs: Vec<rp::BeatInput>,
    pub pending: Vec<PendingMotion>,
    pub soundtrack: PathBuf,
    pub captions: bool,
    pub limited_db: f32,
}

fn curve(level: &Option<Level>, default: f64) -> mix::Curve {
    level
        .as_ref()
        .map_or_else(|| mix::Curve::flat(default), |l| mix::Curve(l.points()))
}

struct Sound {
    voice: Vec<mix::Frame>,
    path: PathBuf,
    limited_db: f32,
    /// Palabras de todas las voces en la línea de tiempo del video.
    words: Vec<AlignedWord>,
}

/// Decodifica las pistas, las mezcla y guarda el WAV.
async fn soundtrack(
    ctx: &Ctx,
    p: &Project,
    doc: &Montage,
    timeline: &Timeline,
) -> Result<Sound, FerimentyError> {
    let inner = &ctx.inner;
    let pace = f64::from(p.ajustes.video_pace());
    let mut tracks = Vec::new();
    let mut words = Vec::new();
    for (t, place) in doc.tracks().iter().zip(&timeline.tracks) {
        if ctx.cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        if place.start >= timeline.seconds {
            continue;
        }
        let seconds = place.end.min(timeline.seconds) - place.start;
        let speed = curve(&t.speed, 1.);
        let need = speed.area(seconds) + 0.05;
        let (path, from, tempo, length) = if let Some(scene) = &t.voice {
            let beat = &p.beats[beat_index(p, scene)
                .ok_or_else(|| FerimentyError::NotFound(scene.clone()))?];
            let audio = beat
                .audio
                .as_ref()
                .ok_or_else(|| FerimentyError::NotFound(format!("voz de {scene}")))?;
            // `from` y la curva se miden sobre la voz ya acelerada con el ritmo del proyecto.
            for w in &audio.palabras {
                let (a, b) = (
                    f64::from(w.inicio_seg) / pace - t.from,
                    f64::from(w.fin_seg) / pace - t.from,
                );
                if t.reverse || a < 0. {
                    continue;
                }
                let (a, b) = (speed.inverse_area(a), speed.inverse_area(b));
                if a < seconds {
                    words.push(AlignedWord {
                        texto: w.texto.clone(),
                        inicio_seg: (place.start + a) as f32,
                        fin_seg: (place.start + b.min(seconds)) as f32,
                    });
                }
            }
            (
                inner.path(&p.id, &audio.ruta).await?,
                t.from * pace,
                pace,
                f64::from(audio.duracion_real_seg) - t.from * pace,
            )
        } else {
            let m = t
                .media
                .as_deref()
                .and_then(|m| doc.stored(m))
                .ok_or_else(|| FerimentyError::NotFound("archivo de la pista".into()))?;
            (
                inner.path(&p.id, &m.file).await?,
                t.from,
                1.,
                m.seconds - t.from,
            )
        };
        let take = if t.repeat { length } else { (need * tempo).min(length) };
        let source = decode(inner, &p.id, &path, (from, take.max(0.02), tempo), &ctx.cancel).await?;
        tracks.push(mix::Track {
            source,
            at_s: place.start,
            seconds,
            speed,
            pitch: match &t.pitch {
                Some(PitchDoc::Mode(m)) if m == "keep" => {
                    mix::Pitch::Semitones(mix::Curve::flat(0.))
                }
                Some(PitchDoc::Semitones(l)) => mix::Pitch::Semitones(mix::Curve(l.points())),
                // La voz conserva su tono salvo que se pida lo contrario; la música se comporta como un disco.
                None if t.voice.is_some() => mix::Pitch::Semitones(mix::Curve::flat(0.)),
                _ => mix::Pitch::Follow,
            },
            gain_db: curve(&t.gain_db, 0.),
            fade_in_s: t.fade_in,
            fade_out_s: t.fade_out,
            pan: t.pan,
            reverse: t.reverse,
            repeat: t.repeat,
            normalize: t.normalize,
            lowpass_hz: t.lowpass_hz,
            highpass_hz: t.highpass_hz,
            echo: t.echo.as_ref().map(|e| mix::Echo {
                delay_s: e.delay,
                decay: e.decay,
                repeats: e.repeats,
            }),
            duck_db: t.duck_db,
            voice: t.voice.is_some(),
        });
    }
    words.sort_by(|a, b| a.inicio_seg.total_cmp(&b.inicio_seg));
    let (seconds, master) = (timeline.seconds, doc.master_db);
    let (mixed, wav) = tokio::task::spawn_blocking(move || {
        let mixed = mix::mix(&tracks, seconds, master);
        let wav = mix::wav16(&mixed.master, false);
        (mixed, wav)
    })
    .await
    .map_err(|e| FerimentyError::Internal(e.to_string()))?;
    let path = inner
        .path(&p.id, &format!("work/audio/{}.wav", ctx.job_id))
        .await?;
    tokio::fs::write(&path, wav).await.map_err(io)?;
    Ok(Sound {
        voice: mixed.voice,
        path,
        limited_db: mixed.limited_db,
        words,
    })
}

/// Palabras que suenan en `[start, end)`, con tiempos del tramo. Una palabra va con el tramo donde empieza.
fn words_in(words: &[AlignedWord], start: f64, end: f64) -> Vec<AlignedWord> {
    words
        .iter()
        .filter(|w| f64::from(w.inicio_seg) >= start - 1e-3 && f64::from(w.inicio_seg) < end - 1e-3)
        .map(|w| AlignedWord {
            texto: w.texto.clone(),
            inicio_seg: (f64::from(w.inicio_seg) - start).max(0.) as f32,
            fin_seg: (f64::from(w.fin_seg).min(end) - start).max(0.) as f32,
        })
        .collect()
}

/// El documento 3D final de un tramo, con las marcas resueltas y la boca de la voz que suena.
async fn segment_document(
    inner: &Inner,
    p: &Project,
    doc: &Montage,
    timeline: &Timeline,
    i: usize,
    voice: Option<&SegmentVoice<'_>>,
) -> Result<Option<String>, FerimentyError> {
    let (s, place) = (&doc.segments[i], &timeline.segments[i]);
    let fail = |e: String| {
        validation(vec![issue(
            "3d_direction",
            &format!("/segments/{i}"),
            format!("Tramo «{}»: {e}", s.id),
            Some("Los tiempos del documento son fracciones del tramo o anclas como \"@golpe\"."),
        )])
    };
    let seconds = place.end - place.start;
    if let Some(document) = &s.document {
        let mut value = document.clone();
        timeline.resolve_document(&mut value, i).map_err(fail)?;
        let data = scene3d::compile_document(inner, p, value, seconds)
            .await
            .map_err(fail)?;
        return match voice {
            Some(v) => scene3d::attach_segment_voice(p, None, data, v)
                .map(Some)
                .map_err(fail),
            None => Ok(Some(data)),
        };
    }
    let Some(b) = s.scene.as_deref().and_then(|s| beat_index(p, s)) else {
        return Ok(None);
    };
    let Some((data, _)) = scene3d::scene_document(inner, p, b).await? else {
        return Ok(None);
    };
    // Con su voz completa desde el primer fotograma es la misma toma del ensamblado normal.
    let own = s.voice_at == 0.
        && s.voice_scene().and_then(|v| beat_index(p, v)) == Some(b)
        && p.beats[b].audio.as_ref().is_some_and(|a| {
            (f64::from(a.duracion_real_seg / p.ajustes.video_pace()) - seconds).abs() < 0.034
        });
    match voice {
        _ if own => scene3d::scene_with_own_voice(inner, p, b, &data)
            .await
            .map(Some),
        Some(v) => scene3d::attach_segment_voice(p, Some(b), data, v)
            .map(Some)
            .map_err(fail),
        None => Ok(Some(data)),
    }
}

/// Prepara el montaje guardado para el ensamblador.
pub(crate) async fn prepare(
    ctx: &Ctx,
    p: &Project,
    doc: &Montage,
    base: &str,
    allow_raw: bool,
) -> Result<Prepared, FerimentyError> {
    let inner = &ctx.inner;
    let problems = missing(inner, p, doc).await?;
    if !problems.is_empty() {
        return Err(validation(problems));
    }
    let timeline = solve(inner, p, doc)?;
    let sound = soundtrack(ctx, p, doc, &timeline).await?;
    let captions = doc.captions.unwrap_or(p.ajustes.incluir_subtitulos);
    let fps = inner.cfg.fps.max(1);
    let size = p.ajustes.estilo.size();
    let silence = inner.path(&p.id, "work/audio/silencio.wav").await?;
    if !silence.is_file() {
        inner.d.assembler.silence(&silence, 0.1).await?;
    }
    let raw = allow_raw
        && inner.d.assembler.accepts_raw_frames()
        && inner.d.motion.reads_rgb24().await;
    let mut inputs = Vec::new();
    let mut pending = Vec::new();
    let kept = scene3d::mouth::kept_segments(inner, &p.id).await;
    let mut mouths = serde_json::Map::new();
    for (i, (s, place)) in doc.segments.iter().zip(&timeline.segments).enumerate() {
        if ctx.cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        let seconds = place.end - place.start;
        let frames = (seconds * f64::from(fps)).round() as u32;
        let words = words_in(&sound.words, place.start, place.end);
        let range = |t: f64| ((t * f64::from(mix::RATE)) as usize).min(sound.voice.len());
        let wav = mix::wav16(&sound.voice[range(place.start)..range(place.end)], true);
        let voice = SegmentVoice {
            seconds: seconds as f32,
            wav: &wav,
            words: &words,
        };
        let mut input = rp::BeatInput {
            tempo: 1.,
            beat_id: s.id.clone(),
            png: PathBuf::new(),
            wav: silence.clone(),
            png_sha256: String::new(),
            wav_sha256: "silencio".into(),
            audio_duration_s: seconds as f32,
            words: if captions { words.clone() } else { Vec::new() },
            fx: rp::ClipFx {
                movement: s.camera.unwrap_or(ferimenty_domain::CameraMove::None),
                amount: 2,
                ..Default::default()
            },
            second: None,
            motion: None,
            montage: Some(rp::CutInput {
                cut: PlanCut {
                    fade_in_s: s.fade_in,
                    fade_out_s: s.fade_out,
                    ..Default::default()
                },
                texts: Vec::new(),
            }),
        };
        let extra = input.montage.as_mut().expect("recién creado");
        for (t, (a, b)) in doc.texts.iter().zip(&timeline.texts) {
            let (a, b) = (a.max(place.start), b.min(place.end));
            if b - a > 0.01 {
                extra.texts.push(rp::TextCue {
                    text: t.text.clone(),
                    start_s: a - place.start,
                    end_s: b - place.start,
                    place: t.place.clone().unwrap_or_else(|| "bottom".into()),
                    scale: t.scale.unwrap_or(1.),
                    color: t.color.as_deref().unwrap_or("#FFFFFF").trim_start_matches('#').into(),
                });
            }
        }
        if let Some(m) = s.media.as_deref().and_then(|m| doc.stored(m)) {
            let path = inner.path(&p.id, &m.file).await?;
            input.png_sha256 = m.sha256.clone();
            if m.kind == "video" {
                extra.cut.format = media_kind::demuxer(&path).unwrap_or_default().into();
                extra.cut.video = Some(path);
                extra.cut.from_s = s.from;
            } else {
                input.png = path;
            }
            inputs.push(input);
            continue;
        }
        let mut html = String::new();
        let mut canvas = size;
        let mut scene_3d = segment_document(inner, p, doc, &timeline, i, Some(&voice)).await?;
        if let Some(data) = &mut scene_3d {
            if let Some(same) = scene3d::mouth::apply(data, &kept[&s.id]) {
                *data = same;
            }
            if let Some(speech) = scene3d::mouth::spoken(data) {
                mouths.insert(s.id.clone(), speech);
            }
            scene3d::engine_accepts(inner, data).await?;
            input.png_sha256 = "3d".into();
        } else {
            let b = s
                .scene
                .as_deref()
                .and_then(|s| beat_index(p, s))
                .ok_or_else(|| FerimentyError::NotFound(s.id.clone()))?;
            let scene = p.beats[b]
                .escena
                .as_ref()
                .ok_or_else(|| FerimentyError::NotFound(s.id.clone()))?;
            let png = scene
                .png
                .as_ref()
                .ok_or_else(|| FerimentyError::NotFound(s.id.clone()))?;
            input.png = inner.path(&p.id, &png.ruta).await?;
            input.png_sha256 = png.sha256.clone();
            if s.camera.is_none() {
                input.fx = rp::ClipFx::from_scene(
                    &scene.spec.camera,
                    scene.spec.transition_in.kind,
                    scene.spec.framing.as_ref(),
                );
            }
            if p.ajustes.render_engine != RenderEngine::AnimatedHtml {
                inputs.push(input);
                continue;
            }
            (html, canvas) = assemble::segment_motion(p, b, frames, fps, &wav)?;
        }
        let clip_raw = raw && scene_3d.is_some();
        let tag = match &scene_3d {
            Some(data) => assemble::clip_tag_3d(inner, data, clip_raw, canvas, fps, 1.),
            None => rp::motion_tag(&html, canvas, fps),
        };
        let dir = inner.path(&p.id, &format!("{base}/{i}")).await?;
        input.motion = Some(rp::MotionInput {
            frames_dir: dir.clone(),
            tag,
        });
        inputs.push(input);
        pending.push(PendingMotion::segment(
            i, &s.id, scene_3d, html, frames, dir, canvas, clip_raw,
        ));
    }
    scene3d::mouth::remember_segments(inner, &p.id, &mouths).await?;
    if pending.iter().any(PendingMotion::is_3d) {
        scene3d::require_engine(inner, &p.id).await?;
        if let Some(quota) = inner.quota() {
            quota.reserve_3d(&p.id).await?;
        }
    }
    Ok(Prepared {
        inputs,
        pending,
        soundtrack: sound.path,
        captions,
        limited_db: sound.limited_db,
    })
}

/// Vista legible: dónde cae cada cosa.
fn view(doc: &Montage, timeline: &Timeline) -> Value {
    let round = |v: f64| (v * 1000.).round() / 1000.;
    let place = |p: &montage::Placed| json!({"id": p.id, "start": round(p.start), "end": round(p.end)});
    json!({
        "seconds": round(timeline.seconds),
        "segments": timeline.segments.iter().map(place).collect::<Vec<_>>(),
        "tracks": timeline.tracks.iter().map(place).collect::<Vec<_>>(),
        "marks": timeline.marks.iter().map(|(k, v)| (k.clone(), json!(round(*v)))).collect::<serde_json::Map<_, _>>(),
        "texts": doc.texts.iter().zip(&timeline.texts).map(|(t, (a, b))| json!({"text": t.text, "start": round(*a), "end": round(*b)})).collect::<Vec<_>>(),
    })
}

impl App {
    /// Entrega (o quita, con `document = None`) el montaje. Los archivos se copian al proyecto.
    pub(crate) async fn save_montage(
        &self,
        id: &ProjectId,
        document: Option<Value>,
        expected: Option<u64>,
        dry_run: bool,
    ) -> Result<Value, FerimentyError> {
        let inner = &self.inner;
        inner.ensure_idle(id)?;
        let mut p = inner.load(id).await?;
        if let Some(expected) = expected
            && expected != p.version
        {
            return Err(FerimentyError::Conflict {
                expected,
                actual: p.version,
            });
        }
        let Some(document) = document else {
            if !dry_run {
                inner.d.artifacts.remove_file(id, MONTAGE).await?;
                inner.save(&mut p).await?;
            }
            return Ok(json!({"ok": true, "removed": true, "dry_run": dry_run, "version": p.version}));
        };
        let mut doc: Montage = serde_json::from_value(document).map_err(|e| {
            bad("/montage", format!("El montaje no tiene la forma esperada: {e}"), "Lee ferimenty://playbook/montaje.")
        })?;
        let previous = load(inner, id).await.ok().flatten();
        // Un nombre citado que no viene en `media` es el del montaje anterior: no hay que reenviar las rutas.
        let cited: Vec<String> = doc
            .segments
            .iter()
            .filter_map(|s| s.media.clone())
            .chain(doc.audio.iter().filter_map(|t| t.media.clone()))
            .collect();
        for name in cited {
            if !doc.media.contains_key(&name)
                && let Some(old) = previous.as_ref().and_then(|m| m.media.get(&name))
            {
                doc.media.insert(name, old.clone());
            }
        }
        let mut errors = Vec::new();
        for (name, entry) in &mut doc.media {
            let result = match entry {
                MediaEntry::Path(path) => {
                    let path = path.clone();
                    ingest(inner, id, name, &path).await.map(|m| *entry = MediaEntry::Stored(m))
                }
                // Lo ya guardado no se cree a ciegas: debe ser un archivo del proyecto.
                MediaEntry::Stored(m) => {
                    let known = previous.as_ref().is_some_and(|old| {
                        old.media.values().any(|v| matches!(v, MediaEntry::Stored(o) if o == m))
                    });
                    if known {
                        Ok(())
                    } else {
                        Err(bad(&format!("/media/{name}"), "Ese archivo no es de este proyecto.", "Indica su ruta absoluta."))
                    }
                }
            };
            match result {
                Ok(()) => {}
                Err(FerimentyError::Validation(r)) => errors.extend(r.errors),
                Err(e) => return Err(e),
            }
        }
        for (i, s) in doc.segments.iter_mut().enumerate() {
            let Some(path) = &s.document_file else { continue };
            let field = format!("/segments/{i}/document_file");
            let read = async {
                let file = local_file(path, &field, 2 * 1024 * 1024).await?;
                let bytes = tokio::fs::read(file).await.map_err(io)?;
                serde_json::from_slice::<Value>(&bytes)
                    .map_err(|e| bad(&field, format!("{path} no es JSON: {e}"), "Señala un documento 3D v2."))
            }
            .await;
            match read {
                Ok(value) if s.document.is_none() => {
                    s.document = Some(value);
                    s.document_file = None;
                }
                Ok(_) => {}
                Err(FerimentyError::Validation(r)) => errors.extend(r.errors),
                Err(e) => return Err(e),
            }
        }
        if !errors.is_empty() {
            return Err(validation(errors));
        }
        let timeline = solve(inner, &p, &doc)?;
        if has_3d(&doc) {
            scene3d::require_engine(inner, id).await?;
        }
        // Todos los documentos se compilan ya: un error se ve aquí y no al ensamblar.
        for (i, s) in doc.segments.iter().enumerate() {
            if s.document.is_none() {
                continue;
            }
            let checked = match segment_document(inner, &p, &doc, &timeline, i, None).await {
                Ok(Some(data)) => scene3d::engine_accepts(inner, &data).await,
                Ok(None) => Ok(()),
                Err(e) => Err(e),
            };
            match checked {
                Ok(()) => {}
                Err(FerimentyError::Validation(r)) => {
                    errors.extend(r.errors.into_iter().map(|mut e| {
                        e.path = format!("/segments/{i}");
                        e
                    }));
                }
                Err(e) => return Err(e),
            }
        }
        if !errors.is_empty() {
            return Err(validation(errors));
        }
        let bytes = serde_json::to_vec(&doc).map_err(|e| FerimentyError::Internal(e.to_string()))?;
        if bytes.len() > MAX_BYTES {
            return Err(bad("/montage", "El montaje supera 48 MB.", "Reduce los documentos de los tramos."));
        }
        if !dry_run {
            inner.d.artifacts.put_bytes(id, MONTAGE, &bytes).await?;
            inner.save(&mut p).await?;
        }
        let pending = missing(inner, &p, &doc).await?;
        let (_, estimated) = voices(&p);
        let used = voices_used(&doc);
        let estimated: Vec<String> = estimated.into_iter().filter(|s| used.contains(s)).collect();
        let mut out = view(&doc, &timeline);
        out["ok"] = json!(true);
        out["dry_run"] = json!(dry_run);
        out["version"] = json!(p.version);
        out["media"] = json!(doc.media);
        out["pending"] = json!(pending);
        out["ready_to_assemble"] = json!(pending.is_empty());
        if !estimated.is_empty() {
            out["warnings"] = json!([format!(
                "La duración de {} es estimada hasta que tenga voz: los tiempos anclados se moverán solos.",
                estimated.join(", ")
            )]);
        }
        Ok(out)
    }

    /// El montaje guardado, su línea de tiempo y, si se piden, fotogramas de algunos tramos 3D.
    pub(crate) async fn montage_view(
        &self,
        id: &ProjectId,
        preview: Vec<String>,
        max_px: u32,
    ) -> Result<MotionPreview, FerimentyError> {
        let inner = &self.inner;
        let p = inner.load(id).await?;
        let Some(doc) = load(inner, id).await? else {
            return Ok(MotionPreview {
                frames: Vec::new(),
                report: json!({"exists": false, "note": "Sin montaje propio: el video se ensambla escena por escena. Créalo con submit_montage."}),
            });
        };
        let timeline = solve(inner, &p, &doc)?;
        let pending = missing(inner, &p, &doc).await?;
        let mut report = view(&doc, &timeline);
        report["exists"] = json!(true);
        report["pending"] = json!(pending);
        report["ready_to_assemble"] = json!(pending.is_empty());
        let mut frames = Vec::new();
        let mut shown = Vec::new();
        for name in &preview {
            let i = doc
                .segments
                .iter()
                .position(|s| s.id == *name)
                .ok_or_else(|| bad("/preview", format!("No existe el tramo «{name}»."), "Usa los id de segments."))?;
            let Some(data) = segment_document(inner, &p, &doc, &timeline, i, None).await? else {
                shown.push(json!({"segment": name, "note": "No es un tramo 3D."}));
                continue;
            };
            let count = 5;
            let place = &timeline.segments[i];
            let step = (place.end - place.start) / f64::from(count - 1);
            let images = scene3d::preview_document(inner, &p, data, max_px, count).await?;
            shown.push(json!({
                "segment": name,
                "first_image": frames.len(),
                "images": images.len(),
                "seconds": (0..count).map(|k| ((place.start + step * f64::from(k)) * 100.).round() / 100.).collect::<Vec<_>>(),
            }));
            frames.extend(images);
        }
        report["previews"] = json!(shown);
        report["montage"] = json!(doc);
        Ok(MotionPreview { frames, report })
    }

    /// Lleva el montaje a una versión en otro idioma: los tiempos anclados siguen a la voz nueva y los textos en
    /// pantalla se cambian por los traducidos.
    pub(crate) async fn adopt_montage(
        &self,
        src: &Project,
        new_id: &ProjectId,
        texts: Option<Vec<String>>,
    ) -> Result<Value, FerimentyError> {
        let Some(mut doc) = load(&self.inner, &src.id).await? else {
            return Ok(Value::Null);
        };
        let mut untranslated = Vec::new();
        match texts {
            Some(texts) if texts.len() == doc.texts.len() => {
                for (t, new) in doc.texts.iter_mut().zip(texts) {
                    t.text = new;
                }
            }
            Some(texts) => {
                return Err(bad(
                    "/montage_texts",
                    format!("El montaje tiene {} textos en pantalla y llegaron {}.", doc.texts.len(), texts.len()),
                    "Entrega uno por cada texto de get_montage, en el mismo orden.",
                ));
            }
            None => untranslated.extend(doc.texts.iter().map(|t| t.text.clone())),
        }
        // Las escenas conservan su identificador en la versión, así que las citas siguen valiendo.
        let bytes = serde_json::to_vec(&doc).map_err(|e| FerimentyError::Internal(e.to_string()))?;
        self.inner.d.artifacts.put_bytes(new_id, MONTAGE, &bytes).await?;
        Ok(json!({
            "tramos": doc.segments.len(),
            "textos_por_traducir": untranslated,
            "archivos_compartidos": doc.media.len(),
        }))
    }
}
