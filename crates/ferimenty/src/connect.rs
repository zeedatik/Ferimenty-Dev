//! `ferimenty connect`: detecta las IA instaladas (Codex, Claude Code, Claude Desktop) y deja
//! registrado a Ferimenty como servidor MCP por stdio, sin que la persona edite archivos.
//! Cada cambio hace copia de seguridad y es idempotente; con `dry_run` no escribe nada.

use std::path::{Path, PathBuf};

pub const SERVER_NAME: &str = "ferimenty";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Client {
    Codex,
    ClaudeCode,
    ClaudeDesktop,
}

pub const ALL: [Client; 3] = [Client::Codex, Client::ClaudeCode, Client::ClaudeDesktop];

impl Client {
    pub fn label(self) -> &'static str {
        match self {
            Client::Codex => "Codex",
            Client::ClaudeCode => "Claude Code",
            Client::ClaudeDesktop => "Claude Desktop",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    pub command: String,
    pub args: Vec<String>,
}

#[derive(PartialEq, Eq, Debug)]
pub enum Outcome {
    Added,
    Updated,
    Unchanged,
    /// Ya había una entrada distinta y no se pidió `--force`.
    Different,
}

pub fn config_path(client: Client, home: &Path) -> PathBuf {
    match client {
        Client::Codex => home.join(".codex").join("config.toml"),
        Client::ClaudeCode => home.join(".claude.json"),
        Client::ClaudeDesktop => {
            let base = if cfg!(target_os = "macos") {
                home.join("Library/Application Support")
            } else if cfg!(windows) {
                home.join("AppData/Roaming")
            } else {
                home.join(".config")
            };
            base.join("Claude").join("claude_desktop_config.json")
        }
    }
}

/// ¿Está esa IA instalada o usada en esta máquina?
pub fn detected(client: Client, home: &Path) -> bool {
    let path = config_path(client, home);
    match client {
        Client::ClaudeCode => path.is_file(),
        _ => path.parent().is_some_and(Path::is_dir),
    }
}

fn q(s: &str) -> String {
    serde_json::to_string(s).expect("cadena")
}

pub fn toml_block(entry: &Entry) -> String {
    let args: Vec<String> = entry.args.iter().map(|a| format!("  {},", q(a))).collect();
    format!(
        "[mcp_servers.{SERVER_NAME}]\ncommand = {}\nargs = [\n{}\n]\n",
        q(&entry.command),
        args.join("\n")
    )
}

/// Compara bloques TOML sin depender de saltos de línea, espacios ni coma final.
fn squash(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .replace(",]", "]")
}

fn backup(path: &Path) -> std::io::Result<()> {
    if path.is_file() {
        let bak = path.with_file_name(format!(
            "{}.bak-ferimenty",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("config")
        ));
        if !bak.exists() {
            std::fs::copy(path, bak)?;
        }
    }
    Ok(())
}

/// Codex: añade o reemplaza `[mcp_servers.ferimenty]` en `~/.codex/config.toml` sin tocar el resto.
pub fn apply_codex(
    path: &Path,
    entry: &Entry,
    force: bool,
    dry_run: bool,
) -> Result<Outcome, String> {
    let text = if path.is_file() {
        std::fs::read_to_string(path)
            .map_err(|e| format!("no se pudo leer {}: {e}", path.display()))?
    } else {
        String::new()
    };
    let block = toml_block(entry);
    let header = format!("[mcp_servers.{SERVER_NAME}]");
    let lines: Vec<&str> = text.lines().collect();
    let (outcome, new_text) = match lines.iter().position(|l| l.trim() == header) {
        None => {
            let mut t = text.clone();
            if !t.is_empty() && !t.ends_with('\n') {
                t.push('\n');
            }
            if !t.is_empty() {
                t.push('\n');
            }
            t.push_str(&block);
            (Outcome::Added, t)
        }
        Some(start) => {
            let end = lines[start + 1..]
                .iter()
                .position(|l| l.trim_start().starts_with('['))
                .map_or(lines.len(), |p| start + 1 + p);
            let current = lines[start..end].join("\n");
            if squash(&current) == squash(&block) {
                return Ok(Outcome::Unchanged);
            }
            if !force {
                return Ok(Outcome::Different);
            }
            let mut out: Vec<String> = lines[..start].iter().map(|s| (*s).to_owned()).collect();
            out.extend(block.trim_end().lines().map(str::to_owned));
            if end < lines.len() {
                out.push(String::new());
            }
            out.extend(lines[end..].iter().map(|s| (*s).to_owned()));
            (Outcome::Updated, out.join("\n") + "\n")
        }
    };
    if !dry_run {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        backup(path).map_err(|e| format!("no se pudo hacer la copia de seguridad: {e}"))?;
        std::fs::write(path, new_text)
            .map_err(|e| format!("no se pudo escribir {}: {e}", path.display()))?;
    }
    Ok(outcome)
}

/// Claude Desktop: `mcpServers.ferimenty` en su JSON.
pub fn apply_json(
    path: &Path,
    entry: &Entry,
    force: bool,
    dry_run: bool,
) -> Result<Outcome, String> {
    let mut root: serde_json::Value = if path.is_file() {
        let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        if raw.trim().is_empty() {
            serde_json::json!({})
        } else {
            serde_json::from_str(&raw)
                .map_err(|e| format!("{} no es JSON válido ({e}); no lo toqué", path.display()))?
        }
    } else {
        serde_json::json!({})
    };
    let wanted = serde_json::json!({ "command": entry.command, "args": entry.args });
    let servers = root
        .as_object_mut()
        .ok_or("el archivo no es un objeto JSON")?
        .entry("mcpServers")
        .or_insert_with(|| serde_json::json!({}));
    let servers = servers
        .as_object_mut()
        .ok_or("`mcpServers` no es un objeto")?;
    let outcome = match servers.get(SERVER_NAME) {
        Some(v) if *v == wanted => return Ok(Outcome::Unchanged),
        Some(_) if !force => return Ok(Outcome::Different),
        Some(_) => Outcome::Updated,
        None => Outcome::Added,
    };
    servers.insert(SERVER_NAME.into(), wanted);
    if !dry_run {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        backup(path).map_err(|e| format!("no se pudo hacer la copia de seguridad: {e}"))?;
        let text = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())? + "\n";
        std::fs::write(path, text).map_err(|e| e.to_string())?;
    }
    Ok(outcome)
}

/// Registra a Ferimenty en un cliente (lo usan `ferimenty connect` y el primer arranque).
pub fn apply_client(
    client: Client,
    entry: &Entry,
    home: &Path,
    force: bool,
    dry_run: bool,
) -> Result<Outcome, String> {
    let outcome = apply_registration(client, entry, home, force, dry_run);
    // Con la conexión hecha, la IA también recibe las skills de Ferimenty (sin pisar las que sean de la persona).
    if !dry_run && outcome.is_ok() {
        let _ = install_skills(client, home);
    }
    outcome
}

fn apply_registration(
    client: Client,
    entry: &Entry,
    home: &Path,
    force: bool,
    dry_run: bool,
) -> Result<Outcome, String> {
    match client {
        Client::Codex => apply_codex(&config_path(client, home), entry, force, dry_run),
        Client::ClaudeDesktop => apply_json(&config_path(client, home), entry, force, dry_run),
        Client::ClaudeCode => {
            let claude = claude_bin(home);
            let list = std::process::Command::new(&claude)
                .args(["mcp", "get", SERVER_NAME])
                .output();
            let exists = list.as_ref().is_ok_and(|o| o.status.success());
            if exists && !force {
                Ok(Outcome::Unchanged)
            } else if dry_run {
                println!(
                    "  (simulación) claude {}",
                    claude_code_args(entry).join(" ")
                );
                Ok(Outcome::Added)
            } else {
                if exists {
                    let _ = std::process::Command::new(&claude)
                        .args(["mcp", "remove", "--scope", "user", SERVER_NAME])
                        .status();
                }
                match std::process::Command::new(&claude)
                    .args(claude_code_args(entry))
                    .status()
                {
                    Ok(s) if s.success() => Ok(Outcome::Added),
                    Ok(s) => Err(format!("`claude mcp add` terminó con {s}")),
                    Err(e) => Err(format!("no pude ejecutar `claude`: {e}")),
                }
            }
        }
    }
}

/// Skills de Ferimenty para la IA de la persona (Claude Code y Codex leen `SKILL.md`). Marcadas con un comentario
/// para poder actualizarlas sin tocar las que la persona haya escrito con el mismo nombre.
pub const SKILLS: [(&str, &str); 9] = [
    (
        "ferimenty-video",
        include_str!("../assets/skills/ferimenty-video/SKILL.md"),
    ),
    (
        "ferimenty-gancho-viral",
        include_str!("../assets/skills/ferimenty-gancho-viral/SKILL.md"),
    ),
    (
        "ferimenty-movimiento-2d",
        include_str!("../assets/skills/ferimenty-movimiento-2d/SKILL.md"),
    ),
    (
        "ferimenty-guion-visual",
        include_str!("../assets/skills/ferimenty-guion-visual/SKILL.md"),
    ),
    (
        "ferimenty-hechos-reales",
        include_str!("../assets/skills/ferimenty-hechos-reales/SKILL.md"),
    ),
    (
        "ferimenty-rostros",
        include_str!("../assets/skills/ferimenty-rostros/SKILL.md"),
    ),
    (
        "ferimenty-direccion-visual",
        include_str!("../assets/skills/ferimenty-direccion-visual/SKILL.md"),
    ),
    (
        "ferimenty-cuerpos",
        include_str!("../assets/skills/ferimenty-cuerpos/SKILL.md"),
    ),
    (
        "ferimenty-cine",
        include_str!("../assets/skills/ferimenty-cine/SKILL.md"),
    ),
];
const SKILL_MARK: &str = "<!-- ferimenty-skill";

/// Carpeta de skills del cliente; Claude Desktop no lee skills de una carpeta.
pub fn skills_dir(client: Client, home: &Path) -> Option<PathBuf> {
    match client {
        Client::Codex => Some(home.join(".codex").join("skills")),
        Client::ClaudeCode => Some(home.join(".claude").join("skills")),
        Client::ClaudeDesktop => None,
    }
}

/// Instala o actualiza las skills de Ferimenty; devuelve cuántas escribió. Una skill con ese nombre que no lleva
/// nuestra marca es de la persona y no se toca.
pub fn install_skills(client: Client, home: &Path) -> Result<usize, String> {
    let Some(dir) = skills_dir(client, home) else {
        return Ok(0);
    };
    let mut written = 0;
    for (name, content) in SKILLS {
        let file = dir.join(name).join("SKILL.md");
        if let Ok(existing) = std::fs::read_to_string(&file)
            && (existing == content || !existing.contains(SKILL_MARK))
        {
            continue;
        }
        std::fs::create_dir_all(file.parent().expect("carpeta de la skill"))
            .map_err(|e| format!("no se pudo crear {}: {e}", file.display()))?;
        std::fs::write(&file, content)
            .map_err(|e| format!("no se pudo escribir {}: {e}", file.display()))?;
        written += 1;
    }
    Ok(written)
}

/// Una app abierta desde Finder no hereda el PATH de la terminal: se buscan los lugares habituales de `claude`.
pub fn claude_bin(home: &Path) -> PathBuf {
    [
        home.join(".local/bin/claude"),
        PathBuf::from("/opt/homebrew/bin/claude"),
        PathBuf::from("/usr/local/bin/claude"),
        home.join(".claude/local/claude"),
    ]
    .into_iter()
    .find(|p| p.is_file())
    .unwrap_or_else(|| PathBuf::from("claude"))
}

/// Argumentos de `claude mcp add` (Claude Code guarda su estado vivo en `~/.claude.json`: no se edita a mano).
pub fn claude_code_args(entry: &Entry) -> Vec<String> {
    let mut v: Vec<String> = [
        "mcp",
        "add",
        "--scope",
        "user",
        SERVER_NAME,
        "--",
        &entry.command,
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    v.extend(entry.args.iter().cloned());
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> Entry {
        Entry {
            command: "/bin/ferimenty".into(),
            args: vec![
                "mcp-stdio".into(),
                "--profile".into(),
                "C:\\p\\x.toml".into(),
            ],
        }
    }

    #[test]
    fn codex_is_added_once_keeps_the_rest_and_only_changes_with_force() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".codex/config.toml");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            "model = \"x\"\n\n[mcp_servers.otro]\ncommand = \"a\"\n",
        )
        .unwrap();
        assert_eq!(
            apply_codex(&path, &entry(), false, true).unwrap(),
            Outcome::Added
        );
        assert!(
            !std::fs::read_to_string(&path)
                .unwrap()
                .contains("ferimenty"),
            "dry run no escribe"
        );
        assert_eq!(
            apply_codex(&path, &entry(), false, false).unwrap(),
            Outcome::Added
        );
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("model = \"x\"") && text.contains("[mcp_servers.otro]"));
        let parsed: toml::Value = toml::from_str(&text).unwrap();
        assert_eq!(
            parsed["mcp_servers"]["ferimenty"]["args"][2].as_str(),
            Some("C:\\p\\x.toml")
        );
        assert!(path.with_file_name("config.toml.bak-ferimenty").is_file());
        assert_eq!(
            apply_codex(&path, &entry(), false, false).unwrap(),
            Outcome::Unchanged
        );
        let other = Entry {
            command: "/otra".into(),
            ..entry()
        };
        assert_eq!(
            apply_codex(&path, &other, false, false).unwrap(),
            Outcome::Different
        );
        assert_eq!(
            apply_codex(&path, &other, true, false).unwrap(),
            Outcome::Updated
        );
        let text = std::fs::read_to_string(&path).unwrap();
        let parsed: toml::Value = toml::from_str(&text).unwrap();
        assert_eq!(
            parsed["mcp_servers"]["ferimenty"]["command"].as_str(),
            Some("/otra")
        );
        assert_eq!(parsed["mcp_servers"]["otro"]["command"].as_str(), Some("a"));
        assert_eq!(text.matches("[mcp_servers.ferimenty]").count(), 1);
    }

    #[test]
    fn json_clients_keep_other_servers_and_refuse_invalid_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c.json");
        std::fs::write(&path, r#"{"theme":"x","mcpServers":{"a":{"command":"b"}}}"#).unwrap();
        assert_eq!(
            apply_json(&path, &entry(), false, false).unwrap(),
            Outcome::Added
        );
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["theme"], "x");
        assert_eq!(v["mcpServers"]["a"]["command"], "b");
        assert_eq!(v["mcpServers"]["ferimenty"]["args"][0], "mcp-stdio");
        assert_eq!(
            apply_json(&path, &entry(), false, false).unwrap(),
            Outcome::Unchanged
        );
        std::fs::write(&path, "{ roto").unwrap();
        assert!(apply_json(&path, &entry(), true, false).is_err());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "{ roto",
            "no se toca un archivo inválido"
        );
    }

    #[test]
    fn detects_only_installed_clients() {
        let dir = tempfile::tempdir().unwrap();
        assert!(ALL.iter().all(|c| !detected(*c, dir.path())));
        std::fs::create_dir_all(dir.path().join(".codex")).unwrap();
        assert!(detected(Client::Codex, dir.path()) && !detected(Client::ClaudeCode, dir.path()));
        std::fs::write(dir.path().join(".claude.json"), "{}").unwrap();
        assert!(detected(Client::ClaudeCode, dir.path()));
    }

    #[test]
    fn connecting_also_installs_the_skills_without_touching_the_persons_own() {
        let home = tempfile::tempdir().unwrap();
        let entry = Entry {
            command: "/bin/ferimenty".into(),
            args: vec!["mcp-stdio".into()],
        };
        // Una skill de la persona con el mismo nombre (sin nuestra marca) se respeta.
        let own = home
            .path()
            .join(".codex/skills/ferimenty-gancho-viral/SKILL.md");
        std::fs::create_dir_all(own.parent().unwrap()).unwrap();
        std::fs::write(&own, "mía").unwrap();
        apply_client(Client::Codex, &entry, home.path(), false, false).unwrap();
        for (name, _) in SKILLS {
            assert!(
                home.path().join(".codex/skills").join(name).exists(),
                "{name}"
            );
        }
        assert_eq!(std::fs::read_to_string(&own).unwrap(), "mía");
        // Otra pasada no reescribe nada; con una versión vieja marcada, sí actualiza.
        assert_eq!(install_skills(Client::Codex, home.path()).unwrap(), 0);
        let video = home.path().join(".codex/skills/ferimenty-video/SKILL.md");
        std::fs::write(&video, "<!-- ferimenty-skill v0 -->\nvieja").unwrap();
        assert_eq!(install_skills(Client::Codex, home.path()).unwrap(), 1);
        assert!(
            std::fs::read_to_string(&video)
                .unwrap()
                .contains("Hacer un video con Ferimenty")
        );
        // Simulación y Claude Desktop no instalan nada.
        assert_eq!(
            install_skills(Client::ClaudeDesktop, home.path()).unwrap(),
            0
        );
        let dry = tempfile::tempdir().unwrap();
        apply_client(Client::Codex, &entry, dry.path(), false, true).unwrap();
        assert!(!dry.path().join(".codex/skills").exists());
    }
}
