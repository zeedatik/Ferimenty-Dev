//! Test de arquitectura (docs/14 §1.2 regla 5): lee `cargo metadata` y falla ante cualquier arista
//! fuera de la tabla 1.1 o ante dependencias externas no permitidas. Propietario: slice A.
//!
//! Para añadir una arista o dependencia: proceso de cambio de contrato (docs/14 §4.4) y editar
//! las tablas `INTERNAL` / `EXTERNAL` de este archivo.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

/// Aristas internas permitidas (columna "Dependencias internas permitidas" de la tabla 1.1).
const INTERNAL: &[(&str, &[&str])] = &[
    ("ferimenty-domain", &[]),
    ("ferimenty-ports", &["domain"]),
    ("ferimenty-playbook", &["domain"]),
    ("ferimenty-scene", &["domain", "playbook"]),
    ("ferimenty-render-plan", &["domain"]),
    (
        "ferimenty-app",
        &["domain", "ports", "playbook", "scene", "render-plan"],
    ),
    (
        "ferimenty-testkit",
        &["domain", "ports", "playbook", "scene"],
    ),
    ("ferimenty-config", &[]),
    ("ferimenty-transport-tls", &[]),
    ("ferimenty-licensing", &[]),
    (
        "ferimenty-account",
        &["domain", "ports", "config", "licensing"],
    ),
    ("ferimenty-cloud-core", &["licensing"]),
    ("ferimenty-cloud-testkit", &["cloud-core", "licensing"]),
    (
        "ferimenty-cloud-adapter-http",
        &[
            "cloud-core",
            "cloud-testkit",
            "licensing",
            "account",
            "domain",
            "ports",
        ],
    ),
    (
        "ferimenty-cloud-adapter-stripe",
        &["cloud-core", "cloud-testkit"],
    ),
    (
        "ferimenty-cloud-adapter-mongo",
        &["cloud-core", "cloud-testkit"],
    ),
    (
        "ferimenty-cloud",
        &[
            "cloud-core",
            "cloud-adapter-http",
            "cloud-adapter-mongo",
            "cloud-adapter-stripe",
            "transport-tls",
            "licensing",
        ],
    ),
    ("ferimenty-adapter-sqlite", &["domain", "ports"]),
    ("ferimenty-adapter-fs", &["domain", "ports"]),
    ("ferimenty-adapter-llm-ollama", &["domain", "ports"]),
    ("ferimenty-adapter-llm-openai", &["domain", "ports"]),
    ("ferimenty-hw", &[]),
    ("ferimenty-adapter-capture-chromium", &["domain", "ports"]),
    (
        "ferimenty-adapter-ffmpeg",
        &["domain", "ports", "render-plan"],
    ),
    ("ferimenty-adapter-tts-say", &["domain", "ports"]),
    ("ferimenty-adapter-tts-http", &["domain", "ports"]),
    ("ferimenty-adapter-align-proportional", &["domain", "ports"]),
    ("ferimenty-adapter-http", &["domain", "ports"]),
    // `scene`: solo el catálogo de modelos 3D (`models_3d`), datos puros que el MCP ofrece a la IA.
    (
        "ferimenty-adapter-mcp",
        &["domain", "ports", "playbook", "scene"],
    ),
    (
        "ferimenty",
        &[
            "domain",
            "ports",
            "playbook",
            "scene",
            "render-plan",
            "app",
            "config",
            "account",
            "adapter-sqlite",
            "adapter-fs",
            "adapter-llm-ollama",
            "adapter-llm-openai",
            "hw",
            "adapter-capture-chromium",
            "adapter-ffmpeg",
            "adapter-tts-say",
            "adapter-tts-http",
            "adapter-align-proportional",
            "adapter-http",
            "transport-tls",
            "adapter-mcp",
            "testkit",
        ],
    ),
];

/// Externas permitidas por crate (columna "Externas permitidas" de la tabla 1.1).
const EXTERNAL: &[(&str, &[&str])] = &[
    (
        "ferimenty-domain",
        &[
            "serde",
            "serde_json",
            "thiserror",
            "chrono",
            "sha2",
            "hex",
            "regex",
            "unicode-normalization",
        ],
    ),
    (
        "ferimenty-ports",
        &[
            "async-trait",
            "chrono",
            "serde",
            "serde_json",
            "futures-core",
        ],
    ),
    (
        "ferimenty-playbook",
        &["include_dir", "quick-xml", "serde", "serde_json", "regex"],
    ),
    (
        "ferimenty-scene",
        &[
            "jsonschema",
            "quick-xml",
            "minijinja",
            "regex",
            "sha2",
            "serde_json",
            // Métricas y capas PNG internas. Decodificación acotada en memoria.
            "base64",
            "image",
        ],
    ),
    ("ferimenty-render-plan", &["serde_json"]),
    (
        "ferimenty-app",
        &[
            "tokio",
            "tokio-util",
            "async-trait",
            "tracing",
            "futures",
            "serde_json",
        ],
    ),
    (
        "ferimenty-testkit",
        &[
            "tokio",
            "async-trait",
            "image",
            "tempfile",
            "chrono",
            "serde_json",
            "sha2",
        ],
    ),
    ("ferimenty-config", &["serde", "toml", "thiserror"]),
    (
        "ferimenty-transport-tls",
        &["axum", "tokio", "tokio-rustls", "rcgen"],
    ),
    (
        "ferimenty-licensing",
        &[
            "serde",
            "serde_json",
            "thiserror",
            "sha2",
            "hex",
            "base64",
            "ed25519-dalek",
        ],
    ),
    (
        "ferimenty-account",
        &[
            "async-trait",
            "base64",
            "chrono",
            "ed25519-dalek",
            "getrandom",
            "hex",
            "reqwest",
            "serde",
            "serde_json",
            "sha2",
            "tokio",
        ],
    ),
    (
        "ferimenty-cloud-core",
        &[
            "serde",
            "serde_json",
            "thiserror",
            "async-trait",
            "sha2",
            "hex",
            "base64",
            "ed25519-dalek",
            "hmac",
            "argon2",
            "subtle",
            "tokio",
            "tracing",
        ],
    ),
    (
        "ferimenty-cloud-testkit",
        &[
            "async-trait",
            "serde_json",
            "tokio",
            "ed25519-dalek",
            "sha2",
            "hex",
        ],
    ),
    (
        "ferimenty-cloud-adapter-http",
        &[
            "axum",
            "serde",
            "serde_json",
            "tokio",
            "ed25519-dalek",
            "sha2",
        ],
    ),
    (
        "ferimenty-cloud-adapter-stripe",
        &[
            "reqwest",
            "serde",
            "serde_json",
            "async-trait",
            "tokio",
            "thiserror",
        ],
    ),
    (
        "ferimenty-cloud-adapter-mongo",
        &["mongodb", "serde_json", "async-trait", "futures", "tokio"],
    ),
    (
        "ferimenty-cloud",
        &[
            "reqwest",
            "rusqlite",
            "serde",
            "axum",
            "tokio",
            "tracing",
            "tracing-subscriber",
            "ed25519-dalek",
            "hex",
            "getrandom",
            "async-trait",
            "serde_json",
            "url",
        ],
    ),
    (
        "ferimenty-adapter-sqlite",
        &["rusqlite", "tokio", "serde_json", "async-trait"],
    ),
    ("ferimenty-adapter-fs", &["tokio", "sha2", "async-trait"]),
    (
        "ferimenty-adapter-llm-ollama",
        // `image` y `base64`: la revisión visual local reduce la captura a una miniatura y la envía a Ollama.
        &[
            "reqwest",
            "tokio",
            "serde_json",
            "futures",
            "async-trait",
            "image",
            "base64",
        ],
    ),
    (
        "ferimenty-adapter-llm-openai",
        &["reqwest", "tokio", "serde_json", "async-trait"],
    ),
    ("ferimenty-hw", &["serde_json"]),
    (
        "ferimenty-adapter-capture-chromium",
        &[
            "tokio",
            "image",
            "serde_json",
            "tempfile",
            "sha2",
            "async-trait",
            "url",
        ],
    ),
    (
        "ferimenty-adapter-ffmpeg",
        &["tokio", "serde_json", "async-trait"],
    ),
    (
        "ferimenty-adapter-tts-say",
        &["tokio", "tempfile", "async-trait"],
    ),
    (
        "ferimenty-adapter-tts-http",
        &[
            "reqwest",
            "tokio",
            "serde_json",
            "async-trait",
            "tempfile",
            "sha2",
        ],
    ),
    ("ferimenty-adapter-align-proportional", &["async-trait"]),
    (
        "ferimenty-adapter-http",
        &[
            "axum",
            "tower-http",
            "tokio",
            "tokio-stream",
            "serde",
            "serde_json",
            // Los fotogramas de la vista previa de movimiento viajan como JPEG en base64.
            "base64",
        ],
    ),
    (
        "ferimenty-adapter-mcp",
        &[
            "rmcp",
            "tokio",
            "serde",
            "serde_json",
            "axum",
            "jsonschema",
            "image",
            "hex",
            // `async-trait`: `LocalDiffusion` implementa el puerto `LocalIllustrator`.
            "async-trait",
            "base64",
            "getrandom",
            "subtle",
            "tempfile",
        ],
    ),
    (
        "ferimenty",
        &[
            "clap",
            "tokio",
            "tracing-subscriber",
            "chrono",
            "async-trait",
            "serde_json",
        ],
    ),
];

/// Crates que pueden depender de `ferimenty-testkit` SOLO como dev-dependency (suites de conformidad,
/// docs/14 §5.1; contrato v2). Las dependencias normales siguen la tabla `INTERNAL` sin excepciones.
fn may_dev_depend_on_testkit(krate: &str) -> bool {
    krate.starts_with("ferimenty-adapter-")
        || matches!(
            krate,
            "ferimenty-scene" | "ferimenty-render-plan" | "ferimenty-playbook" | "ferimenty-app"
        )
}

/// Externas extra permitidas SOLO como dev-dependencies de cualquier crate (docs/14 §5.1).
const DEV_EXTRA: &[&str] = &[
    "proptest",
    "insta",
    "toml",
    "wiremock",
    "tower",
    "tempfile",
    "tokio",
    "serde_json",
    "futures",
    "jsonschema",
    "image",
    "async-trait",
    "serde",
];

/// Excepción SOLO de desarrollo y SOLO para `ferimenty`: sus pruebas comprueban que la API HTTP y el servidor
/// MCP guardan lo mismo sobre la app compuesta (tests/scene3d.rs), y para llamarlos en proceso hacen falta los
/// tipos de `axum` y de `rmcp`. No vale como dependencia normal ni para otro crate.
const DEV_EXTRA_FERIMENTY: &[&str] = &["axum", "rmcp"];

/// Reglas 1.2.1: el dominio y los crates puros no pueden arrastrar estas dependencias, ni siquiera
/// transitivas.
const PURE_CRATES: &[&str] = &[
    "ferimenty-domain",
    "ferimenty-scene",
    "ferimenty-render-plan",
    "ferimenty-playbook",
    "ferimenty-licensing",
];
const FORBIDDEN_TRANSITIVE: &[&str] = &[
    "tokio",
    "reqwest",
    "rusqlite",
    "hyper",
    "mio",
    "async-std",
    "openssl",
    "native-tls",
];

struct Pkg {
    name: String,
    /// (nombre, kind) con kind = None (normal) | "dev" | "build"
    deps: Vec<(String, Option<String>)>,
}

fn metadata() -> &'static (Vec<Pkg>, Value) {
    static META: std::sync::LazyLock<(Vec<Pkg>, Value)> = std::sync::LazyLock::new(load_metadata);
    &META
}

fn load_metadata() -> (Vec<Pkg>, Value) {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let root = std::path::Path::new(&manifest).join("../..");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--locked"])
        .current_dir(root)
        .output()
        .expect("cargo metadata");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let meta: Value = serde_json::from_slice(&out.stdout).unwrap();
    let members: BTreeSet<String> = meta["workspace_members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap().to_string())
        .collect();
    let pkgs = meta["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| members.contains(p["id"].as_str().unwrap()))
        .map(|p| Pkg {
            name: p["name"].as_str().unwrap().to_string(),
            deps: p["dependencies"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| {
                    (
                        d["name"].as_str().unwrap().to_string(),
                        d["kind"].as_str().map(String::from),
                    )
                })
                .collect(),
        })
        .collect();
    (pkgs, meta)
}

fn table(
    t: &[(&'static str, &'static [&'static str])],
) -> BTreeMap<&'static str, &'static [&'static str]> {
    t.iter().copied().collect()
}

#[test]
fn workspace_has_exactly_the_documented_crates() {
    let (pkgs, _) = metadata();
    let found: BTreeSet<_> = pkgs.iter().map(|p| p.name.as_str()).collect();
    let expected: BTreeSet<_> = INTERNAL.iter().map(|(n, _)| *n).collect();
    assert_eq!(found, expected, "el workspace no coincide con docs/14 §1");
}

#[test]
fn internal_edges_follow_table_1_1() {
    let (pkgs, _) = metadata();
    let allowed = table(INTERNAL);
    let mut violations = Vec::new();
    for p in pkgs {
        let ok = allowed[p.name.as_str()];
        for (dep, kind) in &p.deps {
            let dev_testkit = kind.as_deref() == Some("dev")
                && dep == "ferimenty-testkit"
                && may_dev_depend_on_testkit(&p.name);
            if let Some(short) = dep.strip_prefix("ferimenty-")
                && !ok.contains(&short)
                && !dev_testkit
            {
                violations.push(format!("{} -> {} (no permitida)", p.name, dep));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "aristas prohibidas:\n{}",
        violations.join("\n")
    );
}

#[test]
fn external_dependencies_follow_table_1_1() {
    let (pkgs, _) = metadata();
    let allowed = table(EXTERNAL);
    let mut violations = Vec::new();
    for p in pkgs {
        let ok = allowed[p.name.as_str()];
        for (dep, kind) in &p.deps {
            if dep.starts_with("ferimenty") {
                continue;
            }
            let dev = kind.as_deref() == Some("dev");
            let dev_extra = DEV_EXTRA.contains(&dep.as_str())
                || (p.name == "ferimenty" && DEV_EXTRA_FERIMENTY.contains(&dep.as_str()));
            if !ok.contains(&dep.as_str()) && !(dev && dev_extra) {
                violations.push(format!(
                    "{} -> {dep} (externa no permitida; ver docs/14 §1.1 y §4.4)",
                    p.name
                ));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "externas prohibidas:\n{}",
        violations.join("\n")
    );
}

#[test]
fn adapters_never_depend_on_app_or_other_adapters() {
    let (pkgs, _) = metadata();
    for p in pkgs
        .iter()
        .filter(|p| p.name.starts_with("ferimenty-adapter-"))
    {
        for (dep, _) in &p.deps {
            assert!(
                dep != "ferimenty-app" && !dep.starts_with("ferimenty-adapter-"),
                "{} no puede depender de {dep}",
                p.name
            );
        }
    }
    let app = pkgs.iter().find(|p| p.name == "ferimenty-app").unwrap();
    assert!(
        app.deps
            .iter()
            .all(|(d, _)| !d.starts_with("ferimenty-adapter-")),
        "app no conoce adaptadores"
    );
}

/// `cargo tree`-equivalente: cierre transitivo de dependencias NORMALES (no dev) de los crates puros.
#[test]
fn pure_crates_have_no_io_runtime_transitively() {
    let (_, meta) = metadata();
    let nodes: BTreeMap<String, &Value> = meta["resolve"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| (n["id"].as_str().unwrap().to_string(), n))
        .collect();
    let name_of: BTreeMap<String, String> = meta["packages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["id"].as_str().unwrap().to_string(),
                p["name"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let id_of = |name: &str| {
        name_of
            .iter()
            .find(|(_, n)| n.as_str() == name)
            .map(|(i, _)| i.clone())
            .unwrap()
    };

    for pure in PURE_CRATES {
        let mut seen = BTreeSet::new();
        let mut stack = vec![id_of(pure)];
        while let Some(id) = stack.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            for d in nodes[&id]["deps"].as_array().unwrap() {
                let normal = d["dep_kinds"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|k| k["kind"].is_null());
                if normal {
                    stack.push(d["pkg"].as_str().unwrap().to_string());
                }
            }
        }
        for id in &seen {
            let n = &name_of[id];
            assert!(
                !FORBIDDEN_TRANSITIVE.contains(&n.as_str()),
                "{pure} arrastra la dependencia prohibida `{n}` (regla 1.2.1)"
            );
        }
    }
}
