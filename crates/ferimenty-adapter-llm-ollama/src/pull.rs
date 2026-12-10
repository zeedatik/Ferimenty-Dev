//! Descarga de un modelo con `POST /api/pull` (NDJSON) y sondeo de si Ollama responde. Sirve al primer
//! arranque: la persona no ejecuta `ollama pull`, la app lo hace y muestra el progreso.

use crate::stream::{external, map_transport, or_cancel};
use ferimenty_domain::{CancelToken, FerimentyError};
use futures::StreamExt;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::time::Duration;

/// Una línea del NDJSON de `/api/pull`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PullLine {
    /// `status` con, a veces, el avance de una capa (`digest`, `completed`, `total`).
    Progress {
        status: String,
        digest: Option<String>,
        completed: u64,
        total: u64,
    },
    Error(String),
}

/// Avance agregado de todas las capas.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PullUpdate {
    pub status: String,
    pub bytes_done: u64,
    pub bytes_total: u64,
}

pub fn parse_pull_line(line: &str) -> Option<PullLine> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    if let Some(e) = v.get("error").and_then(Value::as_str) {
        return Some(PullLine::Error(e.to_owned()));
    }
    Some(PullLine::Progress {
        status: v.get("status")?.as_str()?.to_owned(),
        digest: v.get("digest").and_then(Value::as_str).map(str::to_owned),
        completed: v.get("completed").and_then(Value::as_u64).unwrap_or(0),
        total: v.get("total").and_then(Value::as_u64).unwrap_or(0),
    })
}

/// ¿Responde Ollama en `base_url`? (`GET /api/version`, 2 s.)
pub async fn is_running(base_url: &str) -> bool {
    let Ok(http) = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(2))
        .build()
    else {
        return false;
    };
    http.get(format!("{}/api/version", base_url.trim_end_matches('/')))
        .send()
        .await
        .is_ok_and(|r| r.status().is_success())
}

/// Descarga `model`. `on_update` recibe el avance agregado; termina con `Ok` al llegar `success`.
pub async fn pull_model(
    base_url: &str,
    model: &str,
    cancel: &CancelToken,
    mut on_update: impl FnMut(PullUpdate) + Send,
) -> Result<(), FerimentyError> {
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| FerimentyError::Internal(format!("cliente HTTP: {e}")))?;
    let base = base_url.trim_end_matches('/');
    // Cancelable también mientras se espera la primera respuesta.
    let resp = or_cancel(
        http.post(format!("{base}/api/pull"))
            .json(&json!({"model": model, "stream": true}))
            .send(),
        cancel,
        Duration::from_secs(120),
    )
    .await?
    .map_err(map_transport(base))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        let msg = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|v| v["error"].as_str().map(String::from))
            .unwrap_or(body);
        return Err(external(
            format!("HTTP {status}: {msg}"),
            status.is_server_error(),
        ));
    }
    // Descargar capas grandes puede tardar en dar señales: se tolera un silencio largo.
    let idle = Duration::from_secs(120);
    let mut bytes = resp.bytes_stream();
    let mut buf: Vec<u8> = Vec::new();
    let mut layers: HashMap<String, (u64, u64)> = HashMap::new();
    let mut success = false;
    loop {
        let Some(item) = or_cancel(bytes.next(), cancel, idle).await? else {
            break;
        };
        buf.extend_from_slice(&item.map_err(|e| external(format!("stream cortado: {e}"), true))?);
        while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = buf.drain(..=pos).collect();
            match parse_pull_line(&String::from_utf8_lossy(&line)) {
                Some(PullLine::Error(e)) => return Err(external(e, false)),
                Some(PullLine::Progress {
                    status,
                    digest,
                    completed,
                    total,
                }) => {
                    if let (Some(d), true) = (digest, total > 0) {
                        layers.insert(d, (completed.min(total), total));
                    }
                    success |= status == "success";
                    on_update(PullUpdate {
                        status,
                        bytes_done: layers.values().map(|l| l.0).sum(),
                        bytes_total: layers.values().map(|l| l.1).sum(),
                    });
                }
                None => {}
            }
        }
    }
    if success {
        Ok(())
    } else {
        Err(external(
            "la descarga terminó sin confirmación de Ollama".into(),
            true,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn parses_progress_error_and_ignores_garbage() {
        assert_eq!(
            parse_pull_line(
                r#"{"status":"pulling abc","digest":"sha256:abc","total":100,"completed":40}"#
            ),
            Some(PullLine::Progress {
                status: "pulling abc".into(),
                digest: Some("sha256:abc".into()),
                completed: 40,
                total: 100
            })
        );
        assert_eq!(
            parse_pull_line(r#"{"status":"pulling manifest"}"#),
            Some(PullLine::Progress {
                status: "pulling manifest".into(),
                digest: None,
                completed: 0,
                total: 0
            })
        );
        assert_eq!(
            parse_pull_line(r#"{"error":"pull model manifest: file does not exist"}"#),
            Some(PullLine::Error(
                "pull model manifest: file does not exist".into()
            ))
        );
        assert_eq!(parse_pull_line("no es json"), None);
        assert_eq!(parse_pull_line(""), None);
    }

    #[tokio::test]
    async fn aggregates_layers_and_requires_success() {
        let server = MockServer::start().await;
        let body = [
            r#"{"status":"pulling manifest"}"#,
            r#"{"status":"pulling a","digest":"sha256:a","total":100,"completed":50}"#,
            r#"{"status":"pulling b","digest":"sha256:b","total":300,"completed":0}"#,
            r#"{"status":"pulling a","digest":"sha256:a","total":100,"completed":100}"#,
            r#"{"status":"pulling b","digest":"sha256:b","total":300,"completed":150}"#,
            r#"{"status":"success"}"#,
        ]
        .join("\n")
            + "\n";
        Mock::given(method("POST"))
            .and(path("/api/pull"))
            .respond_with(ResponseTemplate::new(200).set_body_string(body))
            .mount(&server)
            .await;
        let mut seen = Vec::new();
        pull_model(&server.uri(), "qwen3:4b", &CancelToken::new(), |u| {
            seen.push(u)
        })
        .await
        .unwrap();
        let last = seen.last().unwrap();
        assert_eq!(last.status, "success");
        assert_eq!((last.bytes_done, last.bytes_total), (250, 400));
        assert!(
            seen.iter()
                .any(|u| u.bytes_done == 50 && u.bytes_total == 100)
        );
    }

    #[tokio::test]
    async fn a_stream_error_line_and_a_missing_success_fail() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/pull"))
            .respond_with(ResponseTemplate::new(200).set_body_string(
                "{\"status\":\"pulling manifest\"}\n{\"error\":\"disco lleno\"}\n",
            ))
            .mount(&server)
            .await;
        let e = pull_model(&server.uri(), "m", &CancelToken::new(), |_| {})
            .await
            .unwrap_err();
        assert!(e.to_string().contains("disco lleno"), "{e}");

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200).set_body_string("{\"status\":\"pulling manifest\"}\n"),
            )
            .mount(&server)
            .await;
        assert!(
            pull_model(&server.uri(), "m", &CancelToken::new(), |_| {})
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn cancelling_stops_the_pull_and_is_running_probes_version() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/pull"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_string("{\"status\":\"pulling manifest\"}\n")
                    .set_delay(Duration::from_secs(30)),
            )
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/version"))
            .respond_with(ResponseTemplate::new(200).set_body_string("{\"version\":\"0.1\"}"))
            .mount(&server)
            .await;
        assert!(is_running(&server.uri()).await);
        assert!(!is_running("http://127.0.0.1:9").await);
        let cancel = CancelToken::new();
        let c = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(200)).await;
            c.cancel();
        });
        let e = pull_model(&server.uri(), "m", &cancel, |_| {})
            .await
            .unwrap_err();
        assert!(matches!(e, FerimentyError::Cancelled), "{e}");
    }
}
