//! `FakeAssembler`: escribe un MP4 placeholder (1 s, `assets/placeholder.mp4`).

use crate::audio::{wav_info, write_silence_wav};
use async_trait::async_trait;
use ferimenty_domain::{CancelToken, FerimentyError, MediaInfo, VoiceSampleInfo};
use ferimenty_ports::{AssembleRequest, AssembleResult, ProgressSink, VideoAssembler};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const PLACEHOLDER_MP4: &[u8] = include_bytes!("../assets/placeholder.mp4");

#[derive(Default)]
pub struct FakeAssembler {
    durations: Mutex<HashMap<PathBuf, f32>>,
    /// Claves de clip ya «renderizadas»: imita la caché `.clips` del ensamblador real.
    clips: Mutex<std::collections::HashSet<String>>,
    /// Lo que `probe` responde de cualquier video.
    video: Mutex<Option<MediaInfo>>,
}

impl FakeAssembler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Todos los videos miden esto a partir de ahora.
    pub fn every_video_is(&self, info: MediaInfo) {
        *self.video.lock().unwrap() = Some(info);
    }
}

fn io_err(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(e.to_string())
}

#[async_trait]
impl VideoAssembler for FakeAssembler {
    async fn assemble(
        &self,
        req: AssembleRequest,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<AssembleResult, FerimentyError> {
        let total = req.plan.clips.len().max(1) as u32;
        let mut duration = 0.0f32;
        let mut reused = 0usize;
        for (i, c) in req.plan.clips.iter().enumerate() {
            if !self.clips.lock().unwrap().insert(c.cache_key.clone()) {
                reused += 1;
            }
            if cancel.is_cancelled() {
                return Err(FerimentyError::Cancelled);
            }
            duration += c.duration_s;
            progress.emit(i as u32 + 1, total, &format!("clip {}", c.beat_id));
        }
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        if let Some(parent) = req.out_mp4.parent() {
            std::fs::create_dir_all(parent).map_err(io_err)?;
        }
        let mut parts = Vec::new();
        let mut durs = self.durations.lock().unwrap();
        if req.plan.parts.len() > 1 {
            let stem = req
                .out_mp4
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            for (i, idxs) in req.plan.parts.iter().enumerate() {
                let p = req.out_mp4.with_file_name(format!("{stem}_p{}.mp4", i + 1));
                std::fs::write(&p, PLACEHOLDER_MP4).map_err(io_err)?;
                let d = idxs
                    .iter()
                    .filter_map(|&k| req.plan.clips.get(k))
                    .map(|c| c.duration_s)
                    .sum();
                durs.insert(p.clone(), d);
                parts.push(p);
            }
        } else {
            std::fs::write(&req.out_mp4, PLACEHOLDER_MP4).map_err(io_err)?;
            durs.insert(req.out_mp4.clone(), duration);
            parts.push(req.out_mp4.clone());
        }
        Ok(AssembleResult {
            duration_s: duration,
            parts,
            report: serde_json::json!({
                "audio_present": true,
                "words_in_subtitles_pct": 100.0,
                "black_frames": 0,
                "clips_total": req.plan.clips.len(),
                "clips_reused": reused,
            }),
        })
    }

    /// Silencio de la duración pedida: cubre el flujo, no el sonido.
    async fn decode_audio(
        &self,
        media: &Path,
        _from_s: f64,
        seconds: f64,
        _tempo: f64,
        out: &Path,
        _cancel: &CancelToken,
    ) -> Result<(), FerimentyError> {
        if !media.exists() {
            return Err(FerimentyError::NotFound(media.display().to_string()));
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(io_err)?;
        }
        std::fs::write(out, vec![0u8; (seconds.min(120.) * 48_000.) as usize * 8]).map_err(io_err)
    }

    async fn silence(&self, out_wav: &Path, seconds: f32) -> Result<(), FerimentyError> {
        write_silence_wav(out_wav, seconds)
    }

    /// Solo entiende WAV (lo demás es «malformado»): cubre el flujo, no la decodificación real.
    async fn normalize_voice_sample(
        &self,
        input: &Path,
        _kind_format: &str,
        out_wav: &Path,
        min_s: f32,
        max_s: f32,
        _keep_s: f32,
    ) -> Result<VoiceSampleInfo, FerimentyError> {
        let bad = |code: &str, msg: &str| FerimentyError::invalid(code, "/muestra", msg, "prueba");
        let (d, rate) = wav_info(input).map_err(|_| bad("sample_malformed", "no es un WAV"))?;
        if d < min_s {
            return Err(bad("sample_too_short", "muy corta"));
        }
        if d > max_s {
            return Err(bad("sample_too_long", "muy larga"));
        }
        std::fs::copy(input, out_wav).map_err(io_err)?;
        Ok(VoiceSampleInfo {
            original_duration_s: d,
            duration_s: d,
            mean_dbfs: -20.0,
            sample_rate: rate,
        })
    }

    async fn probe(&self, media: &Path) -> Result<MediaInfo, FerimentyError> {
        if !media.exists() {
            return Err(FerimentyError::NotFound(media.display().to_string()));
        }
        match media.extension().and_then(|e| e.to_str()) {
            Some("wav") => {
                let (d, _) = wav_info(media)?;
                Ok(MediaInfo {
                    duration_s: d,
                    has_audio: true,
                    has_video: false,
                    width: None,
                    height: None,
                    video: None,
                })
            }
            _ => {
                if let Some(info) = self.video.lock().unwrap().clone() {
                    return Ok(info);
                }
                let d = self
                    .durations
                    .lock()
                    .unwrap()
                    .get(media)
                    .copied()
                    .unwrap_or(1.0);
                Ok(MediaInfo {
                    duration_s: d,
                    has_audio: true,
                    has_video: true,
                    width: Some(64),
                    height: Some(64),
                    video: None,
                })
            }
        }
    }
}
