//! ferimenty-adapter-tts-http: cliente genérico del puerto `SpeechSynthesizer` hacia un sidecar
//! TTS local (docs/14 §6.4, capa 2). El contrato HTTP está en `tools/tts-sidecar/README.md`:
//!
//! - `POST /synthesize` con JSON `{"text","language","voice":{"kind":"builtin","id"}|{"kind":"sample","path"}}`
//!   -> `200` con un WAV (`audio/wav`).
//! - `GET /voices` -> `{"voices":[{"id","nombre","idioma","tipo"}]}`.
//!
//! La duración se **mide** en el WAV recibido. Texto vacío: silencio de 1.5 s sin llamar al
//! sidecar. El JSON se construye y lee con `serde_json`.

pub mod diffusion;
pub mod installer;
pub mod manifest;
pub mod qwen;
pub mod silence;

pub use qwen::{LaunchOverride, QwenConfig, QwenTts};

use async_trait::async_trait;
use ferimenty_domain::{CancelToken, FerimentyError, VoiceInfo, VoiceRef};
use ferimenty_ports::{SpeechRequest, SpeechResult, SpeechSynthesizer};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

pub const ADAPTER_VERSION: &str = "tts-http/1";
pub const SILENCE_S: f32 = 1.5;
const SILENCE_RATE: u32 = 24_000;

#[derive(Clone, Debug)]
pub struct HttpTtsConfig {
    /// Ej. `http://127.0.0.1:8765` (sin barra final).
    pub base_url: String,
    /// Etiqueta del modelo del sidecar; entra en `version()` (y por tanto en `audio_input_hash`).
    pub model_label: String,
    pub timeout: Duration,
}

impl HttpTtsConfig {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            model_label: "sidecar".into(),
            timeout: Duration::from_secs(120),
        }
    }
}

pub struct HttpTts {
    cfg: HttpTtsConfig,
    client: reqwest::Client,
}

fn io(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(e.to_string())
}

fn external(message: impl Into<String>, retryable: bool) -> FerimentyError {
    FerimentyError::External {
        service: "tts-http".into(),
        message: message.into(),
        retryable,
    }
}

fn net(e: reqwest::Error) -> FerimentyError {
    external(e.to_string(), e.is_connect() || e.is_timeout())
}

/// Cuerpo JSON de `POST /synthesize`.
pub fn request_body(req: &SpeechRequest) -> String {
    let voice = match &req.voice {
        VoiceRef::Builtin(id) => json!({"kind": "builtin", "id": id}),
        VoiceRef::Sample(p) => json!({"kind": "sample", "path": p}),
    };
    json!({"text": req.text, "language": req.language, "voice": voice}).to_string()
}

/// Voces de `{"voices":[{...}]}` o `[{...}]`; ignora entradas sin `id` y JSON inválido.
pub fn parse_voices(json: &str) -> Vec<VoiceInfo> {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let list = match &v {
        Value::Array(a) => a.as_slice(),
        Value::Object(o) => o
            .get("voices")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice),
        _ => &[],
    };
    let field = |o: &Value, k: &str| o.get(k).and_then(Value::as_str).map(str::to_owned);
    list.iter()
        .filter_map(|o| {
            let id = field(o, "id")?;
            let mut v = VoiceInfo::new(
                id.clone(),
                field(o, "nombre").unwrap_or_else(|| id.clone()),
                field(o, "idioma").unwrap_or_default(),
                field(o, "tipo").unwrap_or_else(|| "builtin".into()),
            );
            v.calidad = field(o, "calidad");
            v.genero = field(o, "genero");
            Some(v)
        })
        .collect()
}

/// `(duración s, sample rate)` de un WAV PCM en memoria.
pub fn wav_info(b: &[u8]) -> Result<(f32, u32), FerimentyError> {
    let bad = || external("el sidecar no devolvió un WAV válido", false);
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
            let avail = b.len() - body;
            let len = if len == 0 || len > avail { avail } else { len };
            return Ok((len as f32 / byte_rate as f32, rate));
        }
        pos = body + len + (len & 1);
    }
    Err(bad())
}

fn silence_wav(seconds: f32) -> Vec<u8> {
    let n = (seconds * SILENCE_RATE as f32).round() as usize;
    let data_len = (n * 2) as u32;
    let mut b = Vec::with_capacity(44 + n * 2);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&SILENCE_RATE.to_le_bytes());
    b.extend_from_slice(&(SILENCE_RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    b.resize(44 + n * 2, 0);
    b
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), FerimentyError> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(io)?;
    }
    let part = path.with_extension("wav.part");
    std::fs::write(&part, bytes).map_err(io)?;
    std::fs::rename(&part, path).map_err(io)
}

impl HttpTts {
    pub fn new(cfg: HttpTtsConfig) -> Result<Self, FerimentyError> {
        let client = reqwest::Client::builder()
            .timeout(cfg.timeout)
            .no_proxy()
            .build()
            .map_err(net)?;
        Ok(Self { cfg, client })
    }

    /// Ejecuta `fut` hasta que termine o se cancele.
    async fn cancellable<T>(
        cancel: &CancelToken,
        fut: impl std::future::Future<Output = Result<T, FerimentyError>>,
    ) -> Result<T, FerimentyError> {
        tokio::pin!(fut);
        loop {
            tokio::select! {
                r = &mut fut => return r,
                _ = tokio::time::sleep(Duration::from_millis(30)) => {
                    if cancel.is_cancelled() {
                        return Err(FerimentyError::Cancelled);
                    }
                }
            }
        }
    }
}

fn status_err(status: reqwest::StatusCode, body: &str) -> FerimentyError {
    let snippet: String = body.chars().take(200).collect();
    external(
        format!("sidecar respondió {status}: {snippet}"),
        status.is_server_error() || status.as_u16() == 429,
    )
}

#[async_trait]
impl SpeechSynthesizer for HttpTts {
    async fn synthesize(
        &self,
        req: SpeechRequest,
        cancel: &CancelToken,
    ) -> Result<SpeechResult, FerimentyError> {
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        if req.text.trim().is_empty() {
            write_atomic(&req.out_wav, &silence_wav(SILENCE_S))?;
            return Ok(SpeechResult {
                duration_s: SILENCE_S,
                sample_rate: SILENCE_RATE,
            });
        }
        let url = format!("{}/synthesize", self.cfg.base_url);
        let body = request_body(&req);
        let bytes = Self::cancellable(cancel, async {
            let resp = self
                .client
                .post(&url)
                .header("content-type", "application/json")
                .body(body)
                .send()
                .await
                .map_err(net)?;
            let status = resp.status();
            if !status.is_success() {
                let t = resp.text().await.unwrap_or_default();
                return Err(status_err(status, &t));
            }
            resp.bytes().await.map(|b| b.to_vec()).map_err(net)
        })
        .await?;
        let (duration_s, sample_rate) = wav_info(&bytes)?;
        if duration_s <= 0.0 {
            return Err(external("el sidecar devolvió audio vacío", false));
        }
        write_atomic(&req.out_wav, &bytes)?;
        Ok(SpeechResult {
            duration_s,
            sample_rate,
        })
    }

    async fn list_voices(&self) -> Result<Vec<VoiceInfo>, FerimentyError> {
        let url = format!("{}/voices", self.cfg.base_url);
        let text = async {
            let resp = self.client.get(&url).send().await.map_err(net)?;
            let status = resp.status();
            let t = resp.text().await.map_err(net)?;
            if status.is_success() {
                Ok(t)
            } else {
                Err(status_err(status, &t))
            }
        }
        .await?;
        let v = parse_voices(&text);
        if v.is_empty() {
            return Err(external("el sidecar no listó voces", false));
        }
        Ok(v)
    }

    fn version(&self) -> String {
        format!("{ADAPTER_VERSION} ({})", self.cfg.model_label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_voices_in_both_shapes() {
        let a = r#"{"voices":[{"id":"v1","nombre":"Uno \"x\"","idioma":"es-MX","tipo":"builtin"},{"id":"v2"}]}"#;
        let v = parse_voices(a);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].nombre, "Uno \"x\"");
        assert_eq!(v[1].tipo, "builtin");
        assert_eq!(parse_voices(r#"[{"id":"z","idioma":"es"}]"#).len(), 1);
        assert!(parse_voices("{}").is_empty());
    }

    #[test]
    fn body_has_voice_kind() {
        let r = SpeechRequest {
            text: "hola".into(),
            voice: VoiceRef::Sample("voces/a.wav".into()),
            language: "es".into(),
            out_wav: "x.wav".into(),
        };
        let got: Value = serde_json::from_str(&request_body(&r)).unwrap();
        assert_eq!(
            got,
            json!({"text":"hola","language":"es","voice":{"kind":"sample","path":"voces/a.wav"}})
        );
    }
}
