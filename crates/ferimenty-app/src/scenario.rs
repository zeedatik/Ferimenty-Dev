//! Escenario de aceptación reutilizable (N3): `crear -> run_all(force_approve) -> ENSAMBLADO`.
//! Lo ejecutan las pruebas de `app` con los `Memory*` y la raíz de composición/tests de integración
//! con SQLite + FS reales (donde se pueden conocer los adaptadores).

use crate::App;
use ferimenty_domain::{FerimentyError, PipelineState, ProjectId};
use ferimenty_ports::{CreateProject, PipelineService, ProjectService};

/// Crea un proyecto (8 nodos), lanza `run_all(force_approve)`, espera y devuelve su id.
pub async fn create_and_run_all(app: &App) -> Result<ProjectId, FerimentyError> {
    let mut req = CreateProject {
        nombre: "Escenario N3".into(),
        prompt_inicial: "Una idea sobre hábitos pequeños que cambian la vida".into(),
        duracion_objetivo_seg: 30.0,
        ajustes: Default::default(),
    };
    req.ajustes.nodos_objetivo = 8;
    let sum = app.create(req).await?;
    let job = app.run_all(&sum.id, true).await?;
    let done = app.wait_job(&job).await?;
    if done.error.is_some() {
        return Err(FerimentyError::Internal(format!("{:?}", done.error)));
    }
    let p = app.get(&sum.id).await?;
    if p.estado != PipelineState::Ensamblado {
        return Err(FerimentyError::Internal(format!(
            "estado final {:?}",
            p.estado
        )));
    }
    Ok(sum.id)
}
