//! Traza de lo que de verdad entra y sale del LLM (FI.1.1 y FI.1.2 del plan de fidelidad).
//!
//! [`TracingLlm`] envuelve un `LlmBackend` y escribe, por llamada, una línea JSON con el mensaje
//! **exacto** de sistema y de usuario, los parámetros, la respuesta cruda y los tokens reales. No
//! cambia lo que se envía ni lo que se devuelve. Es un modo de diagnóstico: solo se activa con
//! `FERIMENTY_LLM_TRACE=<directorio>`, escribe únicamente en disco local (`llm-trace.jsonl`, con
//! permisos 0600 en Unix) y contiene el texto del guion del usuario, así que se borra antes de
//! exportar o compartir un proyecto.
//!
//! La atribución al plano la da [`with_trace_scope`]; sin ámbito se intenta leer `beat_id: bNN` del
//! mensaje del usuario y la línea lo marca con `scope_source`.

use async_trait::async_trait;
use ferimenty_domain::{BackendInfo, CancelToken, FerimentyError};
use ferimenty_ports::{ChatRequest, ChatResponse, LlmBackend, LlmDiagnostics};
use serde_json::{Value, json};
use std::fs::{File, OpenOptions};
use std::future::Future;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Variable de entorno que activa la traza (directorio de salida).
pub const TRACE_ENV: &str = "FERIMENTY_LLM_TRACE";
/// Nombre del archivo de la traza dentro del directorio.
pub const TRACE_FILE: &str = "llm-trace.jsonl";

tokio::task_local! {
    static SCOPE: String;
}

/// Ejecuta `future` atribuyendo sus llamadas al LLM al plano `scope` (p. ej. `b03`).
pub async fn with_trace_scope<F: Future>(scope: impl Into<String>, future: F) -> F::Output {
    SCOPE.scope(scope.into(), future).await
}

fn trace_io(e: &std::io::Error) -> FerimentyError {
    FerimentyError::External {
        service: "traza del LLM".into(),
        message: e.to_string(),
        retryable: false,
    }
}

fn epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

pub struct TracingLlm {
    inner: Arc<dyn LlmBackend>,
    out: Mutex<File>,
    num_ctx: u32,
    session: u64,
    seq: AtomicU64,
}

impl TracingLlm {
    /// `num_ctx` es el contexto con el que el adaptador abre el modelo (para el % de uso).
    pub fn new(
        inner: Arc<dyn LlmBackend>,
        dir: &Path,
        num_ctx: u32,
    ) -> Result<Self, FerimentyError> {
        std::fs::create_dir_all(dir).map_err(|e| trace_io(&e))?;
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let out = options
            .open(dir.join(TRACE_FILE))
            .map_err(|e| trace_io(&e))?;
        Ok(Self {
            inner,
            out: Mutex::new(out),
            num_ctx,
            session: epoch_ms(),
            seq: AtomicU64::new(0),
        })
    }

    /// Envuelve `inner` si `FERIMENTY_LLM_TRACE` está definida y no vacía; si no, lo devuelve igual.
    pub fn from_env(
        inner: Arc<dyn LlmBackend>,
        num_ctx: u32,
    ) -> Result<Arc<dyn LlmBackend>, FerimentyError> {
        match std::env::var_os(TRACE_ENV).filter(|v| !v.is_empty()) {
            Some(dir) => Ok(Arc::new(Self::new(inner, Path::new(&dir), num_ctx)?)),
            None => Ok(inner),
        }
    }

    fn scope_of(user: &str) -> (Value, &'static str) {
        if let Ok(scope) = SCOPE.try_with(Clone::clone) {
            return (json!(scope), "scope");
        }
        let beat = user.split("beat_id: ").nth(1).and_then(|rest| {
            let id: String = rest
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            (!id.is_empty()).then_some(id)
        });
        match beat {
            Some(id) => (json!(id), "user_text"),
            None => (Value::Null, "none"),
        }
    }

    fn record(&self, req: &ChatRequest, result: &Result<ChatResponse, FerimentyError>, ms: u128) {
        let (scope, scope_source) = Self::scope_of(&req.user);
        let system_chars = req.system.chars().count();
        let user_chars = req.user.chars().count();
        let line = json!({
            "trace_version": 1,
            "session": self.session,
            "seq": self.seq.fetch_add(1, Ordering::Relaxed),
            "ts_ms": epoch_ms(),
            "role": req.role,
            "scope": scope,
            "scope_source": scope_source,
            "model": self.inner.describe().model,
            "num_ctx": self.num_ctx,
            "request": {
                "system": req.system,
                "user": req.user,
                "json_schema": req.json_schema,
                "temperature": req.temperature,
                "max_tokens": req.max_tokens,
                "thinking": req.thinking,
                "system_chars": system_chars,
                "user_chars": user_chars,
            },
            "response": match result {
                Ok(r) => json!({
                    "content": r.content,
                    "thinking": r.thinking,
                    "tokens_in": r.tokens_in,
                    "tokens_out": r.tokens_out,
                    "truncated": r.truncated,
                    "thinking_truncated": r.thinking_truncated,
                    "thinking_tokens": r.thinking_tokens,
                    "context_used": f64::from(r.tokens_in + r.tokens_out) / f64::from(self.num_ctx.max(1)),
                }),
                Err(e) => json!({"error": e.to_string()}),
            },
            "elapsed_ms": ms as u64,
        });
        // La traza nunca debe romper una generación: un fallo al escribir solo se registra.
        let written = serde_json::to_vec(&line).ok().and_then(|mut bytes| {
            bytes.push(b'\n');
            let mut file = self.out.lock().ok()?;
            file.write_all(&bytes).and_then(|()| file.flush()).ok()
        });
        if written.is_none() {
            tracing::warn!("no se pudo escribir la traza del LLM");
        }
    }
}

#[async_trait]
impl LlmBackend for TracingLlm {
    async fn chat(
        &self,
        req: ChatRequest,
        cancel: &CancelToken,
    ) -> Result<ChatResponse, FerimentyError> {
        let started = Instant::now();
        let result = self.inner.chat(req.clone(), cancel).await;
        self.record(&req, &result, started.elapsed().as_millis());
        result
    }

    async fn unload(&self) -> Result<(), FerimentyError> {
        self.inner.unload().await
    }

    async fn ensure_idle(&self) -> Result<(), FerimentyError> {
        self.inner.ensure_idle().await
    }

    async fn embed(
        &self,
        texts: &[String],
        cancel: &CancelToken,
    ) -> Result<Vec<Vec<f32>>, FerimentyError> {
        self.inner.embed(texts, cancel).await
    }

    async fn diagnostics(&self) -> Option<LlmDiagnostics> {
        self.inner.diagnostics().await
    }

    fn describe(&self) -> BackendInfo {
        self.inner.describe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferimenty_ports::{LlmRole, Thinking};

    /// Sistema, usuario, esquema y `max_tokens` de una llamada recibida.
    type Seen = (String, String, Option<Value>, u32);

    /// Guarda lo que recibe y responde con tokens fijos.
    #[derive(Default)]
    struct Recording {
        seen: Mutex<Vec<Seen>>,
        fail: bool,
    }

    #[async_trait]
    impl LlmBackend for Recording {
        async fn chat(
            &self,
            req: ChatRequest,
            _cancel: &CancelToken,
        ) -> Result<ChatResponse, FerimentyError> {
            self.seen.lock().unwrap().push((
                req.system.clone(),
                req.user.clone(),
                req.json_schema.clone(),
                req.max_tokens,
            ));
            if self.fail {
                return Err(FerimentyError::LlmOutput("boom".into()));
            }
            Ok(ChatResponse {
                content: "{\"ok\":true}".into(),
                thinking: None,
                tokens_in: 800,
                tokens_out: 40,
                truncated: false,
                thinking_truncated: false,
                thinking_tokens: None,
            })
        }
        async fn unload(&self) -> Result<(), FerimentyError> {
            Ok(())
        }
        fn describe(&self) -> BackendInfo {
            BackendInfo {
                adapter: "recording".into(),
                model: "m".into(),
                license: String::new(),
            }
        }
    }

    fn request(user: &str) -> ChatRequest {
        ChatRequest {
            role: LlmRole::SceneDirector,
            system: "Eres un director de escena. Ñandú ✓".into(),
            user: user.into(),
            json_schema: Some(json!({"type": "object"})),
            temperature: 0.2,
            max_tokens: 640,
            thinking: Thinking::Off,
            stream_to: None,
        }
    }

    fn lines(dir: &Path) -> Vec<Value> {
        std::fs::read_to_string(dir.join(TRACE_FILE))
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[tokio::test]
    async fn the_trace_matches_byte_for_byte_what_the_backend_received() {
        let dir = tempfile::tempdir().unwrap();
        let inner = Arc::new(Recording::default());
        let traced = TracingLlm::new(inner.clone(), dir.path(), 8192).unwrap();
        let user = "beat_id: b02\nNarración: «Sin llave»\ttab\n";
        let reply = traced
            .chat(request(user), &CancelToken::new())
            .await
            .unwrap();
        assert_eq!(reply.content, "{\"ok\":true}");

        let seen = inner.seen.lock().unwrap();
        let line = &lines(dir.path())[0];
        assert_eq!(line["request"]["system"], seen[0].0);
        assert_eq!(line["request"]["user"], seen[0].1);
        assert_eq!(line["request"]["json_schema"], json!(seen[0].2));
        assert_eq!(line["request"]["max_tokens"], seen[0].3);
        assert_eq!(line["role"], "scene_director");
        assert_eq!(line["response"]["content"], "{\"ok\":true}");
        assert_eq!(line["response"]["tokens_in"], 800);
        assert_eq!(line["response"]["tokens_out"], 40);
        assert_eq!(line["num_ctx"], 8192);
        assert!((line["response"]["context_used"].as_f64().unwrap() - 840.0 / 8192.0).abs() < 1e-9);
        assert_eq!(line["scope"], "b02");
        assert_eq!(line["scope_source"], "user_text");
    }

    #[tokio::test]
    async fn an_explicit_scope_wins_and_errors_are_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let inner = Arc::new(Recording {
            fail: true,
            ..Recording::default()
        });
        let traced = TracingLlm::new(inner, dir.path(), 4096).unwrap();
        let result = with_trace_scope(
            "b07",
            traced.chat(request("beat_id: b99"), &CancelToken::new()),
        )
        .await;
        assert!(result.is_err());
        let line = &lines(dir.path())[0];
        assert_eq!(line["scope"], "b07");
        assert_eq!(line["scope_source"], "scope");
        assert!(line["response"]["error"].as_str().unwrap().contains("boom"));
        assert!(line["request"]["user"].as_str().unwrap().contains("b99"));
    }

    #[tokio::test]
    async fn calls_without_a_beat_are_unattributed_and_appended() {
        let dir = tempfile::tempdir().unwrap();
        let traced = TracingLlm::new(Arc::new(Recording::default()), dir.path(), 8192).unwrap();
        for i in 0..3 {
            traced
                .chat(request(&format!("sin plano {i}")), &CancelToken::new())
                .await
                .unwrap();
        }
        let all = lines(dir.path());
        assert_eq!(all.len(), 3);
        assert!(
            all.iter()
                .all(|l| l["scope"].is_null() && l["scope_source"] == "none")
        );
        assert_eq!(
            all.iter()
                .map(|l| l["seq"].as_u64().unwrap())
                .collect::<Vec<_>>(),
            [0, 1, 2]
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_trace_file_is_private_to_the_user() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        TracingLlm::new(Arc::new(Recording::default()), dir.path(), 8192).unwrap();
        let mode = std::fs::metadata(dir.path().join(TRACE_FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
