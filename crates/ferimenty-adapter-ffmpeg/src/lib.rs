//! Adaptador del puerto `VideoAssembler` que ejecuta ffmpeg/ffprobe por CLI (docs/14 §6.3).
//!
//! `argv` explícito (nunca por shell); el plan y los argv los calcula `ferimenty-render-plan`.
//! Requiere un ffmpeg con libass (filtro `subtitles`): se verifica al construir.

use async_trait::async_trait;
use ferimenty_domain::{CancelToken, FerimentyError, MediaInfo, VoiceSampleInfo};
use ferimenty_ports::{
    AssembleRequest, AssembleResult, FrameSource, ProgressSink, RawClip, RawFrames, VideoAssembler,
};
use ferimenty_render_plan as rp;
use std::env::{self, consts::EXE_SUFFIX};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{ChildStdin, Command};

pub const HOMEBREW_FFMPEG: &str = "/opt/homebrew/opt/ffmpeg-full/bin/ffmpeg";

fn ext(msg: impl Into<String>) -> FerimentyError {
    FerimentyError::External {
        service: "ffmpeg".into(),
        message: msg.into(),
        retryable: false,
    }
}

/// Ruta absoluta sin depender del cwd posterior (no exige que exista ni resuelve enlaces).
fn abs(p: &Path) -> Result<PathBuf, FerimentyError> {
    std::path::absolute(p).map_err(io_err)
}

/// Texto de lista para el demuxer `concat`: `file '<ruta absoluta>'`; el apóstrofe se escapa
/// como `'\''` (dentro de comillas simples `\`, espacios y `:` son literales).
fn concat_list_abs(clips: &[PathBuf]) -> Result<String, FerimentyError> {
    let mut t = String::new();
    for c in clips {
        let a = abs(c)?;
        t.push_str(&format!(
            "file '{}'\n",
            a.to_string_lossy().replace('\'', "'\\''")
        ));
    }
    Ok(t)
}

fn io_err(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(e.to_string())
}

/// Configuración: ruta del binario (opcional) y de ffprobe (opcional).
#[derive(Clone, Debug, Default)]
pub struct FfmpegConfig {
    pub ffmpeg: Option<PathBuf>,
    pub ffprobe: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct FfmpegAssembler {
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
}

/// `true` si el binario lista el filtro `subtitles` (libass).
fn has_libass(bin: &Path) -> bool {
    std::process::Command::new(bin)
        .args(["-hide_banner", "-filters"])
        .stdin(Stdio::null())
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .any(|l| l.split_whitespace().nth(1) == Some("subtitles"))
        })
        .unwrap_or(false)
}

fn binary_name(name: &str) -> String {
    format!("{name}{EXE_SUFFIX}")
}

fn in_path(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    let executable = binary_name(name);
    env::split_paths(&path)
        .map(|dir| dir.join(&executable))
        .find(|p| p.is_file())
}

impl FfmpegAssembler {
    /// Busca ffmpeg (configurado, `PATH`, Homebrew `ffmpeg-full`) y exige libass.
    pub fn new(cfg: FfmpegConfig) -> Result<Self, FerimentyError> {
        let ffmpeg = match cfg.ffmpeg {
            Some(p) => {
                if !p.is_file() {
                    return Err(FerimentyError::ToolMissing(format!(
                        "ffmpeg no existe en {}",
                        p.display()
                    )));
                }
                if !has_libass(&p) {
                    return Err(no_libass(&[p]));
                }
                p
            }
            None => {
                let cands: Vec<PathBuf> = [in_path("ffmpeg"), Some(PathBuf::from(HOMEBREW_FFMPEG))]
                    .into_iter()
                    .flatten()
                    .filter(|p| p.is_file())
                    .collect();
                if cands.is_empty() {
                    return Err(FerimentyError::ToolMissing(
                        "ffmpeg no encontrado; instala FFmpeg con libass o configura la ruta"
                            .into(),
                    ));
                }
                cands
                    .iter()
                    .find(|p| has_libass(p))
                    .cloned()
                    .ok_or_else(|| no_libass(&cands))?
            }
        };
        let ffprobe = cfg
            .ffprobe
            .or_else(|| {
                ffmpeg
                    .parent()
                    .map(|d| d.join(binary_name("ffprobe")))
                    .filter(|p| p.is_file())
            })
            .or_else(|| in_path("ffprobe"))
            .ok_or_else(|| {
                FerimentyError::ToolMissing(
                    "ffprobe no encontrado junto a ffmpeg ni en PATH".into(),
                )
            })?;
        Ok(Self { ffmpeg, ffprobe })
    }

    pub fn ffmpeg_path(&self) -> &Path {
        &self.ffmpeg
    }
}

fn no_libass(tried: &[PathBuf]) -> FerimentyError {
    FerimentyError::ToolMissing(format!(
        "este ffmpeg no tiene libass (filtro `subtitles` ausente en `ffmpeg -filters`): {}. Instala uno con libass o configura su ruta",
        tried
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

struct Output {
    stdout: String,
    stderr: String,
}

/// Ejecuta un proceso con argv explícito; cancelable (mata el proceso al soltar).
async fn run(
    bin: &Path,
    args: &[String],
    cwd: Option<&Path>,
    cancel: Option<&CancelToken>,
) -> Result<Output, FerimentyError> {
    let mut cmd = Command::new(bin);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(c) = cwd {
        cmd.current_dir(c);
    }
    let child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            FerimentyError::ToolMissing(bin.display().to_string())
        } else {
            io_err(e)
        }
    })?;
    let mut wait = Box::pin(child.wait_with_output());
    let out = loop {
        tokio::select! {
            r = &mut wait => break r.map_err(io_err)?,
            _ = tokio::time::sleep(Duration::from_millis(50)) => {
                if cancel.is_some_and(CancelToken::is_cancelled) {
                    return Err(FerimentyError::Cancelled); // `wait` se suelta: kill_on_drop
                }
            }
        }
    };
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if !out.status.success() {
        let tail: String = stderr
            .chars()
            .rev()
            .take(1500)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        return Err(ext(format!(
            "{} falló ({}): {tail}",
            bin.display(),
            out.status
        )));
    }
    Ok(Output {
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr,
    })
}

/// Ruta del clip en la caché: la clave ya distingue imagen, audio, efectos, movimiento y lienzo.
fn clip_cache_path(
    cache_dir: &Path,
    clip: &ferimenty_domain::PlanClip,
    canvas: (u32, u32),
    fps: u32,
    frames: u32,
) -> PathBuf {
    cache_dir.join(format!(
        "{}-{}x{}-{fps}-{frames}.mov",
        sanitize_name(&clip.cache_key),
        canvas.0,
        canvas.1
    ))
}

/// El demuxer sale de la extensión y se fuerza: FFmpeg no adivina formatos que abran otros archivos.
fn media_format(media: &Path) -> Result<&'static str, FerimentyError> {
    ferimenty_domain::logic::media_kind::demuxer(media).ok_or_else(|| {
        FerimentyError::invalid(
            "media_format",
            "/media",
            format!("formato no admitido: {}", media.display()),
            "Usa mp4, mov, m4v, webm, mkv, wav, mp3, m4a, aac, flac, ogg u opus.",
        )
    })
}

fn sanitize_name(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

async fn cancelled(cancel: &CancelToken) {
    while !cancel.is_cancelled() {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Avance de un clip por tubería.
struct RawJob<'a> {
    beat_id: &'a str,
    step: u32,
    total: u32,
    frames: u32,
    frame_len: usize,
}

enum PumpError {
    Source(FerimentyError),
    /// FFmpeg dejó de leer: el motivo está en su stderr.
    Sink,
}

/// Pasa los fotogramas de uno en uno (la escritura frena al productor) y comprueba los bytes
/// exactos. Devuelve `true` si la toma no cambia.
async fn pump(
    source: &mut dyn RawFrames,
    sink: &mut ChildStdin,
    job: &RawJob<'_>,
    progress: &dyn ProgressSink,
) -> Result<bool, PumpError> {
    let short = |done: u32| {
        PumpError::Source(FerimentyError::External {
            service: "ferimenty-3d".into(),
            message: format!(
                "salida RGB inválida en {}: {done} de {} fotogramas, o bytes de más",
                job.beat_id, job.frames
            ),
            retryable: false,
        })
    };
    let mut frame = vec![0u8; job.frame_len];
    let mut first = Vec::new();
    let (mut filled, mut done, mut still) = (0usize, 0u32, true);
    loop {
        let n = source
            .read(&mut frame[filled..])
            .await
            .map_err(PumpError::Source)?;
        if n == 0 {
            break;
        }
        if done == job.frames {
            return Err(short(done));
        }
        filled += n;
        if filled < job.frame_len {
            continue;
        }
        filled = 0;
        if done == 0 {
            first.clone_from(&frame);
        } else if still {
            still = first == frame;
        }
        sink.write_all(&frame).await.map_err(|_| PumpError::Sink)?;
        done += 1;
        if done % 15 == 0 || done == job.frames {
            progress.emit(
                job.step,
                job.total,
                &format!("escena {}: fotograma {done}/{}", job.beat_id, job.frames),
            );
        }
    }
    source.finish().await.map_err(PumpError::Source)?;
    if done != job.frames || filled != 0 {
        return Err(short(done));
    }
    sink.flush().await.map_err(|_| PumpError::Sink)?;
    Ok(still && job.frames > 1)
}

impl FfmpegAssembler {
    /// Codifica un clip desde la tubería. Ante cualquier fallo no quedan procesos ni `out`.
    async fn encode_raw(
        &self,
        argv: &[String],
        mut source: Box<dyn RawFrames>,
        job: RawJob<'_>,
        out: &Path,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<bool, FerimentyError> {
        let spawned = Command::new(&self.ffmpeg)
            .args(argv)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(e) => {
                source.abort().await;
                return Err(io_err(e));
            }
        };
        let (Some(mut sink), Some(mut errors)) = (child.stdin.take(), child.stderr.take()) else {
            source.abort().await;
            let _ = child.kill().await;
            return Err(ext("sin tuberías"));
        };
        let log = tokio::spawn(async move {
            let (mut tail, mut chunk) = (Vec::new(), [0u8; 4096]);
            while let Ok(n @ 1..) = errors.read(&mut chunk).await {
                tail.extend_from_slice(&chunk[..n]);
                tail.drain(..tail.len().saturating_sub(1500));
            }
            String::from_utf8_lossy(&tail).into_owned()
        });
        // El mismo margen por fotograma que la captura JPEG.
        let budget = Duration::from_secs(30 + u64::from(job.frames) / 2);
        let result = {
            let work = async {
                let still = pump(source.as_mut(), &mut sink, &job, progress).await;
                // Cerrar la entrada antes de esperar: FFmpeg termina al ver el fin.
                drop(sink);
                match still {
                    Ok(still) => {
                        let status = child
                            .wait()
                            .await
                            .map_err(|e| PumpError::Source(io_err(e)))?;
                        if status.success() {
                            Ok(still)
                        } else {
                            Err(PumpError::Sink)
                        }
                    }
                    Err(e) => Err(e),
                }
            };
            tokio::select! {
                r = work => r,
                () = cancelled(cancel) => Err(PumpError::Source(FerimentyError::Cancelled)),
                () = tokio::time::sleep(budget) => {
                    Err(PumpError::Source(ext(format!("tiempo agotado en {}", job.beat_id))))
                }
            }
        };
        match result {
            Ok(still) => Ok(still),
            Err(e) => {
                source.abort().await;
                let _ = child.kill().await;
                let _ = tokio::fs::remove_file(out).await;
                Err(match e {
                    PumpError::Source(e) => e,
                    PumpError::Sink => ext(format!(
                        "ffmpeg no terminó el clip {}: {}",
                        job.beat_id,
                        log.await.unwrap_or_default()
                    )),
                })
            }
        }
    }

    async fn assemble_with(
        &self,
        req: AssembleRequest,
        source: Option<&dyn FrameSource>,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<AssembleResult, FerimentyError> {
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        let mut req = req;
        req.out_mp4 = abs(&req.out_mp4)?;
        for c in &mut req.plan.clips {
            // Un tramo 3D o de video no tiene imagen de respaldo.
            if !c.png.as_os_str().is_empty() {
                c.png = abs(&c.png)?;
            }
            c.wav = abs(&c.wav)?;
            if let Some(d) = c.frames_dir.as_mut() {
                *d = abs(d)?;
            }
        }
        if let Some(p) = req.plan.ass_path.as_mut() {
            *p = abs(p)?;
        }
        if let Some(p) = req.plan.fonts_dir.as_mut() {
            *p = abs(p)?;
        }
        let plan = &req.plan;
        if plan.clips.is_empty() {
            return Err(FerimentyError::Internal("plan sin clips".into()));
        }
        let fps = plan.fps.max(1);
        let canvas = plan.size();
        let out_dir = req
            .out_mp4
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let stem = req
            .out_mp4
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "video".into());
        tokio::fs::create_dir_all(&out_dir).await.map_err(io_err)?;
        let cache_dir = out_dir.join(".clips");
        let work = out_dir.join(format!(".work-{}", sanitize_name(&stem)));
        let _ = tokio::fs::remove_dir_all(&work).await;
        tokio::fs::create_dir_all(&cache_dir)
            .await
            .map_err(io_err)?;
        tokio::fs::create_dir_all(&work).await.map_err(io_err)?;

        let result = self
            .assemble_inner(
                &req, source, progress, cancel, fps, canvas, &cache_dir, &work, &stem,
            )
            .await;
        let _ = tokio::fs::remove_dir_all(&work).await;
        result
    }
}

#[async_trait]
impl VideoAssembler for FfmpegAssembler {
    async fn assemble(
        &self,
        req: AssembleRequest,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<AssembleResult, FerimentyError> {
        self.assemble_with(req, None, progress, cancel).await
    }

    fn accepts_raw_frames(&self) -> bool {
        true
    }

    async fn assemble_raw(
        &self,
        req: AssembleRequest,
        source: &dyn FrameSource,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<AssembleResult, FerimentyError> {
        self.assemble_with(req, Some(source), progress, cancel)
            .await
    }

    async fn silence(&self, out_wav: &Path, seconds: f32) -> Result<(), FerimentyError> {
        let out_wav = abs(out_wav)?;
        if let Some(d) = out_wav.parent() {
            tokio::fs::create_dir_all(d).await.map_err(io_err)?;
        }
        run(
            &self.ffmpeg,
            &rp::silence_argv(&out_wav, seconds),
            None,
            None,
        )
        .await
        .map(|_| ())
    }

    async fn cache_raw_clip(
        &self,
        req: &AssembleRequest,
        source: &dyn FrameSource,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<bool, FerimentyError> {
        let [clip] = req.plan.clips.as_slice() else {
            return Ok(false);
        };
        if clip.frames_dir.is_none() || clip.second.is_some() || cancel.is_cancelled() {
            return Ok(false);
        }
        let out = abs(&req.out_mp4)?;
        let dir = out
            .parent()
            .ok_or_else(|| ext("falta directorio de clips"))?
            .join(".clips");
        let fps = req.plan.fps.max(1);
        let frames = rp::frames_for(clip.duration_s, fps);
        let cached = clip_cache_path(&dir, clip, req.plan.size(), fps, frames);
        if cached.is_file() {
            return Ok(false);
        }
        tokio::fs::create_dir_all(&dir).await.map_err(io_err)?;
        let Some(raw) = source.open(0).await? else {
            return Ok(false);
        };
        self.write_clip(req, 0, Some(raw), &cached, (0, 1), progress, cancel, true)
            .await?;
        Ok(true)
    }

    async fn clip_is_cached(&self, req: &AssembleRequest, index: usize) -> bool {
        let plan = &req.plan;
        let (Some(clip), Ok(out)) = (plan.clips.get(index), abs(&req.out_mp4)) else {
            return false;
        };
        let Some(dir) = out.parent() else {
            return false;
        };
        let fps = plan.fps.max(1);
        let frames = rp::frames_for(clip.duration_s, fps);
        clip_cache_path(&dir.join(".clips"), clip, plan.size(), fps, frames).is_file()
    }

    async fn probe(&self, media: &Path) -> Result<MediaInfo, FerimentyError> {
        if !media.exists() {
            return Err(FerimentyError::NotFound(media.display().to_string()));
        }
        let media = abs(media)?;
        let o = run(&self.ffprobe, &rp::ffprobe_argv(&media), None, None).await?;
        rp::parse_ffprobe(&o.stdout).map_err(ext)
    }

    async fn verify_media(
        &self,
        media: &Path,
        cancel: &CancelToken,
    ) -> Result<u64, FerimentyError> {
        let media = abs(media)?;
        let argv = rp::argv::verify_argv(&media, media_format(&media)?);
        let out = run(&self.ffmpeg, &argv, None, Some(cancel)).await?;
        Ok(rp::argv::verified_frames(&out.stdout))
    }

    async fn decode_audio(
        &self,
        media: &Path,
        from_s: f64,
        seconds: f64,
        tempo: f64,
        out: &Path,
        cancel: &CancelToken,
    ) -> Result<(), FerimentyError> {
        let (media, out) = (abs(media)?, abs(out)?);
        let argv =
            rp::argv::decode_audio_argv(&media, media_format(&media)?, from_s, seconds, tempo, &out);
        run(&self.ffmpeg, &argv, None, Some(cancel)).await.map(|_| ())
    }

    async fn normalize_voice_sample(
        &self,
        input: &Path,
        kind_format: &str,
        out_wav: &Path,
        min_s: f32,
        max_s: f32,
        keep_s: f32,
    ) -> Result<VoiceSampleInfo, FerimentyError> {
        voice_sample::normalize(self, input, kind_format, out_wav, min_s, max_s, keep_s).await
    }
}

/// Decodificación segura de las muestras de voz (contrato v14, ENT-3).
mod voice_sample {
    use super::*;
    use serde_json::Value;

    const DECODE_TIMEOUT: Duration = Duration::from_secs(90);
    /// Por debajo de este volumen medio la muestra es silencio.
    const SILENT_DBFS: f32 = -55.0;
    const OUT_RATE: u32 = 24_000;

    fn bad(code: &str, message: impl Into<String>, hint: &str) -> FerimentyError {
        FerimentyError::invalid(code, "/muestra", message, hint)
    }

    /// Como `run`, pero con tope de tiempo: un archivo hostil no cuelga el servidor.
    async fn run_limited(bin: &Path, args: &[String]) -> Result<Output, FerimentyError> {
        match tokio::time::timeout(DECODE_TIMEOUT, run(bin, args, None, None)).await {
            Ok(r) => r,
            Err(_) => Err(bad(
                "sample_malformed",
                "la muestra tardó demasiado en decodificarse",
                "usa un audio normal de unos 30 segundos",
            )),
        }
    }

    pub(super) async fn normalize(
        a: &FfmpegAssembler,
        input: &Path,
        fmt: &str,
        out_wav: &Path,
        min_s: f32,
        max_s: f32,
        keep_s: f32,
    ) -> Result<VoiceSampleInfo, FerimentyError> {
        let input = abs(input)?;
        let out_wav = abs(out_wav)?;
        if !input.is_file() {
            return Err(FerimentyError::NotFound(input.display().to_string()));
        }
        let malformed = |what: &str| {
            bad(
                "sample_malformed",
                format!("la muestra no se puede leer como audio ({what})"),
                "exporta la grabación de nuevo como WAV o MP3 de una sola voz",
            )
        };
        // 1. ffprobe con el demuxer forzado: no se auto-detecta ningún otro.
        let probe_args: Vec<String> = [
            "-v",
            "error",
            "-f",
            fmt,
            "-protocol_whitelist",
            "file",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ]
        .iter()
        .map(|s| (*s).to_string())
        .chain([input.display().to_string()])
        .collect();
        let o = match run_limited(&a.ffprobe, &probe_args).await {
            Ok(o) => o,
            Err(FerimentyError::External { .. }) => return Err(malformed("ffprobe")),
            Err(e) => return Err(e),
        };
        let v: Value = serde_json::from_str(&o.stdout).map_err(|_| malformed("json"))?;
        let streams = v["streams"].as_array().cloned().unwrap_or_default();
        let audio = streams
            .iter()
            .filter(|s| s["codec_type"] == "audio")
            .count();
        let others = streams
            .iter()
            .filter(|s| s["codec_type"] != "audio")
            .count();
        if audio == 0 {
            return Err(bad(
                "sample_no_audio",
                "el archivo no contiene una pista de audio",
                "sube una grabación de voz",
            ));
        }
        if others > 0 {
            return Err(bad(
                "sample_not_audio_only",
                "el archivo trae vídeo, subtítulos u otras pistas",
                "exporta solo el audio (WAV o MP3)",
            ));
        }
        let original = v["format"]["duration"]
            .as_str()
            .and_then(|d| d.parse::<f32>().ok())
            .or_else(|| {
                streams
                    .iter()
                    .find_map(|s| s["duration"].as_str()?.parse::<f32>().ok())
            })
            .unwrap_or(0.0);
        if !original.is_finite() || original <= 0.0 {
            return Err(bad(
                "sample_empty",
                "la muestra no tiene duración",
                "graba al menos 3 segundos de voz",
            ));
        }
        if original < min_s {
            return Err(bad(
                "sample_too_short",
                format!("la muestra dura {original:.1} s; el mínimo es {min_s:.0} s"),
                "graba entre 20 y 30 segundos de voz clara",
            ));
        }
        if original > max_s {
            return Err(bad(
                "sample_too_long",
                format!("la muestra dura {original:.1} s; el máximo es {max_s:.0} s"),
                "recorta la grabación a unos 30 segundos",
            ));
        }
        // 2. Decodificar a WAV mono 24 kHz, sin metadatos, recortado.
        if let Some(d) = out_wav.parent() {
            tokio::fs::create_dir_all(d).await.map_err(io_err)?;
        }
        let dec: Vec<String> = [
            "-nostdin",
            "-v",
            "error",
            "-f",
            fmt,
            "-protocol_whitelist",
            "file",
            "-i",
        ]
        .iter()
        .map(|s| (*s).to_string())
        .chain([input.display().to_string()])
        .chain(
            [
                "-map",
                "0:a:0",
                "-vn",
                "-sn",
                "-dn",
                "-map_metadata",
                "-1",
                "-t",
                &format!("{keep_s:.3}"),
                "-ac",
                "1",
                "-ar",
                &OUT_RATE.to_string(),
                "-c:a",
                "pcm_s16le",
                "-f",
                "wav",
                "-y",
            ]
            .iter()
            .map(|s| (*s).to_string()),
        )
        .chain([out_wav.display().to_string()])
        .collect();
        match run_limited(&a.ffmpeg, &dec).await {
            Ok(_) => {}
            Err(FerimentyError::External { .. }) => {
                let _ = tokio::fs::remove_file(&out_wav).await;
                return Err(malformed("ffmpeg"));
            }
            Err(e) => return Err(e),
        }
        // La duración real es la del WAV escrito (un WAV truncado dice más de lo que trae).
        let len = tokio::fs::metadata(&out_wav).await.map_err(io_err)?.len();
        let duration = len.saturating_sub(44) as f32 / (OUT_RATE as f32 * 2.0);
        if duration < min_s {
            let _ = tokio::fs::remove_file(&out_wav).await;
            return Err(bad(
                "sample_too_short",
                format!("solo se pudo leer {duration:.1} s de audio; el mínimo es {min_s:.0} s"),
                "el archivo parece truncado: grábalo o expórtalo de nuevo",
            ));
        }
        // 3. Volumen medio: rechaza silencio.
        let vd: Vec<String> = ["-nostdin", "-v", "info", "-i"]
            .iter()
            .map(|s| (*s).to_string())
            .chain([out_wav.display().to_string()])
            .chain(
                ["-af", "volumedetect", "-f", "null", "-"]
                    .iter()
                    .map(|s| (*s).to_string()),
            )
            .collect();
        let o = run_limited(&a.ffmpeg, &vd).await?;
        let mean = o
            .stderr
            .lines()
            .find_map(|l| l.split("mean_volume:").nth(1))
            .and_then(|r| r.trim().trim_end_matches("dB").trim().parse::<f32>().ok())
            .unwrap_or(-91.0);
        if mean < SILENT_DBFS {
            let _ = tokio::fs::remove_file(&out_wav).await;
            return Err(bad(
                "sample_silent",
                format!("la muestra es casi silencio (volumen medio {mean:.0} dBFS)"),
                "graba más cerca del micrófono, con voz clara",
            ));
        }
        Ok(VoiceSampleInfo {
            original_duration_s: original,
            duration_s: duration,
            mean_dbfs: mean,
            sample_rate: OUT_RATE,
        })
    }
}

impl FfmpegAssembler {
    /// Same encoder and settings for foreground assembly and speculative clips.
    #[allow(clippy::too_many_arguments)]
    async fn write_clip(
        &self,
        req: &AssembleRequest,
        index: usize,
        raw: Option<RawClip>,
        cached: &Path,
        (step, total): (u32, u32),
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
        background: bool,
    ) -> Result<bool, FerimentyError> {
        let c = &req.plan.clips[index];
        let fps = req.plan.fps.max(1);
        let canvas = req.plan.size();
        let f = rp::frames_for(c.duration_s, fps);
        let fx = rp::ClipFx::from_clip(c);
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = cached.with_extension(format!("{}-{seq}.part.mov", std::process::id()));
        let sub_path = tmp.with_extension("ass");
        let local = req.plan.clip_ass.get(index).filter(|t| !t.is_empty());
        let result = async {
            let mut stationary = false;
            let mut raw = raw;
            if let Some(ass) = local
                && let Err(e) = tokio::fs::write(&sub_path, ass).await
            {
                if let Some(c) = &mut raw {
                    c.stream.abort().await;
                }
                return Err(io_err(e));
            }
            let text = local.map(|_| rp::SubtitleFilter {
                ass: sub_path.to_string_lossy().into_owned(),
                fonts_dir: None,
            });
            let mut job = rp::ClipJob {
                png: &c.png,
                wav: &c.wav,
                tempo: c.tempo,
                frames: f,
                fps,
                canvas,
                fx: &fx,
                out: &tmp,
                frames_dir: c.frames_dir.as_deref(),
                second: c.second.as_ref().map(|shot| rp::SecondClipJob {
                    png: &shot.png,
                    cut_frame: shot.cut_frame,
                    fx: rp::ClipFx::from_shot(shot),
                }),
                raw: None,
                cut: c.cut.as_ref(),
            };
            if let Some(RawClip {
                width,
                height,
                frames,
                mut stream,
            }) = raw
            {
                let frame_len = u64::from(width)
                    .checked_mul(u64::from(height))
                    .and_then(|n| n.checked_mul(3))
                    .filter(|n| n.checked_mul(u64::from(f)).is_some() && *n > 0)
                    .and_then(|n| usize::try_from(n).ok());
                let Some(frame_len) = frame_len.filter(|_| frames == f) else {
                    stream.abort().await;
                    return Err(FerimentyError::Internal(format!(
                        "{}: el productor no coincide con el plan ({width}x{height}, {frames} de {f})",
                        c.beat_id
                    )));
                };
                job.raw = Some((width, height));
                let raw_job = RawJob {
                    beat_id: &c.beat_id,
                    step,
                    total,
                    frames,
                    frame_len,
                };
                let argv = rp::argv::clip_argv_with_text(&job, text.as_ref());
                if self
                    .encode_raw(&argv, stream, raw_job, &tmp, progress, cancel)
                    .await?
                {
                    stationary = true;
                }
            } else {
                let argv = rp::argv::clip_argv_with_text(&job, text.as_ref());
                run(&self.ffmpeg, &argv, None, Some(cancel)).await?;
            }
            if cancel.is_cancelled() {
                return Err(FerimentyError::Cancelled);
            }
            // Preserve the motion diagnostic when assembly reuses a pre-rendered clip.
            if stationary && background {
                tokio::fs::write(cached.with_extension("still"), b"1").await.map_err(io_err)?;
            }
            tokio::fs::rename(&tmp, cached).await.map_err(io_err)?;
            Ok(stationary)
        }.await;
        if local.is_some() {
            let _ = tokio::fs::remove_file(&sub_path).await;
        }
        if result.is_err() {
            let _ = tokio::fs::remove_file(&tmp).await;
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    async fn assemble_inner(
        &self,
        req: &AssembleRequest,
        source: Option<&dyn FrameSource>,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
        fps: u32,
        canvas: (u32, u32),
        cache_dir: &Path,
        work: &Path,
        stem: &str,
    ) -> Result<AssembleResult, FerimentyError> {
        let plan = &req.plan;
        let baked = !plan.clip_ass.is_empty();
        if baked && (plan.clip_ass.len() != plan.clips.len() || plan.ass_path.is_none()) {
            return Err(ext("plan de subtítulos por clip incompleto"));
        }
        let parts: Vec<Vec<usize>> = if plan.parts.is_empty() {
            vec![(0..plan.clips.len()).collect()]
        } else {
            plan.parts.clone()
        };
        let total = (plan.clips.len() + parts.len()) as u32;
        let mut step = 0u32;

        // 1) un clip por beat (reutilizando los ya renderizados con la misma clave)
        let mut clip_paths: Vec<PathBuf> = Vec::with_capacity(plan.clips.len());
        let mut frames: Vec<u32> = Vec::with_capacity(plan.clips.len());
        let mut reused = 0usize;
        let mut still: Vec<&str> = Vec::new();
        for (index, c) in plan.clips.iter().enumerate() {
            if cancel.is_cancelled() {
                return Err(FerimentyError::Cancelled);
            }
            let f = rp::frames_for(c.duration_s, fps);
            frames.push(f);
            let cached = clip_cache_path(cache_dir, c, canvas, fps, f);
            if !cached.is_file() {
                let raw = match source {
                    Some(source) if c.frames_dir.is_some() => source.open(index).await?,
                    _ => None,
                };
                if self
                    .write_clip(
                        req,
                        index,
                        raw,
                        &cached,
                        (step, total),
                        progress,
                        cancel,
                        false,
                    )
                    .await?
                {
                    still.push(&c.beat_id);
                }
            } else {
                reused += 1;
                if cached.with_extension("still").is_file() {
                    still.push(&c.beat_id);
                }
            }
            clip_paths.push(cached);
            step += 1;
            progress.emit(step, total, &format!("clip {}", c.beat_id));
        }

        // 2) Concatenar por parte. Solo aplicar ASS si los clips aún no lo llevan.
        let ass_text = match &plan.ass_path {
            Some(p) => Some(
                tokio::fs::read_to_string(p)
                    .await
                    .map_err(|e| ext(format!("no se pudo leer {}: {e}", p.display())))?,
            ),
            None => None,
        };
        let fonts = plan
            .fonts_dir
            .as_ref()
            .map(|d| d.to_string_lossy().into_owned());
        let mut outputs: Vec<PathBuf> = vec![];
        let mut offset = 0u64; // frames
        for (pi, idxs) in parts.iter().enumerate() {
            if cancel.is_cancelled() {
                return Err(FerimentyError::Cancelled);
            }
            let out = if parts.len() == 1 {
                req.out_mp4.clone()
            } else {
                req.out_mp4
                    .with_file_name(format!("{stem}_p{}.mp4", pi + 1))
            };
            let refs: Vec<PathBuf> = idxs.iter().map(|&i| clip_paths[i].clone()).collect();
            let list_path = abs(&work.join(format!("list_p{}.txt", pi + 1)))?;
            tokio::fs::write(&list_path, concat_list_abs(&refs)?)
                .await
                .map_err(io_err)?;
            let part_frames: u64 = idxs.iter().map(|&i| u64::from(frames[i])).sum();
            let subs = match &ass_text {
                Some(_) if baked => None,
                Some(t) => {
                    let (s, e) = (
                        offset as f64 / f64::from(fps),
                        (offset + part_frames) as f64 / f64::from(fps),
                    );
                    let name = format!("captions_p{}.ass", pi + 1);
                    let body = if parts.len() == 1 {
                        t.clone()
                    } else {
                        rp::slice_ass(t, s, e)
                    };
                    let ass_abs = abs(&work.join(&name))?;
                    tokio::fs::write(&ass_abs, body).await.map_err(io_err)?;
                    Some(rp::SubtitleFilter {
                        ass: ass_abs.to_string_lossy().into_owned(),
                        fonts_dir: fonts.clone(),
                    })
                }
                None => None,
            };
            offset += part_frames;
            let tmp = work.join(format!("out_p{}.mp4", pi + 1));
            let mix = match &plan.soundtrack {
                Some(_) if parts.len() > 1 => {
                    return Err(ext("un montaje con mezcla propia sale en una sola parte"));
                }
                Some(path) => Some(abs(path)?),
                None => None,
            };
            let argv = rp::assemble_argv_with(&list_path, subs.as_ref(), mix.as_deref(), &tmp);
            run(&self.ffmpeg, &argv, None, Some(cancel)).await?;
            tokio::fs::rename(&tmp, &out)
                .await
                .or_else(|_| std::fs::copy(&tmp, &out).map(|_| ()))
                .map_err(io_err)?;
            outputs.push(out);
            step += 1;
            progress.emit(step, total, &format!("parte {}/{}", pi + 1, parts.len()));
        }

        // 3) verificación y reporte
        let mut duration = 0.0f32;
        let mut audio_present = true;
        let mut black = 0usize;
        for o in &outputs {
            let m = self.probe(o).await?;
            duration += m.duration_s;
            audio_present &= m.has_audio && m.has_video;
            let bd = ["-hide_banner", "-nostdin", "-i"]
                .map(String::from)
                .into_iter()
                .chain([o.to_string_lossy().into_owned()])
                .chain(
                    [
                        "-vf",
                        "blackdetect=d=0.5:pic_th=0.98",
                        "-an",
                        "-f",
                        "null",
                        "-",
                    ]
                    .map(String::from),
                )
                .collect::<Vec<_>>();
            black += rp::count_black_intervals(
                &run(&self.ffmpeg, &bd, None, Some(cancel)).await?.stderr,
            );
        }
        let events = ass_text.as_deref().map_or(0, rp::count_events);
        Ok(AssembleResult {
            duration_s: duration,
            parts: outputs,
            report: serde_json::json!({
                "audio_present": audio_present,
                "words_in_subtitles_pct": if plan.ass_path.is_none() { serde_json::Value::Null } else { serde_json::json!(if events > 0 { 100.0 } else { 0.0 }) },
                "subtitle_events": events,
                "video_stream_copy": baked || ass_text.is_none(),
                "black_frames": black,
                "clips_total": plan.clips.len(),
                "clips_reused": reused,
                "static_clips": still,
            }),
        })
    }
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn missing_configured_binary_is_tool_missing() {
        let e = FfmpegAssembler::new(FfmpegConfig {
            ffmpeg: Some("/no/existe/ffmpeg".into()),
            ffprobe: None,
        })
        .unwrap_err();
        assert!(matches!(e, FerimentyError::ToolMissing(m) if m.contains("/no/existe")));
    }

    #[test]
    fn binary_without_libass_gives_clear_error() {
        // `/usr/bin/true` existe pero no lista filtros
        if Path::new("/usr/bin/true").is_file() {
            let e = FfmpegAssembler::new(FfmpegConfig {
                ffmpeg: Some("/usr/bin/true".into()),
                ffprobe: None,
            })
            .unwrap_err();
            assert!(matches!(e, FerimentyError::ToolMissing(m) if m.contains("libass")));
        }
    }

    #[test]
    fn concat_list_is_absolute_and_escapes_quotes() {
        let name = if cfg!(windows) {
            "it's a clip.mp4"
        } else {
            "it's a:b\\c.mp4"
        };
        let clip = Path::new("data").join(name);
        let absolute = abs(&clip).unwrap();
        let expected = absolute.to_string_lossy().replace('\'', "'\\''");
        assert_eq!(
            concat_list_abs(&[clip]).unwrap(),
            format!("file '{expected}'\n")
        );
    }

    #[test]
    fn subtitles_filter_escapes_specials() {
        let f = rp::subtitles_filter(&rp::SubtitleFilter {
            ass: "/a b/it's:[x],y\\z.ass".into(),
            fonts_dir: None,
        });
        assert!(f.contains("\\[x\\]\\,y") && !f.contains("x],"), "{f}");
    }

    #[test]
    fn sanitize() {
        assert_eq!(sanitize_name("a/b c|d"), "a_b_c_d");
    }
}
