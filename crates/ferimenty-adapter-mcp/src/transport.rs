//! Stdio reserva stdout al protocolo. HTTP reutiliza el listener loopback del binario.

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
};
use rmcp::{ServerHandler, ServiceExt};
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use subtle::ConstantTimeEq;

pub async fn serve_stdio(server: impl ServerHandler) -> Result<(), Box<dyn std::error::Error>> {
    server
        .serve(rmcp::transport::stdio_pipes())
        .await?
        .waiting()
        .await?;
    Ok(())
}

/// Monta /mcp en la raíz del router local.
pub fn http_router<S>(server: S, bind: SocketAddr, data_dir: &Path) -> io::Result<Router>
where
    S: ServerHandler + Clone,
{
    if !bind.ip().is_loopback() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "MCP HTTP requiere una dirección loopback",
        ));
    }
    let token = Arc::new(local_token(data_dir)?);
    let cfg = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_max_request_body_bytes(256 * 1024)
        .with_allowed_hosts(["localhost".to_string(), bind.ip().to_string()])
        .enforce_origin_validation();
    let service = StreamableHttpService::new(
        move || Ok(server.clone()),
        Arc::new(LocalSessionManager::default()),
        cfg,
    );
    Ok(Router::new()
        .route_service("/mcp", service)
        .route_layer(middleware::from_fn_with_state(token, authenticate)))
}

async fn authenticate(State(token): State<Arc<String>>, request: Request, next: Next) -> Response {
    let provided = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("Bearer"))
        .map(|(_, value)| value.as_bytes());
    if provided.is_some_and(|value| bool::from(value.ct_eq(token.as_bytes()))) {
        return next.run(request).await;
    }
    (
        StatusCode::UNAUTHORIZED,
        [(header::WWW_AUTHENTICATE, "Bearer")],
    )
        .into_response()
}

fn local_token(data_dir: &Path) -> io::Result<String> {
    use std::fs;
    let path = data_dir.join("mcp-token");
    let read = || {
        let metadata = fs::symlink_metadata(&path)?;
        if !metadata.is_file() || metadata.len() != 65 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "archivo mcp-token inválido",
            ));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o077 != 0 {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "mcp-token debe ser privado (0600)",
                ));
            }
        }
        let token = fs::read_to_string(&path)?;
        token
            .strip_suffix('\n')
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(str::to_owned)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "archivo mcp-token inválido"))
    };
    match read() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        result => return result,
    }
    let mut secret = [0_u8; 32];
    getrandom::fill(&mut secret).map_err(|e| io::Error::other(e.to_string()))?;
    let token = hex::encode(secret);
    let mut temp = tempfile::NamedTempFile::new_in(data_dir)?;
    writeln!(temp, "{token}")?;
    temp.as_file().sync_all()?;
    match temp.persist_noclobber(&path) {
        Ok(_) => Ok(token),
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => read(),
        Err(e) => Err(e.error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::Request;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    #[derive(Clone)]
    struct Probe;

    impl ServerHandler for Probe {}

    #[tokio::test]
    async fn streamable_http_authenticates_and_accepts_modern_discovery() {
        let dir = tempfile::tempdir().unwrap();
        let bind = "127.0.0.1:8787".parse().unwrap();
        let router = http_router(Probe, bind, dir.path()).unwrap();
        let token = local_token(dir.path()).unwrap();
        let authorization = format!("Bearer {token}");

        let body = json!({
            "jsonrpc":"2.0", "id":1, "method":"server/discover",
            "params":{"_meta":{
                "io.modelcontextprotocol/protocolVersion":"2026-07-28",
                "io.modelcontextprotocol/clientInfo":{"name":"transport-smoke","version":"1"},
                "io.modelcontextprotocol/clientCapabilities":{}
            }}
        });
        let exchange = |host, origin, auth| {
            let mut request = Request::post("/mcp")
                .header(header::HOST, host)
                .header(header::ACCEPT, "application/json, text/event-stream")
                .header(header::CONTENT_TYPE, "application/json")
                .header("mcp-protocol-version", "2026-07-28")
                .header("mcp-method", "server/discover");
            if let Some(value) = origin {
                request = request.header(header::ORIGIN, value);
            }
            if let Some(value) = auth {
                request = request.header(header::AUTHORIZATION, value);
            }
            router
                .clone()
                .oneshot(request.body(Body::from(body.to_string())).unwrap())
        };
        for (host, origin, auth, status) in [
            ("127.0.0.1:8787", None, None, StatusCode::UNAUTHORIZED),
            (
                "127.0.0.1:8787",
                None,
                Some("Bearer bad"),
                StatusCode::UNAUTHORIZED,
            ),
            (
                "example.invalid:8787",
                None,
                Some(authorization.as_str()),
                StatusCode::FORBIDDEN,
            ),
            (
                "127.0.0.1:8787",
                Some("https://example.invalid"),
                Some(authorization.as_str()),
                StatusCode::FORBIDDEN,
            ),
        ] {
            let response = exchange(host, origin, auth).await.unwrap();
            assert_eq!(response.status(), status);
        }
        let response = exchange("127.0.0.1:8787", None, Some(&authorization))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(!response.headers().contains_key("mcp-session-id"));
        let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        let parsed: Value = serde_json::from_slice(&body).unwrap();
        assert!(
            parsed["result"]["supportedVersions"]
                .as_array()
                .unwrap()
                .contains(&json!("2026-07-28"))
        );
        assert!(http_router(Probe, "0.0.0.0:8787".parse().unwrap(), dir.path()).is_err());
    }
}
