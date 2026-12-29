//! Implementa `LocalEnvironment` con la detección del equipo (`ferimenty-hw`) y el sondeo de servidores de
//! modelos (`ferimenty-adapter-llm-openai`). Vive aquí, en la raíz de composición, porque un adaptador no puede
//! depender de otro.

use async_trait::async_trait;
use ferimenty_domain::FerimentyError;
use ferimenty_hw::{Backend, GIB, Hardware, NativeProbe, detect, recommend};
use ferimenty_ports::LocalEnvironment;
use serde_json::{Value, json};

pub struct HostEnvironment;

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
pub fn hardware_report(hw: &Hardware) -> Value {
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

#[async_trait]
impl LocalEnvironment for HostEnvironment {
    async fn hardware(&self) -> Result<Value, FerimentyError> {
        let hw = tokio::task::spawn_blocking(|| detect(std::env::consts::OS, &NativeProbe))
            .await
            .map_err(|_| FerimentyError::Internal("no se pudo analizar el equipo".into()))?;
        Ok(hardware_report(&hw))
    }

    async fn reveal_folder(&self, path: &std::path::Path) -> bool {
        if tokio::fs::create_dir_all(path).await.is_err() {
            return false;
        }
        let program = match std::env::consts::OS {
            "macos" => "open",
            "windows" => "explorer",
            _ => "xdg-open",
        };
        tokio::process::Command::new(program)
            .arg(path)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .await
            // `explorer` devuelve 1 aunque abra la carpeta.
            .is_ok_and(|s| s.success() || program == "explorer")
    }

    async fn probe_servers(&self) -> Value {
        let found = ferimenty_adapter_llm_openai::probe(ferimenty_adapter_llm_openai::candidates(
            "127.0.0.1",
        ))
        .await;
        json!({
            "servidores": found.iter().map(|f| json!({
                "nombre": f.name,
                "url": f.base_url,
                "modelos": f.models,
            })).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferimenty_hw::Gpu;

    #[test]
    fn the_report_only_carries_what_the_screen_needs() {
        let hw = Hardware {
            os: "macos".into(),
            cpu: Some("Apple M2".into()),
            physical_cores: Some(8),
            logical_cpus: Some(8),
            ram_bytes: Some(8 * GIB),
            available_ram_bytes: Some(2 * GIB),
            gpus: vec![Gpu {
                name: "Apple M2".into(),
                backend: Backend::Metal,
                driver: Some("no se muestra".into()),
                total_bytes: None,
                usable_bytes: Some(6 * GIB),
            }],
        };
        let report = hardware_report(&hw);
        for key in report.as_object().unwrap().keys() {
            assert!(
                [
                    "sistema",
                    "cpu",
                    "nucleos",
                    "ram_gib",
                    "ram_libre_gib",
                    "gpus",
                    "recomendacion"
                ]
                .contains(&key.as_str()),
                "{key}"
            );
        }
        assert_eq!(report["ram_gib"], 8.0);
        assert_eq!(report["gpus"][0]["tipo"], "metal");
        assert!(
            !report.to_string().contains("no se muestra"),
            "el controlador no sale"
        );
        assert_eq!(report["recomendacion"]["usa_gpu"], true);
        // Sin tarjeta utilizable se avisa de que será lento.
        let cpu_only = Hardware { gpus: vec![], ..hw };
        assert!(hardware_report(&cpu_only)["recomendacion"]["aviso"].is_string());
        // Sin memoria conocida no se inventa un modelo.
        assert!(hardware_report(&Hardware::default())["recomendacion"].is_null());
    }
}
