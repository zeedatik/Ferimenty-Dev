//! «Conexiones locales»: análisis del equipo con una recomendación de modelo y sondeo de los servidores
//! de modelos más comunes en esta máquina. Solo lectura; no carga ningún modelo ni guarda nada.

use crate::problem::Problem;
use axum::Json;
use ferimenty_domain::FerimentyError;
use ferimenty_hw::{Backend, GIB, Hardware, NativeProbe, detect, recommend};
use serde_json::{Value, json};

fn gib(bytes: u64) -> f64 {
    ((bytes as f64 / GIB as f64) * 10.0).round() / 10.0
}

fn backend_name(backend: &Backend) -> &'static str {
    match backend {
        Backend::Metal => "metal",
        Backend::Nvidia => "nvidia",
        Backend::Amd => "amd",
        Backend::Display => "integrada_o_sin_verificar",
    }
}

/// Resumen para personas: sin identificadores del equipo más allá de los nombres de CPU y GPU.
pub fn report(hw: &Hardware) -> Value {
    let rec = recommend(hw);
    json!({
        "sistema": hw.os,
        "cpu": hw.cpu,
        "nucleos": hw.physical_cores,
        "ram_gib": hw.ram_bytes.map(gib),
        "ram_libre_gib": hw.available_ram_bytes.map(gib),
        "gpus": hw.gpus.iter().map(|g| json!({
            "nombre": g.name,
            "tipo": backend_name(&g.backend),
            "memoria_gib": g.usable_bytes.or(g.total_bytes).map(gib),
        })).collect::<Vec<_>>(),
        "recomendacion": rec.map(|r| json!({
            "modelo": r.model,
            "contexto": r.num_ctx,
            "usa_gpu": r.gpu.is_some(),
            "aviso": if r.gpu.is_none() {
                Some("Sin tarjeta gráfica utilizable: la generación en procesador puede ser lenta.")
            } else {
                None
            },
        })),
    })
}

/// `GET /equipo`
pub async fn hardware() -> Result<Json<Value>, Problem> {
    let hw = tokio::task::spawn_blocking(|| detect(std::env::consts::OS, &NativeProbe))
        .await
        .map_err(|_| {
            Problem::from(FerimentyError::Internal(
                "no se pudo analizar el equipo".into(),
            ))
        })?;
    Ok(Json(report(&hw)))
}

/// `GET /conexiones/sondeo`: servidores con la API de OpenAI que responden en esta máquina.
pub async fn probe() -> Json<Value> {
    let found =
        ferimenty_adapter_llm_openai::probe(ferimenty_adapter_llm_openai::candidates("127.0.0.1"))
            .await;
    Json(json!({
        "servidores": found.iter().map(|f| json!({
            "nombre": f.name,
            "url": f.base_url,
            "modelos": f.models,
        })).collect::<Vec<_>>(),
    }))
}
