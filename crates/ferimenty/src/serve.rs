use ferimenty::{build, load_profile};
use ferimenty_adapter_http::{self as http, HttpState};
use std::{io, net::SocketAddr, path::Path, sync::Arc};

pub async fn run(
    profile: &str,
    data_dir: Option<&Path>,
    front_dir: &Path,
    bind: Option<SocketAddr>,
    mcp_http: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if mcp_http {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "MCP por HTTP se incorpora en el hito N7",
        )
        .into());
    }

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
        events: app,
        artifacts: built.artifacts,
    };
    let listener = tokio::net::TcpListener::bind(bind).await?;
    eprintln!("Ferimenty disponible en http://{}", listener.local_addr()?);
    http::serve(listener, http::router(state, front_dir)).await?;
    Ok(())
}
