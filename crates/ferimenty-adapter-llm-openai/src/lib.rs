//! `ferimenty-adapter-llm-openai`: `LlmBackend` contra cualquier servidor con la API de
//! `/v1/chat/completions` (LM Studio, llama.cpp, Jan, vLLM, LocalAI, KoboldCpp, Ollama en `/v1`, o una
//! API externa con clave). También lista modelos (`/v1/models`) y sondea los puertos habituales.
//!
//! - Salida estructurada: `response_format: json_schema`. Si el servidor la rechaza (HTTP 400/422), se
//!   repite UNA vez sin ella y con el esquema escrito en el mensaje de sistema; se recuerda para el resto.
//! - Cancelable: se sondea el `CancelToken` cada 50 ms y se suelta la conexión.
//! - La clave solo viaja por HTTPS o hacia la propia máquina; nunca se escribe en errores.

mod discover;

pub use discover::{Found, KNOWN_SERVERS, candidates, list_models, probe};

use async_trait::async_trait;
use ferimenty_domain::{BackendInfo, CancelToken, FerimentyError};
use ferimenty_ports::{ChatRequest, ChatResponse, LlmBackend, LlmDiagnostics, LlmModelStatus};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct OpenAiConfig {
    /// Sin `/v1` final: `http://127.0.0.1:1234`. Se tolera si lo traen.
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    /// Silencio máximo de una llamada.
    pub timeout: Duration,
}

impl OpenAiConfig {
    pub fn local(base_url: &str, model: &str) -> Self {
        Self {
            base_url: base_url.into(),
            model: model.into(),
            api_key: None,
            timeout: Duration::from_secs(600),
        }
    }
}

pub struct OpenAiBackend {
    cfg: OpenAiConfig,
    http: reqwest::Client,
    /// Cae a `false` cuando el servidor rechaza `json_schema`.
    schema_ok: AtomicBool,
}

pub(crate) fn external(message: String, retryable: bool) -> FerimentyError {
    FerimentyError::External {
        service: "llm-openai".into(),
        message,
        retryable,
    }
}

/// `http://host:puerto` sin barra ni `/v1` finales.
pub(crate) fn root(base: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    base.strip_suffix("/v1").unwrap_or(base).to_owned()
}

fn is_loopback(base: &str) -> bool {
    let host = base
        .split_once("://")
        .map_or(base, |(_, rest)| rest)
        .split(['/', ':'])
        .next()
        .unwrap_or("");
    matches!(host, "localhost" | "127.0.0.1" | "[::1]" | "::1")
}

pub(crate) fn client() -> Result<reqwest::Client, FerimentyError> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| FerimentyError::Internal(format!("cliente HTTP: {e}")))
}

impl OpenAiBackend {
    pub fn new(mut cfg: OpenAiConfig) -> Result<Self, FerimentyError> {
        cfg.base_url = root(&cfg.base_url);
        if !(cfg.base_url.starts_with("http://") || cfg.base_url.starts_with("https://")) {
            return Err(FerimentyError::invalid(
                "llm_url_invalid",
                "/conexion/url",
                "La dirección debe empezar por http:// o https://.",
                "Ejemplo: http://127.0.0.1:1234",
            ));
        }
        if cfg.api_key.is_some()
            && cfg.base_url.starts_with("http://")
            && !is_loopback(&cfg.base_url)
        {
            return Err(FerimentyError::invalid(
                "llm_key_insecure",
                "/conexion/url",
                "No se envía una clave por HTTP a otra máquina.",
                "Usa https:// o quita la clave.",
            ));
        }
        Ok(Self {
            cfg,
            http: client()?,
            schema_ok: AtomicBool::new(true),
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.cfg.base_url)
    }

    fn body(&self, req: &ChatRequest, with_schema: bool) -> Value {
        let mut system = req.system.clone();
        let mut body = json!({
            "model": self.cfg.model,
            "temperature": req.temperature,
            "max_tokens": req.max_tokens,
            "stream": false,
        });
        if let Some(schema) = &req.json_schema {
            if with_schema {
                body["response_format"] = json!({
                    "type": "json_schema",
                    "json_schema": {"name": "respuesta", "strict": true, "schema": schema},
                });
            } else {
                system.push_str(&format!(
                    "\n\nResponde SOLO con un objeto JSON que cumpla este esquema, sin texto extra:\n{schema}"
                ));
            }
        }
        body["messages"] = json!([
            {"role": "system", "content": system},
            {"role": "user", "content": req.user},
        ]);
        body
    }

    async fn post(
        &self,
        body: &Value,
        cancel: &CancelToken,
    ) -> Result<(u16, Value), FerimentyError> {
        let mut request = self.http.post(self.url("/v1/chat/completions")).json(body);
        if let Some(key) = &self.cfg.api_key {
            request = request.bearer_auth(key);
        }
        let deadline = Instant::now() + self.cfg.timeout;
        let call = async {
            let response = request.send().await.map_err(|e| {
                if e.is_connect() {
                    external(
                        format!(
                            "no se pudo conectar a {} (¿está abierto el programa?)",
                            self.cfg.base_url
                        ),
                        true,
                    )
                } else {
                    {
                        let timeout = e.is_timeout();
                        external(format!("transporte: {}", e.without_url()), timeout)
                    }
                }
            })?;
            let status = response.status().as_u16();
            let text = response
                .text()
                .await
                .map_err(|e| external(format!("lectura: {}", e.without_url()), true))?;
            Ok::<_, FerimentyError>((
                status,
                serde_json::from_str(&text).unwrap_or(Value::String(text)),
            ))
        };
        tokio::pin!(call);
        loop {
            tokio::select! {
                r = &mut call => return r,
                _ = tokio::time::sleep(Duration::from_millis(50)) => {
                    if cancel.is_cancelled() {
                        return Err(FerimentyError::Cancelled);
                    }
                    if Instant::now() >= deadline {
                        return Err(external("el modelo no responde (tiempo agotado)".into(), true));
                    }
                }
            }
        }
    }
}

fn http_error(status: u16, body: &Value) -> FerimentyError {
    let detail = body["error"]["message"]
        .as_str()
        .or_else(|| body.as_str())
        .unwrap_or("")
        .chars()
        .take(200)
        .collect::<String>();
    let message = match status {
        401 | 403 => "la clave no es válida o no tiene permiso".to_owned(),
        404 => format!("el servidor no conoce el modelo o la ruta: {detail}"),
        _ => format!("HTTP {status}: {detail}"),
    };
    external(message, status == 429 || status >= 500)
}

#[async_trait]
impl LlmBackend for OpenAiBackend {
    async fn chat(
        &self,
        req: ChatRequest,
        cancel: &CancelToken,
    ) -> Result<ChatResponse, FerimentyError> {
        let wants_schema = req.json_schema.is_some();
        let first_with_schema = self.schema_ok.load(Ordering::Relaxed);
        let (mut status, mut body) = self
            .post(&self.body(&req, first_with_schema), cancel)
            .await?;
        if wants_schema && first_with_schema && matches!(status, 400 | 422) {
            self.schema_ok.store(false, Ordering::Relaxed);
            (status, body) = self.post(&self.body(&req, false), cancel).await?;
        }
        if !(200..300).contains(&status) {
            return Err(http_error(status, &body));
        }
        let choice = &body["choices"][0];
        let content = choice["message"]["content"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        if content.is_empty() {
            return Err(external(
                "el modelo devolvió una respuesta vacía".into(),
                true,
            ));
        }
        let count = |key: &str| {
            body["usage"][key]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(0)
        };
        let tokens_out = count("completion_tokens");
        if let Some(sink) = &req.stream_to {
            sink.on_tokens(&content, tokens_out);
        }
        Ok(ChatResponse {
            content,
            thinking: None,
            tokens_in: count("prompt_tokens"),
            tokens_out,
            truncated: choice["finish_reason"].as_str() == Some("length"),
            thinking_truncated: false,
            thinking_tokens: None,
        })
    }

    async fn unload(&self) -> Result<(), FerimentyError> {
        Ok(())
    }

    async fn diagnostics(&self) -> Option<LlmDiagnostics> {
        let listed = list_models(&self.cfg.base_url, self.cfg.api_key.as_deref()).await;
        Some(match listed {
            Ok(names) => LlmDiagnostics {
                endpoint: self.cfg.base_url.clone(),
                connected: true,
                models: vec![LlmModelStatus {
                    role: "modelo".into(),
                    name: self.cfg.model.clone(),
                    installed: names.contains(&self.cfg.model),
                    required: true,
                }],
                error: None,
            },
            Err(e) => LlmDiagnostics {
                endpoint: self.cfg.base_url.clone(),
                connected: false,
                models: Vec::new(),
                error: Some(e.to_string()),
            },
        })
    }

    fn describe(&self) -> BackendInfo {
        BackendInfo {
            adapter: "openai-compatible".into(),
            model: self.cfg.model.clone(),
            license: "según el modelo elegido".into(),
        }
    }
}
