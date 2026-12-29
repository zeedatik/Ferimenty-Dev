use ferimenty::{build, load_profile};
use ferimenty_adapter_http::{self as http, HttpState};
use ferimenty_adapter_mcp::{McpServer, http_router};
use std::{io, net::SocketAddr, path::Path, sync::Arc};

fn ensure_bind_allowed(
    bind: SocketAddr,
    container_network: bool,
    mcp_http: bool,
) -> io::Result<()> {
    if bind.ip().is_loopback() || (container_network && !mcp_http) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Se requiere loopback, salvo para la API web con server.container_network",
        ))
    }
}

pub async fn run(
    profile: &str,
    data_dir: Option<&Path>,
    front_dir: &Path,
    bind: Option<SocketAddr>,
    mcp_http: bool,
    tls: Option<(&Path, &Path)>,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = load_profile(profile)?;
    let bind = match bind {
        Some(addr) => addr,
        None => config.server.bind.parse()?,
    };
    let mcp_http = mcp_http || config.mcp.http;
    ensure_bind_allowed(bind, config.server.container_network, mcp_http)?;
    if !front_dir.join("index.html").is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("No se encontró el front en {}", front_dir.display()),
        )
        .into());
    }

    let built = build(&config, data_dir)?;
    // Si una IA conectada por MCP está trabajando, sus trabajos siguen vivos aunque se abra la app.
    if built.presence.alone {
        built.app.mark_interrupted_on_boot().await?;
    }
    let app = Arc::new(built.app);
    built.account.spawn_background();
    let state = HttpState {
        account: Arc::new(ferimenty_account::AccountHandle(built.account.clone())),
        projects: app.clone(),
        pipeline: app.clone(),
        scenes: app.clone(),
        catalog: app.clone(),
        events: app.clone(),
        artifacts: built.artifacts.clone(),
        environment: Arc::new(ferimenty::environment::HostEnvironment),
        illustration: app.clone(),
        first_run: Arc::new(ferimenty::arranque::FirstRunService::new(
            &built.data_dir,
            Arc::new(ferimenty::arranque::RealHost {
                profile: profile.to_owned(),
                data_dir: built.data_dir.clone(),
            }),
        )),
    };
    let listener = tokio::net::TcpListener::bind(bind).await?;
    let addr = listener.local_addr()?;
    let mut router = http::router(state, front_dir);
    if mcp_http {
        let mcp = McpServer::new(app, built.artifacts, built.data_dir.clone());
        router = router.merge(http_router(mcp, addr, &built.data_dir)?);
    }
    // HTTPS siempre: sin certificado propio se usa la identidad local autofirmada.
    let (cert, key) = match tls {
        Some((c, k)) => (c.to_path_buf(), k.to_path_buf()),
        None => ferimenty_transport_tls::local_identity(&built.data_dir)?,
    };
    let acceptor = ferimenty_transport_tls::load(&cert, &key)?;
    eprintln!("Ferimenty disponible en https://{addr}");
    http::serve(
        ferimenty_transport_tls::Listener::new(listener, acceptor),
        router,
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn container_network_opt_in_never_exposes_mcp_http() {
        let loopback = "127.0.0.1:8787".parse().unwrap();
        let container = "0.0.0.0:8787".parse().unwrap();
        assert!(ensure_bind_allowed(loopback, false, true).is_ok());
        assert!(ensure_bind_allowed(container, false, false).is_err());
        assert!(ensure_bind_allowed(container, true, false).is_ok());
        assert!(ensure_bind_allowed(container, true, true).is_err());
    }
}
