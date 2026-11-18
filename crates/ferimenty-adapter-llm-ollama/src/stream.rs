//! Lectura NDJSON de `/api/chat` con cancelación cooperativa.

use ferimenty_domain::{CancelToken, FerimentyError};
use ferimenty_ports::TokenSink;
use futures::StreamExt;
use serde_json::Value;
use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(50);

pub(crate) fn external(message: String, retryable: bool) -> FerimentyError {
    FerimentyError::External {
        service: "ollama".into(),
        message,
        retryable,
    }
}

pub(crate) fn map_transport(base: &str) -> impl Fn(reqwest::Error) -> FerimentyError + '_ {
    move |e| {
        if e.is_connect() {
            external(
                format!("no se pudo conectar a Ollama en {base} (¿`ollama serve`?)"),
                true,
            )
        } else {
            external(format!("transporte: {e}"), e.is_timeout())
        }
    }
}

/// Espera `fut` sondeando `cancel` cada 50 ms y respetando un límite de silencio.
pub(crate) async fn or_cancel<F: Future>(
    fut: F,
    cancel: &CancelToken,
    limit: Duration,
) -> Result<F::Output, FerimentyError> {
    tokio::pin!(fut);
    let deadline = Instant::now() + limit;
    loop {
        tokio::select! {
            r = &mut fut => return Ok(r),
            _ = tokio::time::sleep(POLL) => {
                if cancel.is_cancelled() {
                    return Err(FerimentyError::Cancelled);
                }
                if Instant::now() >= deadline {
                    return Err(external("Ollama no responde (tiempo de espera agotado)".into(), true));
                }
            }
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Streamed {
    pub content: String,
    pub thinking: String,
    pub tokens_in: u32,
    pub tokens_out: u32,
    pub done_reason: Option<String>,
}

impl Streamed {
    /// Cortado por el tope: `done_reason == "length"` o, sin razón, `eval_count >= tope`.
    pub fn truncated(&self, cap: u32) -> bool {
        match self.done_reason.as_deref() {
            Some("length") => true,
            Some(_) => false,
            None => self.tokens_out >= cap,
        }
    }
}

pub(crate) async fn read_stream(
    resp: reqwest::Response,
    model: &str,
    think_budget: Option<u32>,
    sink: Option<&Arc<dyn TokenSink>>,
    cancel: &CancelToken,
    idle: Duration,
) -> Result<Streamed, FerimentyError> {
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        let msg = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|v| v["error"].as_str().map(String::from))
            .unwrap_or(body);
        return Err(if status.as_u16() == 404 {
            external(
                format!("modelo `{model}` no disponible: {msg} (`ollama pull {model}`)"),
                false,
            )
        } else {
            external(format!("HTTP {status}: {msg}"), status.is_server_error())
        });
    }
    let mut bytes = resp.bytes_stream();
    let mut out = Streamed::default();
    let mut buf: Vec<u8> = Vec::new();
    let (mut chunks_out, mut chunks_think) = (0u32, 0u32);
    let mut done = false;
    'outer: loop {
        let next = or_cancel(bytes.next(), cancel, idle).await?;
        let Some(item) = next else { break };
        let chunk = item.map_err(|e| external(format!("stream cortado: {e}"), true))?;
        buf.extend_from_slice(&chunk);
        while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = buf.drain(..=pos).collect();
            if apply_line(
                &line,
                &mut out,
                sink,
                &mut chunks_out,
                &mut chunks_think,
                &mut done,
            )? {
                break 'outer;
            }
            if let Some(b) = think_budget
                && out.content.is_empty()
                && chunks_think > b
            {
                // Razonamiento agotado sin respuesta: se suelta la conexión.
                out.done_reason = Some("length".into());
                out.tokens_out = out.tokens_out.max(chunks_think);
                return Ok(out);
            }
        }
    }
    if !buf.iter().all(u8::is_ascii_whitespace) {
        apply_line(
            &buf,
            &mut out,
            sink,
            &mut chunks_out,
            &mut chunks_think,
            &mut done,
        )?;
    }
    if !done {
        return Err(external("el stream terminó sin `done`".into(), true));
    }
    if out.tokens_out == 0 {
        out.tokens_out = chunks_out + chunks_think;
    }
    Ok(out)
}

/// Devuelve `true` al ver `done`.
fn apply_line(
    line: &[u8],
    out: &mut Streamed,
    sink: Option<&Arc<dyn TokenSink>>,
    chunks_out: &mut u32,
    chunks_think: &mut u32,
    done: &mut bool,
) -> Result<bool, FerimentyError> {
    if line.iter().all(u8::is_ascii_whitespace) {
        return Ok(false);
    }
    let v: Value = serde_json::from_slice(line)
        .map_err(|e| external(format!("línea NDJSON inválida: {e}"), true))?;
    if let Some(e) = v["error"].as_str() {
        return Err(external(e.to_string(), false));
    }
    if let Some(t) = v["message"]["thinking"].as_str().filter(|t| !t.is_empty()) {
        out.thinking.push_str(t);
        *chunks_think += 1;
    }
    if let Some(c) = v["message"]["content"].as_str().filter(|c| !c.is_empty()) {
        out.content.push_str(c);
        *chunks_out += 1;
        if let Some(s) = sink {
            s.on_tokens(c, *chunks_out);
        }
    }
    if v["done"].as_bool() == Some(true) {
        *done = true;
        out.done_reason = v["done_reason"].as_str().map(String::from);
        out.tokens_in = v["prompt_eval_count"].as_u64().unwrap_or(0) as u32;
        out.tokens_out = v["eval_count"].as_u64().unwrap_or(0) as u32;
        return Ok(true);
    }
    Ok(false)
}
