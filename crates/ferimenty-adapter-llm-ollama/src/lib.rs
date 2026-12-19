//! `ferimenty-adapter-llm-ollama`: `LlmBackend` real contra la API HTTP de Ollama (docs/14 §6.1).
//!
//! - `POST /api/chat` con `stream:true` (NDJSON), cancelable: al cancelar se suelta la conexión y
//!   se devuelve `Cancelled` en menos de ~100 ms aunque el servidor esté en silencio.
//! - `format` = JSON Schema (salida estructurada) cuando `ChatRequest::json_schema` es `Some`.
//! - `Thinking::Budget` usa SIEMPRE el modelo de razonamiento (budget forcing, sin instruct de
//!   respaldo): razona con `think:true` hasta el tope de tokens de razonamiento. Si el modelo termina
//!   antes, flujo normal. Si llega al tope, se corta el stream, se conserva lo razonado (recortado a
//!   la última oración/línea completa) y se hace una segunda llamada AL MISMO modelo por
//!   `/api/generate` con `raw:true` y el prompt ChatML a mano, con el razonamiento parcial ya
//!   inyectado como bloque `<think>...</think>` cerrado; esa llamada usa `format` si hay schema.
//!   (El primer paso no lleva `format`: combinarlo con thinking es inestable.)
//! - Tope de tokens (`num_predict`) agotado -> `truncated: true`.
//! - `unload()` confirma por `/api/ps` la descarga de los modelos administrados.

mod config;
mod vision;
pub use vision::LocalVision;
mod pull;
mod stream;

pub use config::{ModelProfile, OllamaConfig, RequestLimits};
pub use pull::{PullLine, PullUpdate, is_running, parse_pull_line, pull_model};

use async_trait::async_trait;
use ferimenty_domain::{BackendInfo, CancelToken, FerimentyError};
use ferimenty_ports::{
    ChatRequest, ChatResponse, LlmBackend, LlmDiagnostics, LlmModelStatus, LlmRole, Thinking,
    TokenSink,
};
use serde_json::{Value, json};
use std::borrow::Cow;
use std::sync::Arc;
use std::time::Duration;
use stream::{Streamed, external, or_cancel, trim_reasoning};
use tokio::sync::Mutex;

/// Modelo de embeddings de la biblioteca de símbolos (el mismo con el que se calcularon los vectores
/// guardados). `FERIMENTY_EMBED_MODEL` lo cambia; si no está instalado, `embed` devuelve vacío.
const EMBED_MODEL: &str = "nomic-embed-text";
/// Una consulta de símbolos no debe retrasar la escena: pasado este tiempo se usa el respaldo léxico.
const EMBED_TIMEOUT: Duration = Duration::from_secs(15);

/// Techo duro del razonamiento de una llamada (modo alto: 4096).
const MAX_THINKING_TOKENS: u32 = 4096;

pub struct OllamaBackend {
    cfg: OllamaConfig,
    http: reqwest::Client,
    active_model: Mutex<Option<(String, u32)>>,
}

fn model_tag(name: &str) -> Cow<'_, str> {
    let name = name
        .strip_prefix("registry.ollama.ai/library/")
        .unwrap_or(name);
    if name
        .rsplit('/')
        .next()
        .is_some_and(|last| last.contains(':'))
    {
        Cow::Borrowed(name)
    } else {
        Cow::Owned(format!("{name}:latest"))
    }
}

struct Call<'a> {
    model: &'a str,
    system: &'a str,
    user: &'a str,
    schema: Option<&'a Value>,
    temperature: f32,
    num_ctx: u32,
    num_predict: u32,
    think: bool,
    /// Tope de tokens de razonamiento (solo con `think`).
    think_budget: Option<u32>,
    /// `Some` = `/api/generate` con `raw:true` y este prompt ya construido.
    raw_prompt: Option<&'a str>,
}

/// Resultado de `chat_detailed`: la respuesta del contrato más el detalle del razonamiento (el
/// contrato `ChatResponse` no tiene campos para esto; ver NOTAS.md).
#[derive(Debug, Clone)]
pub struct ChatDetail {
    pub response: ChatResponse,
    /// Se alcanzó el tope de razonamiento y se forzó la respuesta con el razonamiento parcial.
    pub thinking_truncated: bool,
    /// Tokens de razonamiento consumidos (aprox.: un fragmento NDJSON = un token).
    pub thinking_tokens: u32,
}

impl OllamaBackend {
    pub fn new(mut cfg: OllamaConfig) -> Result<Self, FerimentyError> {
        cfg.base_url =
            config::resolve_base_url(&cfg.base_url, || std::env::var("OLLAMA_HOST").ok())?;
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| FerimentyError::Internal(format!("cliente HTTP: {e}")))?;
        Ok(Self {
            cfg,
            http,
            active_model: Mutex::new(None),
        })
    }

    pub fn config(&self) -> &OllamaConfig {
        &self.cfg
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.cfg.base_url.trim_end_matches('/'))
    }

    fn model_for(&self, role: LlmRole) -> &str {
        match role {
            LlmRole::ScriptWriter => &self.cfg.writer_model,
            LlmRole::Critic | LlmRole::Segmenter | LlmRole::MemoryExtractor => {
                &self.cfg.planner_model
            }
            LlmRole::SceneIllustrator => self
                .cfg
                .illustration_model
                .as_deref()
                .unwrap_or(&self.cfg.scene_model),
            LlmRole::SceneAuthor | LlmRole::SceneFixer | LlmRole::SceneDirector => {
                &self.cfg.scene_model
            }
        }
    }

    fn body(&self, c: &Call<'_>) -> Value {
        let options = json!({
            "num_ctx": c.num_ctx,
            "num_predict": c.num_predict,
            "temperature": c.temperature,
            "top_p": self.cfg.top_p,
        });
        let mut b = if let Some(p) = c.raw_prompt {
            json!({
                "model": c.model, "prompt": p, "raw": true, "stream": true,
                "keep_alive": self.cfg.keep_alive, "options": options,
            })
        } else {
            json!({
                "model": c.model,
                "messages": [
                    {"role": "system", "content": c.system},
                    {"role": "user", "content": c.user},
                ],
                "stream": true,
                "keep_alive": self.cfg.keep_alive,
                "options": options,
            })
        };
        if c.think {
            b["think"] = json!(true);
        }
        if let Some(s) = c.schema {
            b["format"] = s.clone();
        }
        b
    }

    async fn run(
        &self,
        c: &Call<'_>,
        sink: Option<&Arc<dyn TokenSink>>,
        cancel: &CancelToken,
    ) -> Result<Streamed, FerimentyError> {
        let send = self
            .http
            .post(self.url(if c.raw_prompt.is_some() {
                "/api/generate"
            } else {
                "/api/chat"
            }))
            .json(&self.body(c))
            .send();
        let resp = or_cancel(send, cancel, self.cfg.idle_timeout)
            .await?
            .map_err(stream::map_transport(&self.cfg.base_url))?;
        stream::read_stream(
            resp,
            c.model,
            c.think_budget,
            sink,
            cancel,
            self.cfg.idle_timeout,
        )
        .await
    }

    /// Lista los modelos instalados (`GET /api/tags`); sirve a `doctor` y a la salud.
    pub async fn list_models(&self) -> Result<Vec<String>, FerimentyError> {
        let resp = self
            .http
            .get(self.url("/api/tags"))
            .timeout(Duration::from_secs(3))
            .send()
            .await
            .map_err(stream::map_transport(&self.cfg.base_url))?;
        if !resp.status().is_success() {
            return Err(external(
                format!("/api/tags respondió {}", resp.status()),
                true,
            ));
        }
        let v: Value = resp
            .json()
            .await
            .map_err(|e| external(format!("/api/tags no es JSON: {e}"), false))?;
        v["models"]
            .as_array()
            .ok_or_else(|| external("/api/tags no devolvió una lista de modelos".into(), false))?
            .iter()
            .map(|entry| {
                entry["name"]
                    .as_str()
                    .filter(|name| !name.is_empty())
                    .map(String::from)
                    .ok_or_else(|| {
                        external("/api/tags devolvió un modelo sin nombre".into(), false)
                    })
            })
            .collect()
    }

    async fn chat_thinking(
        &self,
        req: &ChatRequest,
        num_ctx: u32,
        budget: u32,
        thinking_model: &str,
        cancel: &CancelToken,
    ) -> Result<ChatDetail, FerimentyError> {
        // La política de esfuerzo de la app decide el tope (medio: el del perfil; alto: 4096); aquí solo
        // queda el techo duro que cabe en el contexto de 8192.
        let budget = budget.min(MAX_THINKING_TOKENS.max(self.cfg.thinking_budget_tokens));
        let first = self
            .run(
                &Call {
                    model: thinking_model,
                    system: &req.system,
                    user: &req.user,
                    schema: None,
                    temperature: req.temperature,
                    num_ctx,
                    num_predict: budget.saturating_add(req.max_tokens),
                    think: true,
                    think_budget: Some(budget),
                    raw_prompt: None,
                },
                req.stream_to.as_ref(),
                cancel,
            )
            .await?;
        let thinking = Some(first.thinking.clone()).filter(|t| !t.is_empty());
        if !first.thinking_cut {
            // El modelo terminó de razonar antes del tope: flujo normal.
            return Ok(ChatDetail {
                thinking_tokens: first.thinking_chunks,
                thinking_truncated: false,
                response: ChatResponse {
                    truncated: first.truncated(req.max_tokens.saturating_add(budget)),
                    content: first.content,
                    thinking,
                    tokens_in: first.tokens_in,
                    tokens_out: first.tokens_out,
                    thinking_truncated: false,
                    thinking_tokens: Some(first.thinking_chunks).filter(|&n| n > 0),
                },
            });
        }
        // Budget forcing: mismo modelo, razonamiento parcial inyectado como bloque cerrado.
        let partial = trim_reasoning(&first.thinking);
        let prompt = format!(
            "<|im_start|>system\n{}<|im_end|>\n<|im_start|>user\n{}<|im_end|>\n<|im_start|>assistant\n<think>\n{}\n\nTengo el tiempo de razonamiento agotado: debo dar ya la respuesta final con lo razonado.\n</think>\n\n",
            req.system, req.user, partial
        );
        let second = self
            .run(
                &Call {
                    model: thinking_model,
                    system: &req.system,
                    user: &req.user,
                    schema: req.json_schema.as_ref(),
                    temperature: req.temperature,
                    num_ctx,
                    num_predict: req.max_tokens,
                    think: false,
                    think_budget: None,
                    raw_prompt: Some(&prompt),
                },
                req.stream_to.as_ref(),
                cancel,
            )
            .await?;
        Ok(ChatDetail {
            thinking_tokens: first.thinking_chunks,
            thinking_truncated: true,
            response: ChatResponse {
                truncated: second.truncated(req.max_tokens),
                content: second.content,
                thinking: Some(partial).filter(|t| !t.is_empty()),
                tokens_in: first.tokens_in.saturating_add(second.tokens_in),
                tokens_out: first.tokens_out.saturating_add(second.tokens_out),
                thinking_truncated: true,
                thinking_tokens: Some(first.thinking_chunks).filter(|&n| n > 0),
            },
        })
    }

    /// Como `chat`, más el detalle del razonamiento (`thinking_truncated`, `thinking_tokens`).
    pub async fn chat_detailed(
        &self,
        mut req: ChatRequest,
        cancel: &CancelToken,
    ) -> Result<ChatDetail, FerimentyError> {
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        let (num_ctx, max_tokens) = self.cfg.request_limits(req.role, req.max_tokens);
        req.max_tokens = max_tokens;
        let model = match (&req.thinking, &self.cfg.thinking_model) {
            (Thinking::Budget { .. }, Some(model)) => model.as_str(),
            _ => self.model_for(req.role),
        };
        let mut active = or_cancel(self.active_model.lock(), cancel, self.cfg.idle_timeout).await?;
        if let Some((previous, previous_ctx)) = active.as_ref()
            && (model_tag(previous) != model_tag(model) || *previous_ctx != num_ctx)
        {
            or_cancel(
                self.unload_models(&[previous.as_str()]),
                cancel,
                self.cfg.unload_timeout + Duration::from_secs(1),
            )
            .await??;
        }
        *active = Some((model.to_string(), num_ctx));
        match (&req.thinking, &self.cfg.thinking_model) {
            (Thinking::Budget { max_tokens }, Some(tm)) => {
                self.chat_thinking(&req, num_ctx, *max_tokens, tm, cancel)
                    .await
            }
            _ => {
                let response = self.chat_plain(&req, num_ctx, cancel).await?;
                Ok(ChatDetail {
                    response,
                    thinking_truncated: false,
                    thinking_tokens: 0,
                })
            }
        }
    }

    async fn chat_plain(
        &self,
        req: &ChatRequest,
        num_ctx: u32,
        cancel: &CancelToken,
    ) -> Result<ChatResponse, FerimentyError> {
        let s = self
            .run(
                &Call {
                    model: self.model_for(req.role),
                    system: &req.system,
                    user: &req.user,
                    schema: req.json_schema.as_ref(),
                    temperature: req.temperature,
                    num_ctx,
                    num_predict: req.max_tokens,
                    think: false,
                    think_budget: None,
                    raw_prompt: None,
                },
                req.stream_to.as_ref(),
                cancel,
            )
            .await?;
        Ok(ChatResponse {
            truncated: s.truncated(req.max_tokens),
            content: s.content,
            thinking: Some(s.thinking).filter(|t| !t.is_empty()),
            tokens_in: s.tokens_in,
            tokens_out: s.tokens_out,
            thinking_truncated: false,
            thinking_tokens: None,
        })
    }

    async fn resident_models(&self) -> Result<Vec<String>, FerimentyError> {
        let response = self
            .http
            .get(self.url("/api/ps"))
            .send()
            .await
            .map_err(stream::map_transport(&self.cfg.base_url))?;
        if !response.status().is_success() {
            return Err(external(
                format!("/api/ps respondió {}", response.status()),
                true,
            ));
        }
        let report: Value = response
            .json()
            .await
            .map_err(|e| external(format!("/api/ps no es JSON: {e}"), false))?;
        report["models"]
            .as_array()
            .ok_or_else(|| external("/api/ps no informa models".into(), false))?
            .iter()
            .map(|model| {
                model["name"]
                    .as_str()
                    .or_else(|| model["model"].as_str())
                    .filter(|name| !name.is_empty())
                    .map(String::from)
                    .ok_or_else(|| external("/api/ps informa un modelo sin nombre".into(), false))
            })
            .collect()
    }

    async fn unload_models(&self, models: &[&str]) -> Result<(), FerimentyError> {
        let managed: Vec<_> = models.iter().map(|model| model_tag(model)).collect();
        tokio::time::timeout(self.cfg.unload_timeout, async {
            for model in models {
                let response = self
                    .http
                    .post(self.url("/api/generate"))
                    .json(&json!({"model": model, "keep_alive": 0}))
                    .send()
                    .await
                    .map_err(stream::map_transport(&self.cfg.base_url))?;
                let status = response.status();
                if !status.is_success() && status.as_u16() != 404 {
                    return Err(external(
                        format!("unload {model}: HTTP {status}"),
                        status.is_server_error(),
                    ));
                }
            }
            loop {
                let resident = self.resident_models().await?;
                if !resident
                    .iter()
                    .any(|name| managed.contains(&model_tag(name)))
                {
                    return Ok(());
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .map_err(|_| {
            external(
                "Ollama no confirmó la descarga de los modelos a tiempo".into(),
                true,
            )
        })?
    }
}

#[async_trait]
impl LlmBackend for OllamaBackend {
    async fn chat(
        &self,
        req: ChatRequest,
        cancel: &CancelToken,
    ) -> Result<ChatResponse, FerimentyError> {
        Ok(self.chat_detailed(req, cancel).await?.response)
    }

    async fn embed(
        &self,
        texts: &[String],
        cancel: &CancelToken,
    ) -> Result<Vec<Vec<f32>>, FerimentyError> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let model = std::env::var("FERIMENTY_EMBED_MODEL").unwrap_or_else(|_| EMBED_MODEL.into());
        let send = self
            .http
            .post(self.url("/api/embed"))
            .json(&json!({"model": model, "input": texts, "keep_alive": 0}))
            .send();
        let resp = match or_cancel(send, cancel, EMBED_TIMEOUT).await {
            Ok(Ok(r)) if r.status().is_success() => r,
            Err(FerimentyError::Cancelled) => return Err(FerimentyError::Cancelled),
            _ => return Ok(Vec::new()),
        };
        let Ok(body) = resp.json::<Value>().await else {
            return Ok(Vec::new());
        };
        let vectors: Vec<Vec<f32>> = body["embeddings"]
            .as_array()
            .map(|rows| {
                rows.iter()
                    .map(|r| {
                        r.as_array()
                            .map(|v| {
                                v.iter()
                                    .filter_map(|x| x.as_f64().map(|f| f as f32))
                                    .collect()
                            })
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(if vectors.len() == texts.len() {
            vectors
        } else {
            Vec::new()
        })
    }

    async fn ensure_idle(&self) -> Result<(), FerimentyError> {
        let resident = tokio::time::timeout(self.cfg.unload_timeout, self.resident_models())
            .await
            .map_err(|_| external("Ollama no confirmó el turno libre a tiempo".into(), true))??;
        if resident.is_empty() {
            Ok(())
        } else {
            Err(FerimentyError::ResourceBusy(format!(
                "Ollama mantiene modelos residentes: {}",
                resident.join(", ")
            )))
        }
    }

    /// `keep_alive: 0` a cada modelo configurado y verificación de descarga bajo el turno.
    async fn unload(&self) -> Result<(), FerimentyError> {
        tokio::time::timeout(self.cfg.unload_timeout, async {
            let mut active = self.active_model.lock().await;
            let mut models: Vec<&str> = vec![
                &self.cfg.writer_model,
                &self.cfg.planner_model,
                &self.cfg.scene_model,
            ];
            if let Some(model) = &self.cfg.illustration_model {
                models.push(model);
            }
            if let Some(t) = &self.cfg.thinking_model {
                models.push(t);
            }
            models.sort_unstable();
            models.dedup();
            self.unload_models(&models).await?;
            *active = None;
            Ok(())
        })
        .await
        .map_err(|_| {
            external(
                "Ollama no confirmó la descarga de los modelos a tiempo".into(),
                true,
            )
        })?
    }

    async fn diagnostics(&self) -> Option<LlmDiagnostics> {
        let installed = self.list_models().await;
        let c = &self.cfg;
        let model = |role: &str, name: &str, required| LlmModelStatus {
            role: role.into(),
            name: name.into(),
            installed: installed.as_ref().is_ok_and(|names| {
                let expected = model_tag(name);
                names
                    .iter()
                    .any(|candidate| model_tag(candidate) == expected)
            }),
            required,
        };
        let mut models = vec![
            model("Guion", &c.writer_model, true),
            model("Crítica y segmentación", &c.planner_model, true),
            model("Composición de escenas", &c.scene_model, true),
            model(
                "Ilustración",
                c.illustration_model.as_deref().unwrap_or(&c.scene_model),
                true,
            ),
        ];
        if let Some(name) = c
            .thinking_model
            .as_deref()
            .filter(|name| !name.trim().is_empty())
        {
            models.push(model("Razonamiento", name, false));
        }
        Some(LlmDiagnostics {
            endpoint: c.base_url.clone(),
            connected: installed.is_ok(),
            models,
            error: installed.err().map(|error| error.to_string()),
        })
    }

    fn describe(&self) -> BackendInfo {
        BackendInfo {
            adapter: "ollama".into(),
            model: self.cfg.writer_model.clone(),
            license: self.cfg.license.clone(),
        }
    }
}
