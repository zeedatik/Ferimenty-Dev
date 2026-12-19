//! Instalación bajo demanda de la difusión local de fondos (Stable Diffusion 1.5, solo macOS con Apple
//! Silicon). Reutiliza el instalador de la voz: pesos con tamaño y SHA-256, `uv` con hash y un entorno
//! de Python aislado con dependencias fijadas por hash. Nada se instala fuera de `base`.
//! Fuente de verdad: `tools/difusion-local/sd15-manifest.json` y `requirements-mps.lock`
//! (se regeneran con `make_manifest.py` y `uv pip compile --generate-hashes`).

use crate::installer::{
    Paths, Progress, install_runtime_with, install_weights, runtime_ready_with, weights_ready,
};
use crate::manifest::Manifest;
use ferimenty_domain::FerimentyError;
use std::path::Path;
use std::sync::atomic::AtomicBool;

const MANIFEST_JSON: &str = include_str!("../../../tools/difusion-local/sd15-manifest.json");
const REQUIREMENTS_LOCK: &str = include_str!("../../../tools/difusion-local/requirements-mps.lock");

/// Lo que ocupa el entorno de Python con `torch` (aproximado; el resto son los pesos del manifiesto).
const RUNTIME_BYTES: u64 = 900 * 1024 * 1024;

/// ¿Este equipo puede ejecutar la difusión local? (Metal, solo Apple Silicon).
pub const fn supported() -> bool {
    cfg!(all(target_os = "macos", target_arch = "aarch64"))
}

pub fn manifest() -> Manifest {
    Manifest::parse(MANIFEST_JSON).expect("manifiesto de difusión embebido")
}

fn paths(base: &Path) -> Paths {
    // `base/venv` y `base/sd15`: el mismo diseño que deja `tools/difusion-local/preparar.sh`.
    Paths {
        models_dir: base.to_owned(),
        runtime_dir: base.to_owned(),
    }
}

/// Bytes que se descargan en total (pesos + entorno), para el espacio libre y la barra de progreso.
pub fn total_bytes() -> u64 {
    manifest().total_bytes() + RUNTIME_BYTES
}

/// Pesos y entorno instalados por la app (con sus marcas de verificación).
pub fn installed(base: &Path) -> bool {
    let (p, m) = (paths(base), manifest());
    weights_ready(&p, &m) && runtime_ready_with(&p, &m, REQUIREMENTS_LOCK)
}

/// Descarga y verifica los pesos y prepara el entorno aislado. Se puede reanudar.
pub async fn install(
    base: &Path,
    progress: &dyn Progress,
    cancel: &AtomicBool,
) -> Result<(), FerimentyError> {
    if !supported() {
        return Err(FerimentyError::ToolMissing(
            "La difusión local requiere un Mac con Apple Silicon".into(),
        ));
    }
    let (p, m) = (paths(base), manifest());
    tokio::fs::create_dir_all(base)
        .await
        .map_err(|e| FerimentyError::Internal(e.to_string()))?;
    if !weights_ready(&p, &m) {
        progress.set_phase("Descargando Stable Diffusion 1.5");
        install_weights(&p, &m, None, progress, cancel).await?;
    }
    if !runtime_ready_with(&p, &m, REQUIREMENTS_LOCK) {
        install_runtime_with(
            &p,
            &m,
            REQUIREMENTS_LOCK,
            "Preparando el entorno de difusión (Python aislado)",
            progress,
            cancel,
        )
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pinned_manifest_and_lock_are_complete() {
        let m = manifest();
        assert_eq!(m.model_id, "sd15");
        assert_eq!(m.files.len(), 15);
        assert!(m.total_bytes() > 2_500_000_000 && m.total_bytes() < 3_000_000_000);
        assert!(m.files.iter().all(|f| f.sha256.len() == 64 && f.size > 0));
        // Cada dependencia lleva al menos un hash y se instala sin resolver nada más.
        let pins = REQUIREMENTS_LOCK
            .lines()
            .filter(|l| l.contains("==") && !l.starts_with(' '))
            .count();
        let hashes = REQUIREMENTS_LOCK.matches("--hash=sha256:").count();
        assert!(pins >= 30 && hashes >= pins);
        assert!(REQUIREMENTS_LOCK.contains("torch==2.7.1"));
    }

    #[test]
    fn nothing_is_installed_in_an_empty_folder() {
        let d = tempfile::tempdir().unwrap();
        assert!(!installed(d.path()));
    }

    /// Descarga real (~3,7 GB): `FERIMENTY_E2E_DIFFUSION_DIR=/ruta/vacía cargo test -p
    /// ferimenty-adapter-tts-http --lib diffusion::tests::real_install -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore = "descarga ~3,7 GB"]
    async fn real_install() {
        struct Print;
        impl Progress for Print {
            fn add(&self, _: u64) {}
            fn set_file(&self, n: &str) {
                eprintln!("archivo: {n}");
            }
            fn set_phase(&self, p: &str) {
                eprintln!("fase: {p}");
            }
        }
        let base = std::path::PathBuf::from(
            std::env::var("FERIMENTY_E2E_DIFFUSION_DIR").expect("FERIMENTY_E2E_DIFFUSION_DIR"),
        );
        assert!(!installed(&base));
        install(&base, &Print, &AtomicBool::new(false))
            .await
            .unwrap();
        assert!(installed(&base));
        // Segunda pasada: no descarga nada y sigue válida.
        install(&base, &Print, &AtomicBool::new(false))
            .await
            .unwrap();
    }
}
