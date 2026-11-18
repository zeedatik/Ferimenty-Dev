//! Binario `ferimenty`: raíz de composición + CLI (docs/14 §1). En N0 solo hay el esqueleto:
//! los subcomandos compilan y avisan del hito que los implementa.

use clap::{Parser, Subcommand};
use std::path::PathBuf;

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
        #[arg(long, default_value = "deploy/profiles/fake.toml")]
        profile: PathBuf,
    },
    /// Ejecuta el pipeline completo desde la línea de comandos (N3/N8).
    Run {
        #[arg(long, default_value = "deploy/profiles/fake.toml")]
        profile: PathBuf,
        /// Idea inicial del video.
        #[arg(long)]
        prompt: Option<String>,
        /// Duración objetivo en segundos.
        #[arg(long, default_value_t = 60)]
        seconds: u32,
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

#[tokio::main(flavor = "current_thread")]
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
        Command::Mcp { .. } => not_implemented("mcp", "N7"),
        Command::Run { .. } => not_implemented("run", "N3/N8"),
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
