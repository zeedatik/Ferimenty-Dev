//! `ProjectService`.

use crate::core::App;
use crate::stages::scenes::tokens_for;
use crate::stages::{image_budget_issue, issue, validation};
use async_trait::async_trait;
use ferimenty_domain::logic::effort::apply_policy_on_create;
use ferimenty_domain::logic::validate::validate_settings;
use ferimenty_domain::{
    FerimentyError, PipelineState, PipelineStatus, Project, ProjectId, ProjectSummary, Script,
};
use ferimenty_ports::{CreateProject, ProjectPatch, ProjectService};

fn check(p: &Project) -> Result<(), FerimentyError> {
    if p.nombre.trim().is_empty() {
        return Err(validation(vec![issue(
            "empty",
            "/nombre",
            "el nombre no puede estar vacío",
            None,
        )]));
    }
    if p.prompt_inicial.trim().is_empty() {
        return Err(validation(vec![issue(
            "empty",
            "/prompt_inicial",
            "la idea inicial no puede estar vacía",
            None,
        )]));
    }
    let report = validate_settings(&p.ajustes, p.duracion_objetivo_seg);
    if !report.ok {
        return Err(FerimentyError::Validation(report));
    }
    tokens_for(&p.ajustes.estilo)?;
    Ok(())
}

#[async_trait]
impl ProjectService for App {
    async fn create(&self, req: CreateProject) -> Result<ProjectSummary, FerimentyError> {
        let inner = &self.inner;
        let now = inner.d.clock.now();
        let mut req = req;
        apply_policy_on_create(&mut req.ajustes);
        let p = Project {
            id: ProjectId::new(inner.d.ids.new_id()),
            nombre: req.nombre.trim().to_string(),
            prompt_inicial: req.prompt_inicial.trim().to_string(),
            duracion_objetivo_seg: req.duracion_objetivo_seg,
            estado: PipelineState::Borrador,
            version: 1,
            ajustes: req.ajustes,
            guion: Script::default(),
            personajes: Vec::new(),
            beats: Vec::new(),
            siguiente_beat: 1,
            creado_en: now,
            actualizado_en: now,
        };
        check(&p)?;
        inner.d.repo.create(&p).await?;
        Ok(ProjectSummary {
            id: p.id,
            nombre: p.nombre,
            estado: p.estado,
            actualizado_en: p.actualizado_en,
        })
    }

    async fn list(&self) -> Result<Vec<ProjectSummary>, FerimentyError> {
        self.inner.d.repo.list().await
    }

    async fn get(&self, id: &ProjectId) -> Result<Project, FerimentyError> {
        self.inner.load(id).await
    }

    async fn update(
        &self,
        id: &ProjectId,
        patch: ProjectPatch,
        expected_version: Option<u64>,
    ) -> Result<Project, FerimentyError> {
        let inner = &self.inner;
        inner.ensure_idle(id)?;
        let mut p = inner.load(id).await?;
        if let Some(e) = expected_version
            && e != p.version
        {
            return Err(FerimentyError::Conflict {
                expected: e,
                actual: p.version,
            });
        }
        if let Some(n) = patch.nombre {
            p.nombre = n.trim().to_string();
        }
        if let Some(x) = patch.prompt_inicial {
            p.prompt_inicial = x.trim().to_string();
        }
        if let Some(d) = patch.duracion_objetivo_seg {
            p.duracion_objetivo_seg = d;
        }
        if let Some(a) = patch.ajustes {
            if a.nodos_objetivo < p.ajustes.nodos_objetivo
                && (a.nodos_objetivo as usize) < p.planned_image_count()
            {
                return Err(validation(vec![image_budget_issue(a.nodos_objetivo)]));
            }
            p.ajustes = a;
            p.ajustes.sync_legacy_mode();
        }
        check(&p)?;
        inner.save(&mut p).await?;
        Ok(p)
    }

    async fn delete(&self, id: &ProjectId) -> Result<(), FerimentyError> {
        let inner = &self.inner;
        inner.ensure_idle(id)?;
        inner.d.repo.delete(id).await?;
        inner.d.artifacts.remove_project(id).await
    }

    async fn status(&self, id: &ProjectId) -> Result<PipelineStatus, FerimentyError> {
        self.build_status(id).await
    }
}
