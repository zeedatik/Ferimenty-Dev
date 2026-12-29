//! Cuánto tarda de verdad cada video: trabajos de la app y llamadas MCP, por proyecto.

use ferimenty_domain::{Job, JobStatus, ProjectId};
use ferimenty_ports::ArtifactStore;
use serde_json::{Map, Value, json};
use std::time::{SystemTime, UNIX_EPOCH};

const FILE: &str = "metricas-mcp.json";

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

async fn read(artifacts: &dyn ArtifactStore, id: &ProjectId) -> Value {
    let Ok(path) = artifacts.resolve(id, FILE).await else {
        return Value::Null;
    };
    tokio::fs::read(path)
        .await
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Suma una llamada. Un fallo al guardar no afecta a la herramienta.
pub(crate) async fn count(artifacts: &dyn ArtifactStore, id: &ProjectId, tool: &str) {
    let mut log = read(artifacts, id).await;
    if !log.is_object() {
        log = json!({"desde":now(),"llamadas":0,"por_herramienta":{}});
    }
    log["llamadas"] = json!(log["llamadas"].as_u64().unwrap_or(0) + 1);
    log["por_herramienta"][tool] = json!(log["por_herramienta"][tool].as_u64().unwrap_or(0) + 1);
    let _ = artifacts
        .put_bytes(id, FILE, log.to_string().as_bytes())
        .await;
}

/// Resumen corto: llamadas y segundos de trabajo por etapa (los trabajos terminados con éxito o no).
pub(crate) async fn summary(artifacts: &dyn ArtifactStore, id: &ProjectId, jobs: &[Job]) -> Value {
    let log = read(artifacts, id).await;
    let mut stages = Map::new();
    let mut busy = 0.;
    for job in jobs {
        let (Some(start), Some(end)) = (job.iniciado_en, job.terminado_en) else {
            continue;
        };
        let seconds = (end - start).num_milliseconds().max(0) as f64 / 1000.;
        busy += seconds;
        let mut name = job
            .stage
            .and_then(|s| serde_json::to_value(s).ok())
            .and_then(|s| s.as_str().map(str::to_owned))
            .unwrap_or_else(|| "todo".into());
        if job.status != JobStatus::Succeeded {
            name.push_str("_fallido");
        }
        let total = stages.get(&name).and_then(Value::as_f64).unwrap_or(0.) + seconds;
        stages.insert(name, json!((total * 10.).round() / 10.));
    }
    let since = log["desde"].as_u64().map(|t| now().saturating_sub(t) / 60);
    json!({
        "llamadas_mcp": log["llamadas"].as_u64().unwrap_or(0),
        "segundos_por_etapa": stages,
        "segundos_de_trabajo": (busy * 10.).round() / 10.,
        "minutos_desde_la_primera_llamada": since,
    })
}
