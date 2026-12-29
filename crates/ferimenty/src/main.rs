//! Binario `ferimenty`: raíz de composición y CLI (docs/14 §1).

use clap::{Parser, Subcommand, ValueEnum};
use ferimenty::run::{RunOptions, run};
use ferimenty::{build, load_profile};
use ferimenty_adapter_mcp::{McpServer, serve_stdio};
use ferimenty_domain::{RenderEngine, SceneAuthoring, ScriptEffort, ScriptMode, StoryDepth};
use std::{net::SocketAddr, path::PathBuf, sync::Arc};

mod serve;

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ConnectClient {
    Auto,
    Codex,
    ClaudeCode,
    ClaudeDesktop,
    #[value(name = "opencode")]
    OpenCode,
    #[value(name = "openclaw")]
    OpenClaw,
}

fn run_connect(
    client: ConnectClient,
    profile: &str,
    data_dir: Option<PathBuf>,
    force: bool,
    dry_run: bool,
) -> bool {
    use ferimenty::connect::{self as c, Client, Outcome};
    let Some(home) = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
    else {
        eprintln!("ferimenty connect: no encuentro tu carpeta de usuario");
        return false;
    };
    let command = match std::env::current_exe() {
        Ok(p) => p.to_string_lossy().into_owned(),
        Err(e) => {
            eprintln!("ferimenty connect: {e}");
            return false;
        }
    };
    let profile = std::fs::canonicalize(profile)
        .map_or_else(|_| profile.to_owned(), |p| p.to_string_lossy().into_owned());
    let mut args = vec!["mcp-stdio".to_owned(), "--profile".into(), profile];
    if let Some(dir) = data_dir {
        let dir = std::path::absolute(&dir).unwrap_or(dir);
        args.push("--data-dir".into());
        args.push(dir.to_string_lossy().into_owned());
    }
    let entry = c::Entry { command, args };
    let chosen: Vec<Client> = match client {
        ConnectClient::Auto => c::ALL
            .into_iter()
            .filter(|k| c::detected(*k, &home))
            .collect(),
        ConnectClient::Codex => vec![Client::Codex],
        ConnectClient::ClaudeCode => vec![Client::ClaudeCode],
        ConnectClient::ClaudeDesktop => vec![Client::ClaudeDesktop],
        ConnectClient::OpenCode => vec![Client::OpenCode],
        ConnectClient::OpenClaw => vec![Client::OpenClaw],
    };
    if chosen.is_empty() {
        println!(
            "No detecté Codex, Claude Code, Claude Desktop, OpenCode ni OpenClaw. Instala alguno o usa --client."
        );
        return true;
    }
    let mut ok = true;
    for k in chosen {
        let result = c::apply_client(k, &entry, &home, force, dry_run);
        match result {
            Ok(Outcome::Added) => println!(
                "{}: {}registrado",
                k.label(),
                if dry_run { "se " } else { "" }
            ),
            Ok(Outcome::Updated) => println!(
                "{}: {}actualizado",
                k.label(),
                if dry_run { "se " } else { "" }
            ),
            Ok(Outcome::Unchanged) => println!("{}: ya estaba configurado", k.label()),
            Ok(Outcome::Different) => println!(
                "{}: ya hay un `ferimenty` distinto; usa --force para reemplazarlo",
                k.label()
            ),
            Ok(Outcome::Manual) => {
                let (file, block) = c::manual_block(k, &entry, &home);
                println!(
                    "{}: no lo cambié porque no puedo editarlo sin riesgo. Agrega esto a mano en {}:\n{block}",
                    k.label(),
                    file.display()
                );
                ok = false;
            }
            Err(e) => {
                eprintln!("{}: {e}", k.label());
                ok = false;
            }
        }
    }
    if !dry_run {
        println!("Reinicia esas aplicaciones para que carguen el servidor MCP.");
    }
    ok
}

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

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ScriptModeArg {
    Fast,
    Thinking,
}

impl From<ScriptModeArg> for ScriptMode {
    fn from(mode: ScriptModeArg) -> Self {
        match mode {
            ScriptModeArg::Fast => Self::Fast,
            ScriptModeArg::Thinking => Self::Thinking,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum EffortArg {
    Low,
    Medium,
    High,
}

impl From<EffortArg> for ScriptEffort {
    fn from(effort: EffortArg) -> Self {
        match effort {
            EffortArg::Low => Self::Low,
            EffortArg::Medium => Self::Medium,
            EffortArg::High => Self::High,
        }
    }
}

impl From<EffortArg> for StoryDepth {
    fn from(depth: EffortArg) -> Self {
        match depth {
            EffortArg::Low => Self::Low,
            EffortArg::Medium => Self::Medium,
            EffortArg::High => Self::High,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum SceneAuthoringArg {
    Single,
    TwoStage,
}

impl From<SceneAuthoringArg> for SceneAuthoring {
    fn from(mode: SceneAuthoringArg) -> Self {
        match mode {
            SceneAuthoringArg::Single => Self::Single,
            SceneAuthoringArg::TwoStage => Self::TwoStage,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum RenderEngineArg {
    /// Imagen estática por escena; FFmpeg anima con zoom y desplazamiento (predeterminado).
    StaticPng,
    /// Escena HTML con línea de tiempo determinista capturada fotograma a fotograma.
    AnimatedHtml,
}

impl From<RenderEngineArg> for RenderEngine {
    fn from(engine: RenderEngineArg) -> Self {
        match engine {
            RenderEngineArg::StaticPng => Self::StaticPng,
            RenderEngineArg::AnimatedHtml => Self::AnimatedHtml,
        }
    }
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Arranca la API + front (N5).
    Serve {
        /// Perfil embebido (`fake`, `media`, `dev-mac`) o ruta a un TOML.
        #[arg(long, default_value = "fake")]
        profile: String,
        /// Carpeta de datos (por defecto se usa la del perfil).
        #[arg(long)]
        data_dir: Option<PathBuf>,
        /// Dirección y puerto (loopback salvo perfil explícito de contenedor).
        #[arg(long)]
        bind: Option<SocketAddr>,
        /// Directorio de archivos estáticos.
        #[arg(long, default_value = "front")]
        front_dir: PathBuf,
        /// Expone también MCP por HTTP streamable en loopback (N7).
        #[arg(long)]
        mcp_http: bool,
        /// Cadena de certificados PEM para servir HTTPS.
        #[arg(long, requires = "tls_key")]
        tls_cert: Option<PathBuf>,
        /// Clave privada PEM para servir HTTPS.
        #[arg(long, requires = "tls_cert")]
        tls_key: Option<PathBuf>,
    },
    /// Detecta tus IA instaladas (Codex, Claude Code, Claude Desktop, OpenCode, OpenClaw) y registra a Ferimenty como MCP.
    Connect {
        /// Cuál configurar: `auto` (las que detecte), o una en concreto.
        #[arg(long, value_enum, default_value = "auto")]
        client: ConnectClient,
        /// Perfil embebido (fake, media, media-voz, dev-mac) o ruta a un TOML.
        #[arg(long, default_value = "dev-mac")]
        profile: String,
        /// Carpeta de datos (por defecto, la del perfil).
        #[arg(long)]
        data_dir: Option<PathBuf>,
        /// Reemplaza una entrada `ferimenty` que ya exista y sea distinta.
        #[arg(long)]
        force: bool,
        /// Muestra qué haría sin escribir nada.
        #[arg(long)]
        dry_run: bool,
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
        /// Velocidad sobre el ritmo normal (1 a 1.3).
        #[arg(long, default_value_t = 1.0)]
        speed: f32,
        /// Duración objetivo en segundos (de 5 a 600).
        #[arg(long, default_value_t = 60)]
        seconds: u32,
        /// Cantidad EXACTA de imágenes (3 a 200); por defecto ~1 por cada 3 s.
        #[arg(long, conflicts_with_all = ["rhythm", "auto_scenes"])]
        nodes: Option<u32>,
        /// Una imagen cada tantos segundos (1,5 a 30); N = duración / segundos.
        #[arg(long, conflicts_with = "auto_scenes")]
        rhythm: Option<f32>,
        /// El segmentador decide la cantidad entre un mínimo y un máximo según la historia.
        #[arg(long)]
        auto_scenes: bool,
        /// Esfuerzo del guion: `low` (rápido, predeterminado), `medium` (razona antes de escribir) o
        /// `high` (más razonamiento y revisiones). Solo cambia el guion; las imágenes se generan igual.
        #[arg(long, value_enum)]
        effort: Option<EffortArg>,
        /// Profundidad de la historia dentro de la duración elegida.
        #[arg(long, value_enum)]
        story_depth: Option<EffortArg>,
        /// Alias heredado de `--effort`: `fast` = low, `thinking` = medium. Se ignora si hay `--effort`.
        #[arg(long, value_enum)]
        script_mode: Option<ScriptModeArg>,
        /// Autoría de escenas: una llamada por escena (`single`) o dirección y spec (`two-stage`).
        /// Sin la opción se usa el valor predeterminado de los proyectos nuevos.
        #[arg(long, value_enum)]
        scene_authoring: Option<SceneAuthoringArg>,
        /// Motor de render del video: `static-png` (predeterminado) o `animated-html` (movimiento
        /// real de entrada, héroe y cámara; cuesta cerca del doble de tiempo de render).
        #[arg(long, value_enum)]
        render_engine: Option<RenderEngineArg>,
        /// Aprueba el guion automáticamente aunque el score no alcance el umbral.
        #[arg(long)]
        force_approve: bool,
    },
    /// Comprueba el proveedor y los modelos de un perfil sin lanzar la generación.
    CheckLlm {
        #[arg(long, default_value = "dev-mac")]
        profile: String,
    },
    /// Imprime la versión del binario y del contrato.
    Version,
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> std::process::ExitCode {
    // ENT-1: límites de entrada; `FERIMENTY_LIMIT_*` solo puede bajarlos.
    ferimenty_domain::logic::input::install_limits(
        ferimenty_domain::logic::input::InputLimits::from_lookup(|k| std::env::var(k).ok()),
    );
    let cli = Cli::parse();
    match cli.command {
        Command::CheckLlm { profile } => {
            let result = match load_profile(&profile) {
                Ok(config) => ferimenty::compose::check_llm(&config).await,
                Err(error) => Err(error),
            };
            match result {
                Ok(()) => std::process::ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("Ferimenty · {error}");
                    std::process::ExitCode::FAILURE
                }
            }
        }

        Command::Version => {
            println!(
                "ferimenty {} (contract v{})",
                env!("CARGO_PKG_VERSION"),
                ferimenty_domain::CONTRACT_VERSION
            );
            std::process::ExitCode::SUCCESS
        }
        Command::Serve {
            profile,
            data_dir,
            bind,
            front_dir,
            mcp_http,
            tls_cert,
            tls_key,
        } => match serve::run(
            &profile,
            data_dir.as_deref(),
            &front_dir,
            bind,
            mcp_http,
            tls_cert.as_deref().zip(tls_key.as_deref()),
        )
        .await
        {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("ferimenty serve: {e}");
                std::process::ExitCode::FAILURE
            }
        },
        Command::Connect {
            client,
            profile,
            data_dir,
            force,
            dry_run,
        } => {
            if run_connect(client, &profile, data_dir, force, dry_run) {
                std::process::ExitCode::SUCCESS
            } else {
                std::process::ExitCode::FAILURE
            }
        }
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
            speed,
            nodes,
            rhythm,
            auto_scenes,
            effort,
            story_depth,
            script_mode,
            scene_authoring,
            render_engine,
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
                speed,
                force_approve,
                nodes,
                rhythm,
                auto_scenes,
                story_depth: story_depth.map(StoryDepth::from),
                script_mode: script_mode.map(Into::into),
                effort: effort.map(Into::into),
                scene_authoring: scene_authoring.map(Into::into),
                render_engine: render_engine.map(Into::into),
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
    fn run_parses_the_effort_and_the_legacy_script_mode() {
        for (args, expected_mode, expected_effort) in [
            (vec!["ferimenty", "run"], None, None),
            (
                vec!["ferimenty", "run", "--script-mode", "thinking"],
                Some(ScriptMode::Thinking),
                None,
            ),
            (
                vec!["ferimenty", "run", "--effort", "high"],
                None,
                Some(ScriptEffort::High),
            ),
            (
                vec![
                    "ferimenty",
                    "run",
                    "--effort",
                    "low",
                    "--script-mode",
                    "thinking",
                ],
                Some(ScriptMode::Thinking),
                Some(ScriptEffort::Low),
            ),
        ] {
            let Command::Run {
                script_mode,
                effort,
                ..
            } = Cli::try_parse_from(args).unwrap().command
            else {
                panic!("se esperaba el subcomando run");
            };
            assert_eq!(script_mode.map(ScriptMode::from), expected_mode);
            assert_eq!(effort.map(ScriptEffort::from), expected_effort);
        }
    }

    #[test]
    fn parses_subcommands() {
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
