//! Listado de modelos y sondeo de servidores locales conocidos.

use super::{client, external, root};
use ferimenty_domain::FerimentyError;
use std::time::Duration;

/// Servidores locales habituales y su puerto por defecto. `8080` lo usan llama.cpp y LocalAI.
pub const KNOWN_SERVERS: &[(&str, u16)] = &[
    ("Ollama", 11434),
    ("LM Studio", 1234),
    ("llama.cpp o LocalAI", 8080),
    ("Jan", 1337),
    ("vLLM", 8000),
    ("KoboldCpp", 5001),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub base_url: String,
    pub models: Vec<String>,
}

/// Ids de `GET /v1/models`.
pub async fn list_models(
    base_url: &str,
    api_key: Option<&str>,
) -> Result<Vec<String>, FerimentyError> {
    let base = root(base_url);
    let mut request = client()?
        .get(format!("{base}/v1/models"))
        .timeout(Duration::from_secs(5));
    if let Some(key) = api_key {
        request = request.bearer_auth(key);
    }
    let response = request.send().await.map_err(|e| {
        external(
            format!("no se pudo conectar a {base}: {}", e.without_url()),
            true,
        )
    })?;
    if !response.status().is_success() {
        return Err(external(
            format!("HTTP {} al listar modelos", response.status().as_u16()),
            false,
        ));
    }
    let body: serde_json::Value = response.json().await.map_err(|_| {
        external(
            "la lista de modelos no tiene el formato esperado".into(),
            false,
        )
    })?;
    let models = body["data"]
        .as_array()
        .ok_or_else(|| {
            external(
                "la lista de modelos no tiene el formato esperado".into(),
                false,
            )
        })?
        .iter()
        .filter_map(|m| m["id"].as_str().map(str::to_owned))
        .collect();
    Ok(models)
}

/// Prueba cada candidato `(nombre, base_url)` en paralelo y devuelve los que responden con una lista
/// válida, en el orden recibido. Para el sondeo habitual: `candidates(host)`.
pub async fn probe(candidates: Vec<(String, String)>) -> Vec<Found> {
    let tasks: Vec<_> = candidates
        .into_iter()
        .map(|(name, base_url)| {
            tokio::spawn(async move {
                list_models(&base_url, None).await.ok().map(|models| Found {
                    name,
                    base_url,
                    models,
                })
            })
        })
        .collect();
    let mut found = Vec::new();
    for task in tasks {
        if let Ok(Some(item)) = task.await {
            found.push(item);
        }
    }
    found
}

/// Candidatos de `KNOWN_SERVERS` en `host` (normalmente `127.0.0.1`).
pub fn candidates(host: &str) -> Vec<(String, String)> {
    KNOWN_SERVERS
        .iter()
        .map(|(name, port)| ((*name).to_owned(), format!("http://{host}:{port}")))
        .collect()
}
