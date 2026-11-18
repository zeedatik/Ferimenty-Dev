//! Binario `ferimenty`: raíz de composición + CLI (docs/14 §1). En N0 solo hay el esqueleto:
//! los subcomandos compilan y avisan del hito que los implementa.

use clap::{Parser, Subcommand};
use ferimenty::run::{RunOptions, run};
use ferimenty::{build, load_profile};
use ferimenty_adapter_mcp::{McpServer, serve_stdio};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Parser, Debug)]
#[command(
    name = "ferimenty",
    about = "Ferimenty: guion -> voz -> escenas PNG -> video",
    disable_version_flag = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Arranca la API HTTP + front (N5).
    Serve {
        /// Archivo de perfil TOML (p. ej. deploy/profiles/fake.toml).
        #[arg(long, default_value = "deploy/profiles/fake.toml")]
        profile: PathBuf,
        /// Expone también MCP por HTTP streamable en loopback (N7).
        #[arg(long)]
        mcp_http: bool,
    },
    /// Servidor MCP por stdio, para Claude Desktop (N7).
    #[command(alias = "mcp-stdio")]
    Mcp {
        /// Perfil embebido (fake, media, dev-mac) o archivo de configuración TOML.
        #[arg(long, default_value = "fake")]
        profile: String,
        /// Carpeta de datos (por defecto, la indicada en el perfil).
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
    /// Ejecuta el pipeline completo desde la línea de comandos (N3/N8).
    Run {
        /// Perfil embebido (`fake`, `media`, `dev-mac`) o ruta a un TOML.
        #[arg(long, default_value = "fake")]
        profile: String,
        /// Carpeta de datos (por defecto la `[data] dir` del perfil).
        #[arg(long)]
        data_dir: Option<PathBuf>,
        /// Idea inicial del video.
        #[arg(long)]
        prompt: Option<String>,
        /// Duración objetivo en segundos.
        #[arg(long, default_value_t = 60)]
        seconds: u32,
        /// Nodos (escenas) objetivo; por defecto ~1 por cada 3 s.
        #[arg(long)]
        nodes: Option<u32>,
        /// Aprueba el guion automáticamente aunque el score no alcance el umbral.
        #[arg(long)]
        force_approve: bool,
    },
    /// Imprime la versión del binario y del contrato.
    Version,
}

fn not_implemented(what: &str, milestone: &str) -> std::process::ExitCode {
    eprintln!("ferimenty {what}: aún no implementado (hito {milestone}, docs/14 §4.2)");
    std::process::ExitCode::from(2)
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> std::process::ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Version => {
            println!(
                "ferimenty {} (contract v{})",
                env!("CARGO_PKG_VERSION"),
                ferimenty_domain::CONTRACT_VERSION
            );
            std::process::ExitCode::SUCCESS
        }
        Command::Serve { .. } => not_implemented("serve", "N5"),
        Command::Mcp { profile, data_dir } => {
            let built = match load_profile(&profile)
                .and_then(|config| build(&config, data_dir.as_deref()))
            {
                Ok(built) => built,
                Err(error) => {
                    eprintln!("ferimenty mcp: {error}");
                    return std::process::ExitCode::FAILURE;
                }
            };
            let server = McpServer::new(Arc::new(built.app), built.artifacts, built.data_dir);
            match serve_stdio(server).await {
                Ok(()) => std::process::ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("ferimenty mcp: {error}");
                    std::process::ExitCode::FAILURE
                }
            }
        }
        Command::Run {
            profile,
            data_dir,
            prompt,
            seconds,
            nodes,
            force_approve,
        } => {
            let Some(prompt) = prompt else {
                eprintln!("ferimenty run: falta --prompt");
                return std::process::ExitCode::from(2);
            };
            let built = match load_profile(&profile).and_then(|c| build(&c, data_dir.as_deref())) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("ferimenty run: {e}");
                    return std::process::ExitCode::FAILURE;
                }
            };
            let opts = RunOptions {
                prompt,
                seconds: seconds as f32,
                force_approve,
                nodes,
            };
            match run(&built, opts).await {
                Ok(r) => {
                    println!("proyecto: {}", r.project);
                    println!("estado: {:?}", r.state);
                    match r.mp4 {
                        Some(p) => println!("mp4: {}", p.display()),
                        None => println!("mp4: (ninguno)"),
                    }
                    std::process::ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("ferimenty run: {e}");
                    std::process::ExitCode::FAILURE
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn parses_skeleton_subcommands() {
        for args in [
            vec!["ferimenty", "serve"],
            vec!["ferimenty", "serve", "--mcp-http"],
            vec!["ferimenty", "mcp"],
            vec!["ferimenty", "mcp-stdio"],
            vec![
                "ferimenty",
                "run",
                "--prompt",
                "x",
                "--seconds",
                "30",
                "--force-approve",
            ],
            vec!["ferimenty", "version"],
        ] {
            Cli::try_parse_from(&args).unwrap_or_else(|e| panic!("{args:?}: {e}"));
        }
    }
}
