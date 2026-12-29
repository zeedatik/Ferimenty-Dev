//! `ProjectService`.

use crate::core::App;
use crate::stages::scenes::tokens_for;
use crate::stages::{image_budget_issue, issue, validation};
use async_trait::async_trait;
use ferimenty_domain::logic::density;
use ferimenty_domain::logic::effort::apply_policy_on_create;
use ferimenty_domain::logic::input::{self, TextKind};
use ferimenty_domain::logic::timeline::BRIEF_BELOW_SEG;
use ferimenty_domain::logic::validate::validate_settings;
use ferimenty_domain::{
    FerimentyError, PipelineState, PipelineStatus, Project, ProjectId, ProjectSettings,
    ProjectSummary, SceneDensity, Script,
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
        // ENT-1: límites, normalización y rechazo de control/bidi antes de construir nada.
        let (l, mut issues) = (input::limits(), Vec::new());
        req.nombre = input::clean_into(
            &mut issues,
            "/nombre",
            &req.nombre,
            TextKind::Line,
            l.project_name_chars,
            true,
        )
        .text;
        req.prompt_inicial = input::clean_into(
            &mut issues,
            "/prompt_inicial",
            &req.prompt_inicial,
            TextKind::Block,
            l.idea_chars,
            true,
        )
        .text;
        input::clean_settings(&mut req.ajustes, None, &mut issues);
        if !issues.is_empty() {
            return Err(validation(issues));
        }
        // La referencia es voluntaria. El servidor construye la copia a partir del original.
        req.ajustes.ia.visual_cast.clear();
        if let Some(source) = req.ajustes.ia.cast_from_project.as_ref() {
            if source.as_str().is_empty()
                || source.as_str().len() > 100
                || !source
                    .as_str()
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            {
                return Err(validation(vec![issue(
                    "invalid_source",
                    "/ajustes/ia/cast_from_project",
                    "Proyecto de origen inválido.",
                    None,
                )]));
            }
            let previous = inner.load(source).await?;
            req.ajustes.ia.visual_cast = crate::stages::scene_look::snapshot(
                &previous,
                &tokens_for(&previous.ajustes.estilo)?,
            );
            if req.ajustes.ia.visual_cast.is_empty() {
                return Err(validation(vec![issue(
                    "empty_cast",
                    "/ajustes/ia/cast_from_project",
                    "El proyecto elegido aún no tiene personajes con nombre.",
                    Some("Elige otro reparto o crea el proyecto sin referencia."),
                )]));
            }
        }
        apply_policy_on_create(&mut req.ajustes);
        // Un proyecto nuevo siempre lleva el ritmo actual.
        req.ajustes.ritmo_video.get_or_insert(1.0);
        // Video breve sin cantidad elegida: las 20 imágenes predeterminadas no caben.
        if req.duracion_objetivo_seg < BRIEF_BELOW_SEG
            && req.ajustes.densidad.is_none()
            && req.ajustes.nodos_objetivo == ProjectSettings::default().nodos_objetivo
        {
            req.ajustes.nodos_objetivo = density::brief_default_nodes(req.duracion_objetivo_seg);
            // Nadie eligió una cantidad: las tomas salen de las frases del guion.
            req.ajustes.densidad = Some(SceneDensity::Automatico);
        }
        // Contrato v15: un proyecto nuevo sin modo pide la cantidad EXACTA que indica `nodos_objetivo`.
        req.ajustes.densidad.get_or_insert(SceneDensity::Cantidad);
        density::sync_nodes(&mut req.ajustes, req.duracion_objetivo_seg);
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
        // ENT-1: solo se validan los campos que cambian; un proyecto guardado antes del límite
        // sigue pudiendo editarse en lo demás.
        let (l, mut issues) = (input::limits(), Vec::new());
        let mut patch = patch;
        if let Some(n) = patch.nombre.take().filter(|n| *n != p.nombre) {
            patch.nombre = Some(
                input::clean_into(
                    &mut issues,
                    "/nombre",
                    &n,
                    TextKind::Line,
                    l.project_name_chars,
                    true,
                )
                .text,
            );
        }
        if let Some(x) = patch
            .prompt_inicial
            .take()
            .filter(|x| *x != p.prompt_inicial)
        {
            patch.prompt_inicial = Some(
                input::clean_into(
                    &mut issues,
                    "/prompt_inicial",
                    &x,
                    TextKind::Block,
                    l.idea_chars,
                    true,
                )
                .text,
            );
        }
        if let Some(a) = patch.ajustes.as_mut() {
            a.ia.cast_from_project
                .clone_from(&p.ajustes.ia.cast_from_project);
            a.ia.visual_cast.clone_from(&p.ajustes.ia.visual_cast);
            for (changed, path, label) in [
                (
                    a.estilo.preset != p.ajustes.estilo.preset,
                    "/ajustes/estilo/preset",
                    "El estilo visual",
                ),
                (
                    a.estilo.acento != p.ajustes.estilo.acento,
                    "/ajustes/estilo/acento",
                    "El acento del estilo",
                ),
                (
                    a.voz != p.ajustes.voz,
                    "/ajustes/voz",
                    "La voz de narración",
                ),
                (
                    a.tonos_guion != p.ajustes.tonos_guion,
                    "/ajustes/tonos_guion",
                    "El tono del guion",
                ),
            ] {
                if changed {
                    issues.push(issue(
                        "project_setting_locked",
                        path,
                        format!("{label} queda fijo desde que se crea el proyecto."),
                        None,
                    ));
                }
            }
            input::clean_settings(a, Some(&p.ajustes), &mut issues);
        }
        if !issues.is_empty() {
            return Err(validation(issues));
        }
        if let Some(n) = patch.nombre {
            p.nombre = n;
        }
        if let Some(x) = patch.prompt_inicial {
            p.prompt_inicial = x;
        }
        let patch_duration = patch.duracion_objetivo_seg.is_some();
        if let Some(d) = patch.duracion_objetivo_seg {
            p.duracion_objetivo_seg = d;
        }
        if let Some(mut a) = patch.ajustes {
            // Un cliente que no conoce el campo no cambia el ritmo guardado.
            a.ritmo_video = a.ritmo_video.or(p.ajustes.ritmo_video);
            a.animacion = a.animacion.or(p.ajustes.animacion);
            density::sync_nodes(&mut a, p.duracion_objetivo_seg);
            if a.nodos_objetivo < p.ajustes.nodos_objetivo
                && (a.nodos_objetivo as usize) < p.planned_image_count()
            {
                return Err(validation(vec![image_budget_issue(a.nodos_objetivo)]));
            }
            p.ajustes = a;
            p.ajustes.sync_legacy_mode();
        } else if patch_duration {
            density::sync_nodes(&mut p.ajustes, p.duracion_objetivo_seg);
        }
        check(&p)?;
        inner.save(&mut p).await?;
        Ok(p)
    }

    async fn delete(&self, id: &ProjectId) -> Result<(), FerimentyError> {
        let inner = &self.inner;
        crate::core::valid_project_id(id)?;
        inner.ensure_idle(id)?;
        inner.d.repo.delete(id).await?;
        inner.d.artifacts.remove_project(id).await
    }

    async fn status(&self, id: &ProjectId) -> Result<PipelineStatus, FerimentyError> {
        self.build_status(id).await
    }
}
