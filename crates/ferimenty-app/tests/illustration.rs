//! Ilustración con una IA externa: qué escenas le tocan según el modo, las marcas con su motivo, la entrega de un
//! dibujo (saneado y recapturado) y la lectura de las imágenes de referencia del estilo propio.
//! El LLM, la voz y la captura son simulados: aquí se prueba la lógica de la app, no ningún modelo.

mod common;

use common::{Opts, advance_to, create_req, harness};
use ferimenty_domain::{
    AiMode, BeatId, MarkReason, PipelineState, ProjectId, ResolvedBy, StyleReference, StyleRequest,
    ValidationIssue,
};
use ferimenty_ports::{ArtifactStore, IllustrationService, ProjectRepository, ProjectService};

const GOOD_SVG: &str = r##"<g><ellipse cx="50" cy="55" rx="30" ry="22" fill="var(--tok-amarillo)"/><circle cx="40" cy="50" r="4" fill="var(--tok-ink)"/></g>"##;

async fn ready_project(mode: AiMode) -> (common::Harness, ProjectId) {
    let h = harness(Opts::default());
    let mut request = create_req(4);
    request.ajustes.ia.mode = mode;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    (h, id)
}

fn beat_ids(project: &ferimenty_domain::Project) -> Vec<BeatId> {
    project.beats.iter().map(|b| b.id.clone()).collect()
}

#[tokio::test]
async fn hybrid_only_asks_for_marked_scenes_and_a_person_can_mark_more() {
    let (h, id) = ready_project(AiMode::Hibrido).await;
    let project = h.app.get(&id).await.unwrap();
    let beats = beat_ids(&project);
    // Con escenas sin defectos no hay nada que mejorar.
    assert!(
        h.app
            .illustration_tasks(&id)
            .await
            .unwrap()
            .tasks
            .is_empty()
    );
    // La persona marca dos escenas: quedan como manuales y son las tareas, en el orden de la línea de tiempo.
    let marks = h
        .app
        .set_manual_marks(&id, vec![beats[2].clone(), beats[0].clone()])
        .await
        .unwrap();
    assert_eq!(marks.len(), 2);
    assert!(
        marks
            .iter()
            .all(|m| m.reason == MarkReason::Manual && !m.auto)
    );
    let tasks = h.app.illustration_tasks(&id).await.unwrap();
    assert_eq!(tasks.mode, AiMode::Hibrido);
    assert_eq!(
        tasks
            .tasks
            .iter()
            .map(|t| (t.beat_id.as_str(), t.order))
            .collect::<Vec<_>>(),
        [(beats[0].as_str(), 1), (beats[2].as_str(), 3)]
    );
    assert!(
        tasks
            .tasks
            .iter()
            .all(|t| t.ready && t.reason == Some(MarkReason::Manual) && t.auto == Some(false))
    );
    assert!(!tasks.tasks[0].narration.is_empty());
    // Pedir las tareas no modifica el proyecto; las marcas quedan guardadas en los ajustes.
    assert_eq!(h.app.get(&id).await.unwrap().ajustes.ia.marks, marks);
    // Un beat que no existe se rechaza y no cambia nada.
    let err = h
        .app
        .set_manual_marks(&id, vec![BeatId::new("b99")])
        .await
        .unwrap_err();
    assert!(
        matches!(err, ferimenty_domain::FerimentyError::NotFound(_)),
        "{err:?}"
    );
    assert_eq!(h.app.get(&id).await.unwrap().ajustes.ia.marks, marks);
    // Quitar todas las marcas manuales deja la lista vacía.
    assert!(
        h.app
            .set_manual_marks(&id, vec![])
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn paid_ai_modes_ask_for_every_scene_with_the_style_and_the_rules() {
    for mode in [AiMode::Optimizado, AiMode::Detallado] {
        let (h, id) = ready_project(mode).await;
        let mut project = h.app.get(&id).await.unwrap();
        project.ajustes.ia.style = Some(StyleRequest {
            description: Some("acuarela suave".into()),
            references: vec![],
        });
        h.repo.save(&project, project.version).await.unwrap();
        let tasks = h.app.illustration_tasks(&id).await.unwrap();
        assert_eq!(tasks.mode, mode);
        assert_eq!(
            tasks.tasks.len(),
            project.beats.len(),
            "{mode:?}: ilustra todo"
        );
        assert!(
            tasks
                .tasks
                .iter()
                .all(|t| t.reason.is_none() && t.auto.is_none())
        );
        assert_eq!(
            tasks.style.as_ref().unwrap().description.as_deref(),
            Some("acuarela suave")
        );
        let rules = &tasks.rules;
        assert_eq!(rules.viewbox, "0 0 100 100");
        assert!(
            rules.allowed_elements.iter().any(|e| e == "path")
                && !rules.allowed_elements.iter().any(|e| e == "script")
        );
        assert!(!rules.palette.is_empty() && rules.max_bytes > 1000 && rules.max_nodes > 0);
        assert_eq!((tasks.width, tasks.height), project.ajustes.estilo.size());
    }
}

#[tokio::test]
async fn a_scene_with_a_defect_is_marked_automatically_with_its_reason_and_clears_once_fixed() {
    let (h, id) = ready_project(AiMode::Hibrido).await;
    let mut project = h.app.get(&id).await.unwrap();
    let beat = project.beats[1].id.clone();
    // La guardia del sujeto dejó un aviso en esa escena.
    let report = project.beats[1]
        .escena
        .as_mut()
        .unwrap()
        .informe
        .get_or_insert_with(Default::default);
    report.warnings.push(ValidationIssue {
        code: "subject_missing".into(),
        path: "/resolution".into(),
        message: "falta el sujeto".into(),
        hint: None,
        fix: None,
    });
    h.repo.save(&project, project.version).await.unwrap();
    let marks = h.app.refresh_marks(&id).await.unwrap();
    assert_eq!(marks.len(), 1);
    assert_eq!(
        (marks[0].beat_id.as_str(), marks[0].reason, marks[0].auto),
        (beat.as_str(), MarkReason::SubjectMissing, true)
    );
    let tasks = h.app.illustration_tasks(&id).await.unwrap();
    assert_eq!(tasks.tasks.len(), 1);
    assert_eq!(
        (tasks.tasks[0].reason, tasks.tasks[0].auto),
        (Some(MarkReason::SubjectMissing), Some(true))
    );
    // La IA externa entrega su dibujo: la escena se arregla y deja de estar marcada.
    let report = h
        .app
        .submit_illustration(&id, &beat, GOOD_SVG.into(), None)
        .await
        .unwrap();
    assert!(report.ok, "{:?}", report.validation);
    assert!(
        h.app
            .illustration_tasks(&id)
            .await
            .unwrap()
            .tasks
            .is_empty()
    );
    assert!(h.app.get(&id).await.unwrap().ajustes.ia.marks.is_empty());
    assert!(
        h.app.refresh_marks(&id).await.unwrap().is_empty(),
        "calcular otra vez no la vuelve a marcar"
    );
}

#[tokio::test]
async fn a_delivered_drawing_becomes_the_hero_and_is_captured_again() {
    let (h, id) = ready_project(AiMode::Optimizado).await;
    let before = h.app.get(&id).await.unwrap();
    let beat = before.beats[0].id.clone();
    let old_hash = before.beats[0].escena.as_ref().unwrap().spec_hash.clone();
    let old_png = before.beats[0]
        .escena
        .as_ref()
        .unwrap()
        .png
        .clone()
        .unwrap()
        .ruta;
    let report = h
        .app
        .submit_illustration(&id, &beat, GOOD_SVG.into(), Some(before.version))
        .await
        .unwrap();
    assert!(report.ok, "{:?}", report.validation);
    assert!(report.png.is_some());
    let after = h.app.get(&id).await.unwrap();
    let scene = after.beats[0].escena.as_ref().unwrap();
    assert_ne!(scene.spec_hash, old_hash);
    assert_ne!(
        scene.png.as_ref().unwrap().ruta,
        old_png,
        "se capturó de nuevo"
    );
    assert_eq!(scene.spec.hero, "props.0");
    assert_eq!(scene.spec.props.len(), 1);
    assert!(scene.spec.cast.is_empty());
    assert!(
        scene
            .spec
            .fragment
            .as_ref()
            .unwrap()
            .svg
            .contains("ellipse")
    );
    assert_eq!(
        scene.spec.resolution.as_ref().unwrap().resolved_by,
        ResolvedBy::Free
    );
    // La escena anterior no se pierde: queda en el historial.
    assert!(!scene.historial.is_empty());
    // Con una versión vieja se rechaza (concurrencia optimista).
    let stale = h
        .app
        .submit_illustration(&id, &beat, GOOD_SVG.into(), Some(before.version))
        .await
        .unwrap_err();
    assert!(
        matches!(stale, ferimenty_domain::FerimentyError::Conflict { .. }),
        "{stale:?}"
    );
}

#[tokio::test]
async fn a_hostile_or_oversized_drawing_is_rejected_and_changes_nothing() {
    let (h, id) = ready_project(AiMode::Optimizado).await;
    let before = h.app.get(&id).await.unwrap();
    let beat = before.beats[0].id.clone();
    let big = format!(
        "<g>{}</g>",
        r#"<rect x="1" y="1" width="2" height="2" fill="var(--tok-ink)"/>"#.repeat(400)
    );
    for (label, svg) in [
        ("script", "<g><script>alert(1)</script></g>".to_owned()),
        (
            "foreignObject",
            "<g><foreignObject><div/></foreignObject></g>".to_owned(),
        ),
        (
            "imagen externa",
            r#"<g><image href="http://x.test/a.png"/></g>"#.to_owned(),
        ),
        (
            "evento",
            r#"<g><rect x="1" y="1" width="9" height="9" onclick="x()"/></g>"#.to_owned(),
        ),
        (
            "javascript",
            r#"<g><use href="javascript:alert(1)"/></g>"#.to_owned(),
        ),
        ("demasiado grande", big),
    ] {
        let report = h
            .app
            .submit_illustration(&id, &beat, svg, None)
            .await
            .unwrap();
        assert!(
            !report.ok && !report.validation.errors.is_empty(),
            "{label}"
        );
    }
    let after = h.app.get(&id).await.unwrap();
    assert_eq!(after.version, before.version, "nada se guardó");
    assert_eq!(after.beats[0].escena, before.beats[0].escena);
    let missing = h
        .app
        .submit_illustration(&id, &BeatId::new("b99"), GOOD_SVG.into(), None)
        .await
        .unwrap_err();
    assert!(matches!(
        missing,
        ferimenty_domain::FerimentyError::NotFound(_)
    ));
}

#[tokio::test]
async fn style_references_are_readable_by_id_and_nothing_else_is() {
    let (h, id) = ready_project(AiMode::Optimizado).await;
    let png = [b"\x89PNG\r\n\x1a\n".to_vec(), vec![7u8; 40]].concat();
    let ref_id = "0123456789abcdef0123456789abcdef";
    h.artifacts
        .put_bytes(&id, &format!("estilo/{ref_id}.png"), &png)
        .await
        .unwrap();
    let mut project = h.app.get(&id).await.unwrap();
    project.ajustes.ia.style = Some(StyleRequest {
        description: None,
        references: vec![StyleReference {
            id: ref_id.into(),
            mime: "image/png".into(),
            bytes: png.len() as u32,
            sha256: "a".repeat(64),
            name: "mia.png".into(),
        }],
    });
    h.repo.save(&project, project.version).await.unwrap();
    let (mime, bytes) = h.app.style_reference(&id, ref_id).await.unwrap();
    assert_eq!((mime.as_str(), bytes), ("image/png", png));
    for bad in [
        "../../etc/passwd",
        "no-es-hex",
        "ffffffffffffffffffffffffffffffff",
        "",
    ] {
        assert!(
            matches!(
                h.app.style_reference(&id, bad).await,
                Err(ferimenty_domain::FerimentyError::NotFound(_))
            ),
            "{bad}"
        );
    }
}

#[tokio::test]
async fn illustration_work_is_refused_for_unknown_projects_and_scenes_that_do_not_exist_yet() {
    let h = harness(Opts::default());
    assert!(matches!(
        h.app.illustration_tasks(&ProjectId::new("no-existe")).await,
        Err(ferimenty_domain::FerimentyError::NotFound(_))
    ));
    let id = h.app.create(create_req(4)).await.unwrap().id;
    // Sin escenas todavía: la tarea existiría solo si hubiera beats; entregar un dibujo no tiene dónde ponerse.
    let err = h
        .app
        .submit_illustration(&id, &BeatId::new("b01"), GOOD_SVG.into(), None)
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            ferimenty_domain::FerimentyError::NotFound(_)
                | ferimenty_domain::FerimentyError::Validation(_)
        ),
        "{err:?}"
    );
}
