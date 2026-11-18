//! `ferimenty-adapter-llm-ollama`: `LlmBackend` real contra la API HTTP de Ollama (docs/14 §6.1).
//!
//! - `POST /api/chat` con `stream:true` (NDJSON), cancelable: al cancelar se suelta la conexión y
//!   se devuelve `Cancelled` en menos de ~100 ms aunque el servidor esté en silencio.
//! - `format` = JSON Schema (salida estructurada) cuando `ChatRequest::json_schema` es `Some`.
//! - `Thinking::Budget` usa el modelo de razonamiento con `think:true` y un tope duro de tokens. No
//!   se combina con `format`: el razonamiento escribe texto libre y, si hay esquema, un segundo paso
//!   con el modelo instruct lo estructura. Si el tope se agota sin respuesta, se reintenta con el
//!   modelo instruct (el razonamiento parcial se devuelve en `ChatResponse::thinking`).
//! - Tope de tokens (`num_predict`) agotado -> `truncated: true`.
//! - `unload()` envía `keep_alive: 0` a `/api/generate` para liberar RAM (8 GB).

mod config;
mod stream;

pub use config::{ModelProfile, OllamaConfig};

use async_trait::async_trait;
use ferimenty_domain::{BackendInfo, CancelToken, FerimentyError};
use ferimenty_ports::{ChatRequest, ChatResponse, LlmBackend, LlmRole, Thinking, TokenSink};
use serde_json::{Value, json};
use std::sync::Arc;
use stream::{Streamed, external, or_cancel};

pub struct OllamaBackend {
    cfg: OllamaConfig,
    http: reqwest::Client,
}

struct Call<'a> {
    model: &'a str,
    system: &'a str,
    user: &'a str,
    schema: Option<&'a Value>,
    temperature: f32,
    num_predict: u32,
    think: bool,
    /// Tope de tokens de razonamiento (solo con `think`).
    think_budget: Option<u32>,
}

impl OllamaBackend {
    pub fn new(cfg: OllamaConfig) -> Result<Self, FerimentyError> {
        let http = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(5))
            .build()
            .map_err(|e| FerimentyError::Internal(format!("cliente HTTP: {e}")))?;
        Ok(Self { cfg, http })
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
            LlmRole::Critic | LlmRole::Segmenter => &self.cfg.planner_model,
            LlmRole::SceneAuthor | LlmRole::SceneFixer => &self.cfg.scene_model,
        }
    }

    fn body(&self, c: &Call<'_>) -> Value {
        let mut b = json!({
            "model": c.model,
            "messages": [
                {"role": "system", "content": c.system},
                {"role": "user", "content": c.user},
            ],
            "stream": true,
            "keep_alive": self.cfg.keep_alive,
            "options": {
                "num_ctx": self.cfg.num_ctx,
                "num_predict": c.num_predict,
                "temperature": c.temperature,
                "top_p": self.cfg.top_p,
            },
        });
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
            .post(self.url("/api/chat"))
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
        Ok(v["models"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|m| m["name"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default())
    }

    async fn chat_thinking(
        &self,
        req: &ChatRequest,
        budget: u32,
        thinking_model: &str,
        cancel: &CancelToken,
    ) -> Result<ChatResponse, FerimentyError> {
        let budget = budget.min(self.cfg.thinking_budget_tokens);
        let first = self
            .run(
                &Call {
                    model: thinking_model,
                    system: &req.system,
                    user: &req.user,
                    schema: None,
                    temperature: req.temperature,
                    num_predict: budget.saturating_add(req.max_tokens),
                    think: true,
                    think_budget: Some(budget),
                },
                req.stream_to.as_ref(),
                cancel,
            )
            .await?;
        // Razonamiento agotado sin respuesta: reintento con el instruct (sin thinking).
        if first.content.trim().is_empty() {
            let mut r = self.chat_plain(req, cancel).await?;
            r.tokens_out = r.tokens_out.saturating_add(first.tokens_out);
            r.tokens_in = r.tokens_in.saturating_add(first.tokens_in);
            r.thinking = Some(first.thinking).filter(|t| !t.is_empty());
            return Ok(r);
        }
        let thinking = Some(first.thinking.clone()).filter(|t| !t.is_empty());
        let Some(schema) = req.json_schema.as_ref() else {
            return Ok(ChatResponse {
                truncated: first.truncated(req.max_tokens.saturating_add(budget)),
                content: first.content,
                thinking,
                tokens_in: first.tokens_in,
                tokens_out: first.tokens_out,
            });
        };
        // Segundo paso: el instruct estructura el borrador libre con `format`.
        let user = format!(
            "{}\n\nBORRADOR (texto libre, ya razonado):\n{}\n\nEntrega el resultado final SOLO en el JSON del esquema.",
            req.user, first.content
        );
        let second = self
            .run(
                &Call {
                    model: self.model_for(req.role),
                    system: &req.system,
                    user: &user,
                    schema: Some(schema),
                    temperature: req.temperature.min(0.4),
                    num_predict: req.max_tokens,
                    think: false,
                    think_budget: None,
                },
                req.stream_to.as_ref(),
                cancel,
            )
            .await?;
        Ok(ChatResponse {
            truncated: second.truncated(req.max_tokens),
            content: second.content,
            thinking,
            tokens_in: first.tokens_in.saturating_add(second.tokens_in),
            tokens_out: first.tokens_out.saturating_add(second.tokens_out),
        })
    }

    async fn chat_plain(
        &self,
        req: &ChatRequest,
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
                    num_predict: req.max_tokens,
                    think: false,
                    think_budget: None,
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
        })
    }
}

#[async_trait]
impl LlmBackend for OllamaBackend {
    async fn chat(
        &self,
        req: ChatRequest,
        cancel: &CancelToken,
    ) -> Result<ChatResponse, FerimentyError> {
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        match (&req.thinking, &self.cfg.thinking_model) {
            (Thinking::Budget { max_tokens }, Some(tm)) => {
                self.chat_thinking(&req, *max_tokens, tm, cancel).await
            }
            _ => self.chat_plain(&req, cancel).await,
        }
    }

    /// `keep_alive: 0` a cada modelo configurado. Si Ollama no responde no hay nada cargado: `Ok`.
    async fn unload(&self) -> Result<(), FerimentyError> {
        let mut models: Vec<&str> = vec![
            &self.cfg.writer_model,
            &self.cfg.planner_model,
            &self.cfg.scene_model,
        ];
        if let Some(t) = &self.cfg.thinking_model {
            models.push(t);
        }
        models.sort_unstable();
        models.dedup();
        for m in models {
            let r = self
                .http
                .post(self.url("/api/generate"))
                .json(&json!({"model": m, "keep_alive": 0}))
                .send()
                .await;
            match r {
                Err(e) if e.is_connect() => return Ok(()),
                Err(e) => return Err(external(format!("unload {m}: {e}"), true)),
                Ok(resp) => {
                    let st = resp.status();
                    if !st.is_success() && st.as_u16() != 404 {
                        return Err(external(
                            format!("unload {m}: HTTP {st}"),
                            st.is_server_error(),
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    fn describe(&self) -> BackendInfo {
        BackendInfo {
            adapter: "ollama".into(),
            model: self.cfg.writer_model.clone(),
            license: self.cfg.license.clone(),
        }
    }
}
