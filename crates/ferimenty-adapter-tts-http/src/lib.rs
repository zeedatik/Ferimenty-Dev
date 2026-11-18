//! ferimenty-adapter-tts-http: cliente genérico del puerto `SpeechSynthesizer` hacia un sidecar
//! TTS local (docs/14 §6.4, capa 2). El contrato HTTP está en `tools/tts-sidecar/README.md`:
//!
//! - `POST /synthesize` con JSON `{"text","language","voice":{"kind":"builtin","id"}|{"kind":"sample","path"}}`
//!   -> `200` con un WAV (`audio/wav`).
//! - `GET /voices` -> `{"voices":[{"id","nombre","idioma","tipo"}]}`.
//!
//! La duración se **mide** en el WAV recibido. Texto vacío: silencio de 1.5 s sin llamar al
//! sidecar. Sin `serde*` (tabla 1.1): el JSON de salida se escribe a mano y el de `/voices` se
//! lee con un tokenizador mínimo (si A añade `serde_json` a este adaptador se puede simplificar).

use async_trait::async_trait;
use ferimenty_domain::{CancelToken, FerimentyError, VoiceInfo, VoiceRef};
use ferimenty_ports::{SpeechRequest, SpeechResult, SpeechSynthesizer};
use std::collections::HashMap;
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

/// Escapa una cadena como literal JSON.
pub fn json_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub fn request_body(req: &SpeechRequest) -> String {
    let voice = match &req.voice {
        VoiceRef::Builtin(id) => format!("{{\"kind\":\"builtin\",\"id\":{}}}", json_str(id)),
        VoiceRef::Sample(p) => format!("{{\"kind\":\"sample\",\"path\":{}}}", json_str(p)),
    };
    format!(
        "{{\"text\":{},\"language\":{},\"voice\":{voice}}}",
        json_str(&req.text),
        json_str(&req.language)
    )
}

enum Tok {
    Str(String),
    P(char),
}

fn tokenize(s: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' => {
                let mut v = String::new();
                while let Some(c) = it.next() {
                    match c {
                        '"' => break,
                        '\\' => match it.next() {
                            Some('n') => v.push('\n'),
                            Some('t') => v.push('\t'),
                            Some('r') => v.push('\r'),
                            Some('u') => {
                                let h: String = (0..4).filter_map(|_| it.next()).collect();
                                if let Some(ch) =
                                    u32::from_str_radix(&h, 16).ok().and_then(char::from_u32)
                                {
                                    v.push(ch);
                                }
                            }
                            Some(o) => v.push(o),
                            None => break,
                        },
                        c => v.push(c),
                    }
                }
                out.push(Tok::Str(v));
            }
            '{' | '}' | '[' | ']' | ':' | ',' => out.push(Tok::P(c)),
            _ => {}
        }
    }
    out
}

/// Pares `clave: "valor"` de cada objeto de nivel más interno (`{"voices":[{...}]}` o `[{...}]`).
pub fn parse_voices(json: &str) -> Vec<VoiceInfo> {
    let toks = tokenize(json);
    let mut objs: Vec<HashMap<String, String>> = Vec::new();
    let mut stack: Vec<HashMap<String, String>> = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        match &toks[i] {
            Tok::P('{') => stack.push(HashMap::new()),
            Tok::P('}') => {
                if let Some(o) = stack.pop() {
                    // solo objetos "hoja" (con `id`); el contenedor raíz no tiene `id`
                    if o.contains_key("id") {
                        objs.push(o);
                    }
                }
            }
            Tok::Str(k) => {
                if let (Some(Tok::P(':')), Some(Tok::Str(v))) = (toks.get(i + 1), toks.get(i + 2))
                    && let Some(top) = stack.last_mut()
                {
                    top.insert(k.clone(), v.clone());
                    i += 2;
                }
            }
            _ => {}
        }
        i += 1;
    }
    objs.into_iter()
        .map(|o| {
            let id = o["id"].clone();
            VoiceInfo {
                nombre: o.get("nombre").cloned().unwrap_or_else(|| id.clone()),
                idioma: o.get("idioma").cloned().unwrap_or_default(),
                tipo: o.get("tipo").cloned().unwrap_or_else(|| "builtin".into()),
                id,
            }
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
    fn escapes_json() {
        assert_eq!(json_str("a\"b\\c\n\u{1}é"), "\"a\\\"b\\\\c\\n\\u0001é\"");
    }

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
        assert_eq!(
            request_body(&r),
            r#"{"text":"hola","language":"es","voice":{"kind":"sample","path":"voces/a.wav"}}"#
        );
    }
}
