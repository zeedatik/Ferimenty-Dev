//! `FakeTts` (tonos), `FakeAligner` y utilidades WAV.

use async_trait::async_trait;
use ferimenty_domain::{AlignedWord, CancelToken, FerimentyError, VoiceEngineStatus, VoiceInfo};
use ferimenty_ports::{
    CloneVoiceRequest, SpeechRequest, SpeechResult, SpeechSynthesizer, SubtitleAligner,
};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const FAKE_SAMPLE_RATE: u32 = 16_000;

fn io_err(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(e.to_string())
}

/// Escribe un WAV PCM 16 bit mono; crea las carpetas.
pub fn write_wav(path: &Path, samples: &[i16], sample_rate: u32) -> Result<(), FerimentyError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io_err)?;
    }
    let data_len = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + samples.len() * 2);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&sample_rate.to_le_bytes());
    b.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, b).map_err(io_err)
}

pub fn write_silence_wav(path: &Path, seconds: f32) -> Result<(), FerimentyError> {
    let n = (seconds.max(0.0) * FAKE_SAMPLE_RATE as f32).round() as usize;
    write_wav(path, &vec![0i16; n], FAKE_SAMPLE_RATE)
}

/// Duración (s) de un WAV PCM leyendo sus chunks. `(duración, sample_rate)`.
pub fn wav_info(path: &Path) -> Result<(f32, u32), FerimentyError> {
    let b = std::fs::read(path).map_err(io_err)?;
    let bad = || FerimentyError::Internal(format!("WAV inválido: {}", path.display()));
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err(bad());
    }
    let (mut pos, mut byte_rate, mut rate) = (12usize, 0u32, 0u32);
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let len = u32::from_le_bytes(b[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = pos + 8;
        if id == b"fmt " && body + 12 <= b.len() {
            rate = u32::from_le_bytes(b[body + 4..body + 8].try_into().unwrap());
            byte_rate = u32::from_le_bytes(b[body + 8..body + 12].try_into().unwrap());
        } else if id == b"data" {
            if byte_rate == 0 {
                return Err(bad());
            }
            // Algunos escritores en streaming dejan 0xFFFFFFFF/0: se usa lo que queda.
            let avail = b.len() - body;
            let len = if len == 0 || len > avail { avail } else { len };
            return Ok((len as f32 / byte_rate as f32, rate));
        }
        pos = body + len + (len & 1);
    }
    Err(bad())
}

pub fn wav_duration(path: &Path) -> Result<f32, FerimentyError> {
    wav_info(path).map(|(d, _)| d)
}

fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Voz de tonos: onda sinusoidal de `palabras / 2.7` s (texto vacío -> silencio de 1.5 s).
#[derive(Default)]
pub struct FakeTts {
    calls: AtomicUsize,
    unloads: AtomicUsize,
    cloning: bool,
    cloned: Mutex<Vec<(VoiceInfo, ferimenty_domain::ConsentRecord)>>,
}

impl FakeTts {
    pub fn new() -> Self {
        Self::default()
    }
    /// Voz de tonos que además «replica» voces (para probar el flujo con consentimiento).
    pub fn with_cloning() -> Self {
        Self {
            cloning: true,
            ..Self::default()
        }
    }
    /// Veces que se pidió descargar el modelo de la memoria.
    pub fn unloads(&self) -> usize {
        self.unloads.load(Ordering::SeqCst)
    }
    /// Registros de consentimiento guardados (para comprobar qué se registra).
    pub fn consents(&self) -> Vec<ferimenty_domain::ConsentRecord> {
        self.cloned
            .lock()
            .unwrap()
            .iter()
            .map(|(_, c)| c.clone())
            .collect()
    }
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
    /// Duración que el fake asigna a un texto.
    pub fn duration_for(text: &str) -> f32 {
        let w = word_count(text);
        if w == 0 { 1.5 } else { w as f32 / 2.7 }
    }
}

#[async_trait]
impl SpeechSynthesizer for FakeTts {
    async fn synthesize(
        &self,
        req: SpeechRequest,
        cancel: &CancelToken,
    ) -> Result<SpeechResult, FerimentyError> {
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        self.calls.fetch_add(1, Ordering::SeqCst);
        let n = (Self::duration_for(&req.text) * FAKE_SAMPLE_RATE as f32).round() as usize;
        let silent = word_count(&req.text) == 0;
        // La voz alterna suena más aguda: así un cambio de voz cambia el WAV.
        let hz = if req.voice == ferimenty_domain::VoiceRef::Builtin("alterna".into()) {
            330.0
        } else {
            220.0
        };
        let samples: Vec<i16> = (0..n)
            .map(|i| {
                if silent {
                    0
                } else {
                    let t = i as f32 / FAKE_SAMPLE_RATE as f32;
                    ((t * hz * std::f32::consts::TAU).sin() * 0.2 * i16::MAX as f32) as i16
                }
            })
            .collect();
        write_wav(&req.out_wav, &samples, FAKE_SAMPLE_RATE)?;
        Ok(SpeechResult {
            duration_s: n as f32 / FAKE_SAMPLE_RATE as f32,
            sample_rate: FAKE_SAMPLE_RATE,
        })
    }

    async fn list_voices(&self) -> Result<Vec<VoiceInfo>, FerimentyError> {
        let mut v: Vec<VoiceInfo> = ["default", "alterna"]
            .into_iter()
            .map(|id| {
                let (name, gender) = if id == "default" {
                    ("Tono", "m")
                } else {
                    ("Tono agudo", "f")
                };
                let mut voice = VoiceInfo::new(id, name, "es", "builtin");
                voice.genero = Some(gender.into());
                voice
            })
            .collect();
        v.extend(self.cloned.lock().unwrap().iter().map(|(i, _)| i.clone()));
        Ok(v)
    }

    fn version(&self) -> String {
        "fake-tts-1".into()
    }

    fn supports_cloning(&self) -> bool {
        self.cloning
    }

    async fn clone_voice(&self, req: CloneVoiceRequest) -> Result<VoiceInfo, FerimentyError> {
        if !self.cloning {
            return Err(FerimentyError::NotFound("réplica de voz".into()));
        }
        let info = VoiceInfo::new(req.id, req.name, req.language, "sample");
        self.cloned
            .lock()
            .unwrap()
            .push((info.clone(), req.consent));
        Ok(info)
    }

    async fn delete_voice(&self, id: &str) -> Result<(), FerimentyError> {
        let mut c = self.cloned.lock().unwrap();
        let before = c.len();
        c.retain(|(i, _)| i.id != id);
        if c.len() == before {
            return Err(FerimentyError::NotFound(format!("voz {id}")));
        }
        Ok(())
    }

    async fn unload(&self) -> Result<(), FerimentyError> {
        self.unloads.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    async fn engine_status(&self) -> VoiceEngineStatus {
        let mut s = VoiceEngineStatus::not_applicable("fake");
        if self.cloning {
            s.estado = "listo".into();
            s.clonacion = true;
        }
        s
    }
}

/// Reparte las palabras en proporción a su longitud sobre la duración total.
#[derive(Default)]
pub struct FakeAligner;

#[async_trait]
impl SubtitleAligner for FakeAligner {
    async fn align(
        &self,
        _wav: &Path,
        text: &str,
        _language: &str,
        duration_s: f32,
    ) -> Result<Vec<AlignedWord>, FerimentyError> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let total: usize = words.iter().map(|w| w.chars().count().max(1)).sum();
        let mut t = 0.0f32;
        let mut out = Vec::with_capacity(words.len());
        let mut acc = 0usize;
        for w in &words {
            acc += w.chars().count().max(1);
            let end = duration_s * acc as f32 / total as f32;
            out.push(AlignedWord {
                texto: (*w).to_string(),
                inicio_seg: t,
                fin_seg: end,
            });
            t = end;
        }
        Ok(out)
    }
}
