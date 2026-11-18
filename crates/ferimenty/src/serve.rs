use ferimenty::{build, load_profile};
use ferimenty_adapter_http::{self as http, HttpState};
use ferimenty_adapter_mcp::{McpServer, http_router};
use std::{io, net::SocketAddr, path::Path, sync::Arc};

pub async fn run(
    profile: &str,
    data_dir: Option<&Path>,
    front_dir: &Path,
    bind: Option<SocketAddr>,
    mcp_http: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = load_profile(profile)?;
    let bind = match bind {
        Some(addr) => addr,
        None => config.server.bind.parse()?,
    };
    if !bind.ip().is_loopback() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "El núcleo local escucha en loopback",
        )
        .into());
    }
    if !front_dir.join("index.html").is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("No se encontró el front en {}", front_dir.display()),
        )
        .into());
    }

    let built = build(&config, data_dir)?;
    built.app.mark_interrupted_on_boot().await?;
    let app = Arc::new(built.app);
    let state = HttpState {
        projects: app.clone(),
        pipeline: app.clone(),
        scenes: app.clone(),
        catalog: app.clone(),
        events: app.clone(),
        artifacts: built.artifacts.clone(),
    };
    let listener = tokio::net::TcpListener::bind(bind).await?;
    let addr = listener.local_addr()?;
    let mut router = http::router(state, front_dir);
    if mcp_http || config.mcp.http {
        let mcp = McpServer::new(app, built.artifacts, built.data_dir.clone());
        router = router.merge(http_router(mcp, addr, &built.data_dir)?);
    }
    eprintln!("Ferimenty disponible en http://{addr}");
    http::serve(listener, router).await?;
    Ok(())
}
