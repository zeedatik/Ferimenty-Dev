//! Ilustración con una IA externa: qué escenas le tocan según el modo, las marcas con su motivo, la entrega de un
//! dibujo (saneado y recapturado) y la lectura de las imágenes de referencia del estilo propio.
//! El LLM, la voz y la captura son simulados: aquí se prueba la lógica de la app, no ningún modelo.

mod common;

use common::{Opts, advance_to, create_req, harness};
use ferimenty_domain::{
    AiMode, BeatId, MarkReason, PipelineState, ProjectId, ResolvedBy, StyleReference, StyleRequest,
    ValidationIssue,
};
use ferimenty_ports::{
    ArtifactStore, IllustrationService, PipelineService, ProjectRepository, ProjectService,
    SceneEditService,
};

const GOOD_SVG: &str = r##"<g><ellipse cx="50" cy="55" rx="30" ry="22" fill="var(--tok-amarillo)"/><circle cx="40" cy="50" r="4" fill="var(--tok-ink)"/></g>"##;

async fn ready_project(mode: AiMode) -> (common::Harness, ProjectId) {
    ready_with_options(mode, Opts::default()).await
}

async fn ready_with_options(mode: AiMode, opts: Opts) -> (common::Harness, ProjectId) {
    let h = harness(opts);
    let mut request = create_req(4);
    request.ajustes.ia.mode = mode;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    // La investigación es obligatoria antes de planear o dibujar (aquí, un tema inventado: sin fuentes reales).
    h.app
        .submit_story_memory(
            &id,
            serde_json::json!({
                "research": {"real_subject": false},
                "protagonist": {"name": "Ana", "appearance": "pelo corto negro, abrigo rojo"},
            }),
        )
        .await
        .unwrap();
    (h, id)
}

/// Planea todas las escenas con variedad: `submit_scene_art` lo exige antes de aceptar un dibujo.
async fn plan_all(h: &common::Harness, id: &ProjectId) {
    use ferimenty_domain::logic::art_plan::{
        PlanBody, PlanCharacter, PlanMotion, PlanShot, SceneBrief,
    };
    let project = h.app.get(id).await.unwrap();
    let shots = [
        PlanShot::Wide,
        PlanShot::Medium,
        PlanShot::FullBody,
        PlanShot::Detail,
        PlanShot::LowAngle,
    ];
    let briefs: Vec<SceneBrief> = project
        .beats
        .iter()
        .enumerate()
        .map(|(i, b)| SceneBrief {
            scene_id: b.id.scene_id().to_string(),
            what_happens: format!(
                "La heroína cruza corriendo el patio número {i} mientras llueve fuerte"
            ),
            place: format!("patio número {i}"),
            shot: shots[i % shots.len()],
            characters: vec![PlanCharacter {
                who: "Ana".into(),
                pose: format!("corre hacia la cámara con el abrigo al viento en el patio {i}"),
                body: PlanBody::Full,
                expression: "pánico".into(),
            }],
            objects: vec!["charcos y una verja oxidada".into()],
            motion: vec![
                PlanMotion {
                    piece: "ana".into(),
                    action: format!("entra corriendo por la izquierda en la escena {i}"),
                },
                PlanMotion {
                    piece: "lluvia".into(),
                    action: format!("cae sin parar sobre el patio {i}"),
                },
            ],
            mood_and_light: "tensión, luz fría de tormenta".into(),
            different_from_previous: "cambia el plano y el lugar por completo".into(),
            metaphor: None,
            key_moment: None,
            before_after: false,
        })
        .collect();
    let report = h.app.plan_scene_visuals(id, briefs).await.unwrap();
    assert!(report.ready, "{report:?}");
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

#[tokio::test]
async fn a_full_scene_drawing_replaces_the_template_art_and_is_captured() {
    let (h, id) = ready_project(AiMode::Detallado).await;
    plan_all(&h, &id).await;
    let before = h.app.get(&id).await.unwrap();
    let beat = before.beats[0].id.clone();
    let (w, hh) = before.ajustes.estilo.size();
    let filler = r##"<circle cx="10" cy="10" r="5" fill="#fff"/>"##.repeat(30);
    let svg = format!(
        r##"<svg viewBox="0 0 {w} {hh}"><rect width="{w}" height="{hh}" fill="#1e2026"/><g id="sol"><circle cx="{}" cy="{}" r="{}" fill="#ffd23f"/>{filler}</g></svg>"##,
        w / 2,
        hh / 2,
        hh / 4
    );
    let report = h
        .app
        .submit_scene_art(&id, &beat, svg.clone(), None, None)
        .await
        .unwrap();
    assert!(report.ok, "{:?}", report.validation);
    let after = h.app.get(&id).await.unwrap();
    let scene = after.beats[0].escena.as_ref().unwrap();
    let art = scene.spec.art.as_ref().expect("la escena guarda el dibujo");
    assert!(
        art.svg.contains("k-art"),
        "los grupos de primer nivel se animan"
    );
    assert!(scene.png.is_some());
    // Un lienzo con otra proporción se rechaza diciendo cuál es la buena.
    let wrong = format!(r#"<svg viewBox="0 0 {hh} {w}"><g/></svg>"#);
    let bad = h
        .app
        .submit_scene_art(&id, &beat, wrong, None, None)
        .await
        .unwrap();
    assert!(!bad.ok);
    assert_eq!(bad.validation.errors[0].code, "art_rejected");
    // Sin spec previa tampoco se frena: parte de una spec mínima del beat.
    let last = before.beats.last().unwrap().id.clone();
    let mut p = h.app.get(&id).await.unwrap();
    let i = p.beats.len() - 1;
    p.beats[i].escena = None;
    h.repo.save(&p, p.version).await.unwrap();
    let report = h
        .app
        .submit_scene_art(&id, &last, svg, None, None)
        .await
        .unwrap();
    assert!(report.ok, "{:?}", report.validation);
}

#[tokio::test]
async fn the_style_library_keeps_styles_with_images_and_applies_them_to_a_project() {
    let (h, id) = ready_project(AiMode::Detallado).await;
    assert!(h.app.style_library().await.unwrap().is_empty());
    let style = h
        .app
        .style_library_save(None, "Acuarela suave", "Colores lavados, trazo fino")
        .await
        .unwrap();
    assert!(
        h.app.style_library_save(None, "", "x").await.is_err(),
        "nombre vacío"
    );
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend_from_slice(b"datos de prueba");
    let with_image = h
        .app
        .style_library_add_image(&style.id, png.clone())
        .await
        .unwrap();
    assert_eq!(with_image.imagenes.len(), 1);
    // La misma imagen dos veces es una sola; algo que no es imagen se rechaza.
    assert_eq!(
        h.app
            .style_library_add_image(&style.id, png.clone())
            .await
            .unwrap()
            .imagenes
            .len(),
        1
    );
    assert!(
        h.app
            .style_library_add_image(&style.id, b"<svg onload=alert(1)>".to_vec())
            .await
            .is_err()
    );
    let (mime, bytes) = h
        .app
        .style_library_image(&style.id, &with_image.imagenes[0].id)
        .await
        .unwrap();
    assert_eq!((mime.as_str(), bytes), ("image/png", png));
    // Aplicarlo al proyecto copia descripción e imagen a sus ajustes.
    h.app.style_library_apply(&id, &style.id).await.unwrap();
    let project = h.app.get(&id).await.unwrap();
    let applied = project
        .ajustes
        .ia
        .style
        .expect("el proyecto tiene el estilo");
    assert_eq!(
        applied.description.as_deref(),
        Some("Colores lavados, trazo fino")
    );
    assert_eq!(applied.references.len(), 1);
    // Un id que no existe o mal formado no resuelve nada.
    assert!(h.app.style_library_apply(&id, "nada").await.is_err());
    h.app.style_library_delete(&style.id).await.unwrap();
    assert!(h.app.style_library().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_scene_composed_with_reusable_pieces_is_expanded_when_delivered() {
    let (h, id) = ready_project(AiMode::Detallado).await;
    plan_all(&h, &id).await;
    let before = h.app.get(&id).await.unwrap();
    let beat = before.beats[0].id.clone();
    let (w, hh) = before.ajustes.estilo.size();
    let filler = r##"<circle cx="10" cy="10" r="5" fill="#ffffff"/>"##.repeat(40);
    let library = format!(r##"<svg><defs><g id="ana-neutral">{filler}</g></defs></svg>"##);
    let ids = h.app.define_art_assets(&id, library).await.unwrap();
    assert_eq!(ids, ["ana-neutral"]);
    assert_eq!(h.app.art_assets(&id).await.unwrap(), ["ana-neutral"]);
    // La escena que escribe la IA es corta; lo que se guarda lleva las piezas dentro.
    let scene = format!(
        r##"<svg viewBox="0 0 {w} {hh}"><rect width="{w}" height="{hh}" fill="#1e2026"/><g id="ana"><use href="#ana-neutral" x="10" y="20"/></g></svg>"##
    );
    assert!(scene.len() < 400, "la escena es corta");
    let report = h
        .app
        .submit_scene_art(&id, &beat, scene, None, None)
        .await
        .unwrap();
    assert!(report.ok, "{:?}", report.validation);
    let stored = h.app.get(&id).await.unwrap();
    let art = stored.beats[0]
        .escena
        .as_ref()
        .unwrap()
        .spec
        .art
        .as_ref()
        .unwrap();
    assert!(art.svg.starts_with("<defs>") && art.svg.contains("id=\"ana-neutral\""));
    assert_eq!(art.svg.matches("<circle").count(), 40);
    // La copia guarda la fuente sin expandir y las huellas de las piezas usadas.
    let key = format!(
        "arte/origen-{}-{}.json",
        beat.scene_id(),
        report.spec_hash.as_ref().unwrap()
    );
    let source = h.artifacts.resolve(&id, &key).await.unwrap();
    let record: serde_json::Value =
        serde_json::from_slice(&std::fs::read(source).unwrap()).unwrap();
    assert!(record["svg"].as_str().unwrap().contains("#ana-neutral"));
    assert!(!record["svg"].as_str().unwrap().contains("<circle"));
    let library_path = h.artifacts.resolve(&id, "arte/piezas.json").await.unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(library_path).unwrap()).unwrap();
    assert_eq!(
        record["versions"]["ana-neutral"],
        ferimenty_domain::logic::hash::sha256_hex(
            saved["ana-neutral"].as_str().unwrap().as_bytes()
        )
    );
    // Una pieza que no existe se reporta con las que sí hay; sin piezas suficientes la escena no alcanza.
    let missing =
        format!(r##"<svg viewBox="0 0 {w} {hh}"><g id="x"><use href="#nadie"/></g></svg>"##);
    let bad = h
        .app
        .submit_scene_art(&id, &beat, missing, None, None)
        .await
        .unwrap();
    assert!(!bad.ok);
    assert_eq!(bad.validation.errors[0].code, "art_asset_missing");
    assert!(
        bad.validation.errors[0]
            .hint
            .as_deref()
            .unwrap()
            .contains("ana-neutral")
    );
    let poor = format!(
        r##"<svg viewBox="0 0 {w} {hh}"><g id="x"><circle cx="1" cy="1" r="1"/></g></svg>"##
    );
    let bad = h
        .app
        .submit_scene_art(&id, &beat, poor, None, None)
        .await
        .unwrap();
    assert!(!bad.ok && bad.validation.errors[0].message.contains("solo"));
}

#[tokio::test]
async fn drawing_is_refused_until_every_scene_has_a_varied_visual_plan() {
    use ferimenty_domain::logic::art_plan::{
        PlanBody, PlanCharacter, PlanMotion, PlanShot, SceneBrief,
    };
    let (h, id) = ready_project(AiMode::Detallado).await;
    let project = h.app.get(&id).await.unwrap();
    let beat = project.beats[0].id.clone();
    let (w, hh) = project.ajustes.estilo.size();
    let filler = r##"<circle cx="10" cy="10" r="5" fill="#ffffff"/>"##.repeat(40);
    let svg = format!(
        r##"<svg viewBox="0 0 {w} {hh}"><rect width="{w}" height="{hh}" fill="#1e2026"/>{filler}</svg>"##
    );
    // Sin plan no se dibuja.
    let refused = h
        .app
        .submit_scene_art(&id, &beat, svg.clone(), None, None)
        .await
        .unwrap();
    assert!(!refused.ok);
    assert_eq!(refused.validation.errors[0].code, "plan_needs_work");
    // Un plan que cuenta una acción con bustos se rechaza con el motivo y no se guarda.
    let bad = SceneBrief {
        scene_id: beat.scene_id().to_string(),
        what_happens: "Matt corre hacia la salida mientras el barro le cubre un brazo".into(),
        place: "pasillo".into(),
        shot: PlanShot::Medium,
        characters: vec![PlanCharacter {
            who: "Matt".into(),
            pose: "mira".into(),
            body: PlanBody::Bust,
            expression: String::new(),
        }],
        objects: vec![],
        motion: vec![
            PlanMotion {
                piece: "matt".into(),
                action: "mueve la cabeza".into(),
            },
            PlanMotion {
                piece: "luz".into(),
                action: "parpadea siempre".into(),
            },
        ],
        mood_and_light: "tensión, luz roja".into(),
        different_from_previous: String::new(),
        metaphor: None,
        key_moment: None,
        before_after: false,
    };
    let report = h.app.plan_scene_visuals(&id, vec![bad]).await.unwrap();
    assert!(
        !report.ready && report.rejected.len() == 1 && report.accepted.is_empty(),
        "{report:?}"
    );
    assert!(h.app.scene_plans(&id).await.unwrap().is_empty());
    // Con todas las escenas planeadas y con variedad, sí.
    plan_all(&h, &id).await;
    let ok = h
        .app
        .submit_scene_art(&id, &beat, svg, None, None)
        .await
        .unwrap();
    assert!(ok.ok, "{:?}", ok.validation);
    assert_eq!(
        h.app.scene_plans(&id).await.unwrap().len(),
        project.beats.len()
    );
}

#[tokio::test]
async fn loose_hands_and_characters_without_arms_or_legs_are_refused() {
    let (h, id) = ready_project(AiMode::Detallado).await;
    plan_all(&h, &id).await;
    let beat = h.app.get(&id).await.unwrap().beats[0].id.clone();
    let (w, hh) = h.app.get(&id).await.unwrap().ajustes.estilo.size();
    // Una mano como pieza suelta se rechaza al definirla.
    let hand = r##"<svg><defs><g id="prop-hand"><circle cx="0" cy="0" r="9"/></g></defs></svg>"##;
    let e = h.app.define_art_assets(&id, hand.into()).await.unwrap_err();
    assert!(format!("{e:?}").contains("art_assets_loose_hand"), "{e:?}");
    // Con cabezas pero sin brazos ni piernas no se dibuja con la biblioteca.
    let heads = r##"<svg><defs><g id="head-ana"><circle cx="0" cy="0" r="40"/></g><g id="torso-ana"><rect width="60" height="90"/></g></defs></svg>"##;
    h.app.define_art_assets(&id, heads.into()).await.unwrap();
    let filler = r##"<circle cx="10" cy="10" r="5" fill="#ffffff"/>"##.repeat(40);
    let scene = format!(
        r##"<svg viewBox="0 0 {w} {hh}"><rect width="{w}" height="{hh}" fill="#1e2026"/>{filler}<g id="ana"><use href="#head-ana"/></g></svg>"##
    );
    let report = h
        .app
        .submit_scene_art(&id, &beat, scene, None, None)
        .await
        .unwrap();
    assert!(
        !report.ok && report.validation.errors[0].code == "art_assets_incomplete_body",
        "{:?}",
        report.validation
    );
}

#[tokio::test]
async fn a_real_topic_cannot_be_planned_or_drawn_without_researched_sources() {
    let h = harness(Opts::default());
    let mut request = create_req(4);
    request.ajustes.ia.mode = AiMode::default();
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    // Sin memoria ni investigación: no se planea ni se entregan piezas.
    let e = h.app.plan_scene_visuals(&id, vec![]).await.unwrap_err();
    assert!(format!("{e:?}").contains("story_memory_required"), "{e:?}");
    let e = h
        .app
        .define_art_assets(&id, "<svg><defs><g id=\"a\"/></defs></svg>".into())
        .await
        .unwrap_err();
    assert!(format!("{e:?}").contains("story_memory_required"), "{e:?}");
    // Tema real sin fuentes o sin aspecto descrito: se rechaza la memoria.
    let thin = serde_json::json!({
        "research": {"real_subject": true, "sources": [{"subject": "Matt", "url": "https://a.example/matt"}]},
        "protagonist": {"name": "Matt Hagen", "appearance": "actor"},
    });
    let e = h.app.submit_story_memory(&id, thin).await.unwrap_err();
    let text = format!("{e:?}");
    assert!(text.contains("visual_research_required"), "{text}");
    assert!(text.contains("/research/sources") && text.contains("/protagonist/appearance"));
    // Con dos fuentes distintas y el aspecto descrito, ya se puede planear.
    let good = serde_json::json!({
        "research": {"real_subject": true, "sources": [
            {"subject": "Matt Hagen", "url": "https://a.example/matt"},
            {"subject": "Clayface", "url": "https://b.example/clayface"}],
            "subjects": [{"name": "Matt Hagen", "hair": "rubio corto", "eyes": "azules", "outfit": "esmoquin negro de gala", "source_url": "https://a.example/matt"}]},
        "locations": [
            {"id": "club", "name": "Club", "description": "club nocturno con neones rojos y pista de baile"},
            {"id": "lab", "name": "Laboratorio", "description": "laboratorio blanco con mesas de acero y pantallas"},
            {"id": "alfombra", "name": "Alfombra roja", "description": "alfombra roja del estreno con fotógrafos y cordones"}],
        "protagonist": {"name": "Matt Hagen", "appearance": "hombre de unos 35 años, pelo oscuro corto, traje claro de gala"},
    });
    h.app.submit_story_memory(&id, good).await.unwrap();
    assert!(h.app.plan_scene_visuals(&id, vec![]).await.is_ok());
    // Un reparto de actores no es una ficha: cada personaje necesita pelo, ojos, ropa y su fuente.
    let cast_only = serde_json::json!({
        "research": {"real_subject": true, "sources": [
            {"subject": "Reparto", "url": "https://a.example/reparto"},
            {"subject": "Galería", "url": "https://b.example/galeria"}],
            "subjects": [{"name": "Matt Hagen", "hair": "desconocido", "eyes": "azules", "outfit": "", "source_url": "https://a.example/reparto"}]},
        "protagonist": {"name": "Matt Hagen", "appearance": "hombre de unos 35 años, pelo oscuro corto, traje claro de gala"},
        "characters": [{"name": "Caitlyn Corr", "appearance": "doctora de bata clara y trenzas oscuras"}],
    });
    let text = format!(
        "{:?}",
        h.app.submit_story_memory(&id, cast_only).await.unwrap_err()
    );
    assert!(
        text.contains("falta hair") && text.contains("falta outfit"),
        "{text}"
    );
    assert!(
        text.contains("«Caitlyn Corr» no tiene ficha visual"),
        "{text}"
    );
}

#[tokio::test]
async fn a_real_topic_draws_a_sample_first_and_the_person_must_approve_it() {
    let h = harness(Opts::default());
    let mut request = create_req(5);
    request.ajustes.ia.mode = AiMode::Detallado;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    h.app
        .submit_story_memory(
            &id,
            serde_json::json!({
                "research": {"real_subject": true, "sources": [
                    {"subject": "Ana", "url": "https://a.example/ana"},
                    {"subject": "Ana", "url": "https://b.example/ana"}],
                    "subjects": [{"name": "Ana", "hair": "negro corto", "eyes": "marrones", "outfit": "abrigo rojo", "source_url": "https://a.example/ana"}]},
                "locations": [
                    {"id": "patio", "name": "Patio", "description": "patio de piedra con una verja oxidada y charcos"},
                    {"id": "taller", "name": "Taller", "description": "taller de madera con herramientas colgadas al fondo"},
                    {"id": "calle", "name": "Calle", "description": "calle mojada de noche con farolas amarillas y coches"}],
                "protagonist": {"name": "Ana", "appearance": "mujer de unos 30 años, pelo corto negro, abrigo rojo"},
            }),
        )
        .await
        .unwrap();
    // Quien actúa debe tener ficha: «Luis» no la tiene.
    use ferimenty_domain::logic::art_plan::{PlanBody, PlanCharacter};
    plan_all(&h, &id).await;
    let mut plans = h.app.scene_plans(&id).await.unwrap();
    plans[0].characters.push(PlanCharacter {
        who: "Luis".into(),
        pose: "corre detrás de Ana por el patio".into(),
        body: PlanBody::Full,
        expression: "enojo".into(),
    });
    let report = h
        .app
        .plan_scene_visuals(&id, vec![plans[0].clone()])
        .await
        .unwrap();
    assert!(
        format!("{:?}", report.rejected).contains("no tiene ficha visual"),
        "{report:?}"
    );
    plans[0].characters.pop();
    h.app
        .plan_scene_visuals(&id, vec![plans[0].clone()])
        .await
        .unwrap();
    // Sin muestra aprobada no se ensambla; y solo caben 3 escenas de muestra.
    assert!(h.app.visual_sample_gate(&id).await.is_err());
    assert!(
        h.app.approve_visual_sample(&id).await.is_err(),
        "sin escenas dibujadas"
    );
    let project = h.app.get(&id).await.unwrap();
    let (w, hh) = project.ajustes.estilo.size();
    let filler = r##"<circle cx="10" cy="10" r="5" fill="#fff"/>"##.repeat(30);
    let svg = format!(
        r##"<svg viewBox="0 0 {w} {hh}"><rect width="{w}" height="{hh}" fill="#1e2026"/><g id="ana"><circle cx="{}" cy="{}" r="{}" fill="#ffd23f"/>{filler}</g></svg>"##,
        w / 2,
        hh / 2,
        hh / 4
    );
    for beat in project.beats.iter().take(3) {
        let r = h
            .app
            .submit_scene_art(&id, &beat.id, svg.clone(), None, None)
            .await
            .unwrap();
        assert!(r.ok, "{:?}", r.validation);
    }
    let fourth = h
        .app
        .submit_scene_art(&id, &project.beats[3].id, svg.clone(), None, None)
        .await
        .unwrap();
    assert!(!fourth.ok && format!("{:?}", fourth.validation).contains("visual_sample_pending"));
    h.app.approve_visual_sample(&id).await.unwrap();
    assert!(h.app.visual_sample_gate(&id).await.is_ok());
    let fourth = h
        .app
        .submit_scene_art(&id, &project.beats[3].id, svg, None, None)
        .await
        .unwrap();
    assert!(fourth.ok, "{:?}", fourth.validation);
}

/// Parte el guion aprobado en `n` beats consecutivos sin cambiar el texto.
fn split_script_into(p: &ferimenty_domain::Project, n: usize) -> Vec<ferimenty_ports::BeatInput> {
    let text = p
        .guion
        .version_aprobada
        .and_then(|v| p.guion.versiones.iter().find(|x| x.version == v))
        .map(|v| v.texto.clone())
        .unwrap();
    let words: Vec<&str> = text.split_whitespace().collect();
    let size = words.len().div_ceil(n);
    words
        .chunks(size)
        .map(|c| ferimenty_ports::BeatInput {
            beat_id: None,
            texto_narracion: c.join(" "),
            concepto: "Momento".into(),
            tipo: ferimenty_domain::BeatType::Solo,
            emocion: ferimenty_domain::Emotion::Neutral,
            fase: ferimenty_domain::Phase::Concepto,
            personajes_presentes: Vec::new(),
        })
        .collect()
}

#[tokio::test]
async fn an_external_ai_can_cut_a_narration_into_more_illustrations_than_the_initial_budget() {
    for (mode, allowed) in [(AiMode::Detallado, true), (AiMode::Hibrido, false)] {
        let h = harness(Opts::default());
        let mut request = create_req(4);
        request.ajustes.ia.mode = mode;
        let id = h.app.create(request).await.unwrap().id;
        advance_to(&h.app, &id, PipelineState::GuionAprobado).await;
        let p = h.app.get(&id).await.unwrap();
        let budget = p.ajustes.nodos_objetivo as usize;
        let beats = split_script_into(&p, budget + 3);
        let wanted = beats.len();
        assert!(wanted > budget);
        let report = h.app.submit_beats(&id, beats, None).await.unwrap();
        assert_eq!(report.ok, allowed, "{mode:?}: {report:?}");
        if allowed {
            let q = h.app.get(&id).await.unwrap();
            assert_eq!(q.ajustes.nodos_objetivo as usize, wanted);
            assert!(
                report
                    .warnings
                    .iter()
                    .any(|w| w.code == "image_budget_raised")
            );
        }
    }
}

#[tokio::test]
async fn the_work_detail_level_checks_how_many_key_moments_the_plan_marks() {
    let (h, id) = ready_project(AiMode::Detallado).await;
    plan_all(&h, &id).await;
    let mut ajustes = h.app.get(&id).await.unwrap().ajustes;
    ajustes.detalle_obra = Some(ferimenty_domain::WorkDetail::Medium);
    let patch = ferimenty_ports::ProjectPatch {
        ajustes: Some(ajustes),
        ..Default::default()
    };
    h.app.update(&id, patch, None).await.unwrap();
    // Sin momentos clave marcados, el plan completo no está listo para dibujar.
    let beat = h.app.get(&id).await.unwrap().beats[0].id.clone();
    let r = h
        .app
        .submit_scene_art(&id, &beat, GOOD_SVG.into(), None, None)
        .await
        .unwrap();
    assert!(
        !r.ok && format!("{:?}", r.validation).contains("nivel de detalle"),
        "{:?}",
        r.validation
    );
}

#[tokio::test]
async fn the_cinematic_tier_opens_bounded_filters_only_for_projects_that_chose_it() {
    for (tier, allowed) in [
        (Some(ferimenty_domain::VisualTier::Cinematic), true),
        (None, false),
    ] {
        let h = harness(Opts::default());
        let mut request = create_req(4);
        request.ajustes.ia.mode = AiMode::Detallado;
        request.ajustes.calidad_visual = tier;
        let id = h.app.create(request).await.unwrap().id;
        advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
        h.app
            .submit_story_memory(
                &id,
                serde_json::json!({
                    "research": {"real_subject": false},
                    "protagonist": {"name": "Ana", "appearance": "pelo corto negro, abrigo rojo"},
                }),
            )
            .await
            .unwrap();
        plan_all(&h, &id).await;
        // Un filtro y un degradado de la biblioteca que la escena usa con url(#id).
        let library = r##"<svg><defs><filter id="bloom"><feGaussianBlur stdDeviation="9"/></filter><g id="luz"><image width="200" height="200" href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAEElEQVR4AQEFAPr/AP8AAIAEgQGAGS+FsAAAAABJRU5ErkJggg=="/><circle cx="0" cy="0" r="30" fill="#ffd23f" filter="url(#bloom)"/></g></defs></svg>"##;
        let defined = h.app.define_art_assets(&id, library.into()).await;
        let project = h.app.get(&id).await.unwrap();
        let (w, hh) = project.ajustes.estilo.size();
        let filler = r##"<circle cx="10" cy="10" r="5" fill="#ffffff"/>"##.repeat(40);
        let scene = format!(
            r##"<svg viewBox="0 0 {w} {hh}"><rect width="{w}" height="{hh}" fill="#1e2026"/>{filler}<g id="ana"><use href="#luz" x="300" y="300"/></g></svg>"##
        );
        if allowed {
            defined.unwrap();
            let report = h
                .app
                .inspect_art(&id, Some(scene.clone()), None)
                .await
                .unwrap();
            assert_eq!(report["usage"]["png_layers"], 1);
            assert_eq!(report["limits"]["tracks"], 120);
            assert!(
                report["usage"]["expanded_nodes"].as_u64().unwrap()
                    > report["usage"]["svg_nodes"].as_u64().unwrap()
            );
            assert_eq!(h.app.get(&id).await.unwrap(), project);
            let r = h
                .app
                .submit_scene_art(&id, &project.beats[0].id, scene, None, None)
                .await
                .unwrap();
            assert!(r.ok, "{:?}", r.validation);
            let stored = h.app.get(&id).await.unwrap();
            let art = stored.beats[0]
                .escena
                .as_ref()
                .unwrap()
                .spec
                .art
                .clone()
                .unwrap();
            assert!(art.svg.contains("data:image/png;base64,"));
            assert!(art.svg.contains("id=\"bloom\"") && art.svg.contains("feGaussianBlur"));
        } else {
            let e = defined.unwrap_err();
            assert!(format!("{e:?}").contains("fragment_rejected"), "{e:?}");
        }
    }
}

#[tokio::test]
async fn a_full_body_library_without_a_neck_piece_is_rejected_as_a_floating_head() {
    let (h, id) = ready_project(AiMode::Detallado).await;
    plan_all(&h, &id).await;
    let beat = h.app.get(&id).await.unwrap().beats[0].id.clone();
    let (w, hh) = h.app.get(&id).await.unwrap().ajustes.estilo.size();
    let body = |neck: &str| {
        format!(
            r##"<svg><defs><g id="ana-cabeza"><circle r="30"/></g><g id="ana-torso"><rect width="60" height="90"/></g><g id="ana-brazo-izq"><rect width="12" height="70"/></g><g id="ana-pierna-izq"><rect width="14" height="90"/></g>{neck}</defs></svg>"##
        )
    };
    let filler = r##"<circle cx="10" cy="10" r="5" fill="#ffffff"/>"##.repeat(40);
    let scene = format!(
        r##"<svg viewBox="0 0 {w} {hh}"><rect width="{w}" height="{hh}" fill="#1e2026"/>{filler}<g id="ana"><use href="#ana-cabeza"/><use href="#ana-torso"/><use href="#ana-brazo-izq"/><use href="#ana-pierna-izq"/></g></svg>"##
    );
    h.app.define_art_assets(&id, body("")).await.unwrap();
    let r = h
        .app
        .submit_scene_art(&id, &beat, scene.clone(), None, None)
        .await
        .unwrap();
    assert!(
        !r.ok && r.validation.errors[0].code == "art_assets_floating_head",
        "{:?}",
        r.validation
    );
    h.app
        .define_art_assets(
            &id,
            body(r##"<g id="ana-cuello"><rect width="18" height="36"/></g>"##),
        )
        .await
        .unwrap();
    let r = h
        .app
        .submit_scene_art(&id, &beat, scene, None, None)
        .await
        .unwrap();
    assert!(r.ok, "{:?}", r.validation);
}

#[tokio::test]
async fn one_background_piece_cannot_serve_more_than_two_different_places() {
    let (h, id) = ready_project(AiMode::Detallado).await;
    plan_all(&h, &id).await;
    let project = h.app.get(&id).await.unwrap();
    // Tres lugares distintos en el plan de las tres primeras escenas.
    let mut plans = h.app.scene_plans(&id).await.unwrap();
    for (plan, place) in plans.iter_mut().zip([
        "oficina de cristal",
        "estación del metro",
        "azotea del hospital",
    ]) {
        plan.place = place.into();
    }
    let report = h
        .app
        .plan_scene_visuals(&id, plans[..3].to_vec())
        .await
        .unwrap();
    assert!(report.ready, "{report:?}");
    let filler = r##"<circle cx="10" cy="10" r="5" fill="#ffffff"/>"##.repeat(40);
    let library = format!(
        r##"<svg><defs><g id="fondo-ciudad"><rect width="400" height="300" fill="#234"/>{filler}</g></defs></svg>"##
    );
    h.app.define_art_assets(&id, library).await.unwrap();
    let (w, hh) = project.ajustes.estilo.size();
    let scene = format!(
        r##"<svg viewBox="0 0 {w} {hh}"><use href="#fondo-ciudad"/><g id="ana"><circle cx="500" cy="400" r="60" fill="#c33"/></g></svg>"##
    );
    for (i, ok) in [(0, true), (1, true), (2, false)] {
        let r = h
            .app
            .submit_scene_art(&id, &project.beats[i].id, scene.clone(), None, None)
            .await
            .unwrap();
        assert_eq!(r.ok, ok, "escena {i}: {:?}", r.validation);
        if !ok {
            assert_eq!(r.validation.errors[0].code, "background_reused");
        }
    }
}

#[tokio::test]
async fn the_same_drawn_background_cannot_pass_for_three_different_places() {
    let (h, id) = ready_project(AiMode::Detallado).await;
    plan_all(&h, &id).await;
    let project = h.app.get(&id).await.unwrap();
    let mut plans = h.app.scene_plans(&id).await.unwrap();
    for (plan, place) in plans.iter_mut().zip([
        "departamento de Matt",
        "agencia de Hildie",
        "oficina del banco",
        "departamento de Matt",
    ]) {
        plan.place = place.into();
    }
    h.app.plan_scene_visuals(&id, plans).await.unwrap();
    let (w, hh) = project.ajustes.estilo.size();
    // Un ventanal con skyline dibujado dentro de la escena (sin piezas): 30 elementos propios y distintos.
    let wall: String = (0..30)
        .map(|i| {
            format!(
                r##"<rect x="{}" y="40" width="70" height="{}" fill="#456"/>"##,
                i * 60,
                200 + i * 5
            )
        })
        .collect();
    let scene = |extra: &str| {
        format!(
            r##"<svg viewBox="0 0 {w} {hh}"><g id="fondo-dibujado">{wall}</g><g id="ana"><circle cx="500" cy="400" r="60" fill="#c33"/>{extra}</g></svg>"##
        )
    };
    let mut results = Vec::new();
    for (i, extra) in [
        r##"<rect x="1" y="1" width="9" height="9"/>"##,
        r##"<rect x="2" y="2" width="9" height="9"/>"##,
        r##"<rect x="3" y="3" width="9" height="9"/>"##,
    ]
    .into_iter()
    .enumerate()
    {
        let r = h
            .app
            .submit_scene_art(&id, &project.beats[i].id, scene(extra), None, None)
            .await
            .unwrap();
        results.push(r);
    }
    assert!(
        results[0].ok && results[1].ok,
        "{:?}",
        results[1].validation
    );
    assert!(
        !results[2].ok && results[2].validation.errors[0].code == "background_reused",
        "{:?}",
        results[2].validation
    );
    // La cuarta escena es otra vez el departamento: es el mismo lugar y se acepta.
    let again = h
        .app
        .submit_scene_art(
            &id,
            &project.beats[3].id,
            scene(r##"<rect x="4" y="4" width="9" height="9"/>"##),
            None,
            None,
        )
        .await
        .unwrap();
    assert!(again.ok, "{:?}", again.validation);
}

#[tokio::test]
async fn a_plan_that_softens_what_the_narration_says_is_sent_back() {
    let (h, id) = ready_project(AiMode::Detallado).await;
    let project = h.app.get(&id).await.unwrap();
    let beat = project.beats[0].id.clone();
    let edit = ferimenty_ports::NarrationEdit {
        texto: "En el forcejeo Matt le arranca la mandíbula a Frank y lo mata.".into(),
        regenerar_voz: false,
        regenerar_imagen: false,
    };
    plan_all(&h, &id).await;
    h.app.edit_narration(&id, &beat, edit).await.unwrap();
    let mut plans = h.app.scene_plans(&id).await.unwrap();
    plans[0].what_happens = "Frank cae mientras forcejea con Matt en la oficina".into();
    let report = h
        .app
        .plan_scene_visuals(&id, vec![plans[0].clone()])
        .await
        .unwrap();
    let text = format!("{:?}", report.rejected);
    assert!(
        text.contains("la narración dice") && text.contains("no lo muestra"),
        "{text}"
    );
    plans[0].what_happens =
        "Matt hunde la mano de barro en el rostro de Frank y le arranca la mandíbula".into();
    plans[0].characters[0].pose =
        "empuja a Frank contra el escritorio y se desploma sobre él".into();
    plans[0].motion[0].action = "Frank cae inerte sobre la alfombra".into();
    let report = h
        .app
        .plan_scene_visuals(&id, vec![plans[0].clone()])
        .await
        .unwrap();
    assert!(report.rejected.is_empty(), "{report:?}");
}

/// Movimiento planeado y distinto en cada escena (cada frase lleva su número para no repetir cuatro palabras).
fn motion_plans_for(
    visuals: &[ferimenty_domain::logic::art_plan::SceneBrief],
) -> Vec<ferimenty_domain::logic::motion_plan::MotionBrief> {
    use ferimenty_domain::logic::motion_plan::*;
    visuals
        .iter()
        .enumerate()
        .map(|(i, v)| MotionBrief {
            staging:None,
            scene_id: v.scene_id.clone(),
            story_context: format!(
                "en el momento{i} la heroína{i} descubre algo{i} que cambia{i} lo que quiere{i} y huye{i} del patio{i}"
            ),
            movers: vec![
                Mover {
                    piece: "ana".into(),
                    kind: MoverKind::Action,
                    what: format!("cruza{i} corriendo{i} el patio{i} hacia{i} la verja{i} sin mirar{i} atrás"),
                    why: format!("porque{i} el miedo{i} la empuja{i} desde{i} lo que vio{i} en la escena{i}"),
                    when: Timing::Throughout,
                    amplitude: Amplitude::Large,
                },
                Mover {
                    piece: "lluvia".into(),
                    kind: MoverKind::Environment,
                    what: format!("cae{i} más fuerte{i} sobre{i} el patio{i} mojado{i}"),
                    why: format!("subraya{i} la tensión{i} que siente{i} ella en el momento{i}"),
                    when: Timing::Throughout,
                    amplitude: Amplitude::Small,
                },
            ],
            camera: CameraMove {
                kind: if i % 4 == 0 { CameraKind::PushIn } else { CameraKind::Hold },
                why: if i % 4 == 0 { format!("se acerca{i} a ella{i} porque{i} descubre{i} algo") } else { String::new() },
            },
            different_from_previous: format!("ahora{i} corre{i} en vez de{i} quedarse{i} quieta{i}"),
        })
        .collect()
}

fn animated_tracks(with_camera: bool, amplitude_x: f32) -> ferimenty_domain::ArtMotion {
    use ferimenty_domain::{ArtMotion, MotionKey, MotionTrack, TrackEase};
    let track = |target: &str, x: f32, s: f32| MotionTrack {
        target: target.into(),
        keys: vec![
            MotionKey {
                t: 0.0,
                x: 0.0,
                y: 0.0,
                r: 0.0,
                s: 1.0,
                o: 1.0,
                d: None,
            },
            MotionKey {
                t: 1.0,
                x,
                y: 0.0,
                r: 0.0,
                s,
                o: 1.0,
                d: None,
            },
        ],
        ease: TrackEase::Out,
        repeat: 1,
        yoyo: false,
        pivot: None,
    };
    let mut tracks = vec![track("ana", amplitude_x, 1.0), track("lluvia", 12.0, 1.0)];
    if with_camera {
        tracks.push(track("camera", 0.0, 1.08));
    }
    ArtMotion {
        rig: None,
        entrance: Default::default(),
        tracks,
    }
}

#[tokio::test]
async fn an_animated_project_needs_the_motion_plan_and_the_tracks_must_follow_it() {
    let h = harness(Opts::default());
    let mut request = create_req(8);
    request.ajustes.ia.mode = AiMode::Detallado;
    request.ajustes.render_engine = ferimenty_domain::RenderEngine::AnimatedHtml;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    h.app
        .submit_story_memory(
            &id,
            serde_json::json!({
                "research": {"real_subject": false},
                "protagonist": {"name": "Ana", "appearance": "pelo corto negro, abrigo rojo"},
            }),
        )
        .await
        .unwrap();
    plan_all(&h, &id).await;
    let project = h.app.get(&id).await.unwrap();
    let (w, hh) = project.ajustes.estilo.size();
    let filler = r##"<circle cx="10" cy="10" r="5" fill="#ffffff"/>"##.repeat(40);
    let scene = |camera: bool| {
        let body = r##"<g id="ana"><circle cx="500" cy="400" r="60" fill="#c33"/></g><g id="lluvia"><rect x="5" y="5" width="9" height="30" fill="#9cf"/></g>"##;
        if camera {
            format!(
                r##"<svg viewBox="0 0 {w} {hh}"><g id="camera"><rect width="{w}" height="{hh}" fill="#1e2026"/>{filler}{body}</g></svg>"##
            )
        } else {
            format!(
                r##"<svg viewBox="0 0 {w} {hh}"><rect width="{w}" height="{hh}" fill="#1e2026"/>{filler}{body}</svg>"##
            )
        }
    };
    // Sin plan de movimiento no se dibuja.
    let r = h
        .app
        .submit_scene_art(&id, &project.beats[0].id, scene(true), None, None)
        .await
        .unwrap();
    assert_eq!(
        r.validation.errors[0].code, "motion_plan_needs_work",
        "{:?}",
        r.validation
    );
    // Plan de movimiento: una escena sin porqué se rechaza.
    let visuals = h.app.scene_plans(&id).await.unwrap();
    let mut plans = motion_plans_for(&visuals);
    let mut bad = plans[1].clone();
    bad.movers[0].why = "porque sí".into();
    let report = h.app.plan_scene_motion(&id, vec![bad]).await.unwrap();
    assert!(
        format!("{:?}", report.rejected).contains("falta el porqué"),
        "{report:?}"
    );
    plans[1].scene_id = visuals[1].scene_id.clone();
    let report = h.app.plan_scene_motion(&id, plans).await.unwrap();
    assert!(report.ready, "{report:?}");
    // Las pistas flojas (un paso al costado) no cumplen una amplitud grande.
    let weak = animated_tracks(true, 40.0);
    let r = h
        .app
        .submit_scene_art(&id, &project.beats[0].id, scene(true), Some(weak), None)
        .await
        .unwrap();
    assert!(
        !r.ok && r.validation.errors[0].code == "motion_rejected",
        "{:?}",
        r.validation
    );
    assert!(format!("{:?}", r.validation).contains("apenas llega"));
    // Sin pistas tampoco.
    let r = h
        .app
        .submit_scene_art(&id, &project.beats[0].id, scene(true), None, None)
        .await
        .unwrap();
    assert!(
        !r.ok && r.validation.errors[0].code == "motion_rejected",
        "{:?}",
        r.validation
    );
    // Con la fuerza planeada y la cámara sobre el grupo `camera`, sí.
    let r = h
        .app
        .submit_scene_art(
            &id,
            &project.beats[0].id,
            scene(true),
            Some(animated_tracks(true, 400.0)),
            None,
        )
        .await
        .unwrap();
    assert!(r.ok, "{:?}", r.validation);
    // La misma pista repetida en muchas escenas es movimiento de plantilla (el límite con 8 escenas es 5).
    let mut results = Vec::new();
    for i in 1..8 {
        let camera = i % 4 == 0;
        let r = h
            .app
            .submit_scene_art(
                &id,
                &project.beats[i].id,
                scene(camera),
                Some(animated_tracks(camera, 400.0)),
                None,
            )
            .await
            .unwrap();
        results.push((i, r));
    }
    let rejected: Vec<_> = results
        .iter()
        .filter(|(_, r)| !r.ok && r.validation.errors[0].code == "motion_boilerplate")
        .collect();
    assert!(
        !rejected.is_empty(),
        "{:?}",
        results.iter().map(|(i, r)| (i, r.ok)).collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn beats_that_never_say_who_appears_are_flagged_when_the_story_has_named_characters() {
    let h = harness(Opts::default());
    let mut request = create_req(4);
    request.ajustes.ia.mode = AiMode::Detallado;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::GuionAprobado).await;
    h.app
        .submit_story_memory(
            &id,
            serde_json::json!({
                "research": {"real_subject": false},
                "protagonist": {"name": "Ana", "appearance": "pelo corto negro, abrigo rojo"},
                "characters": [{"name": "Luis", "appearance": "alto, de barba"}, {"name": "Marta", "appearance": "pelo rizado, gafas"}],
            }),
        )
        .await
        .unwrap();
    let p = h.app.get(&id).await.unwrap();
    let report = h
        .app
        .submit_beats(&id, split_script_into(&p, 4), None)
        .await
        .unwrap();
    assert!(report.ok, "{report:?}");
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.code == "cast_coverage_low"),
        "{:?}",
        report.warnings
    );
}

#[tokio::test]
async fn external_foreground_can_request_a_shared_backdrop_or_keep_its_own() {
    use ferimenty_domain::{ArtBackdrop, GroundContact};
    let (h, id) = ready_project(AiMode::Detallado).await;
    plan_all(&h, &id).await;
    let p = h.app.get(&id).await.unwrap();
    let beat = &p.beats[0].id;
    let (w, height) = p.ajustes.estilo.size();
    let circles = (0..34)
        .map(|i| {
            format!(
                r##"<circle cx="{}" cy="500" r="15" fill="#ffdb80"/>"##,
                100 + i * 22
            )
        })
        .collect::<String>();
    let svg = format!(r#"<svg viewBox="0 0 {w} {height}"><g id="faroles">{circles}</g></svg>"#);
    let mut help = ArtBackdrop {
        place: "bajo-agua".into(),
        contacts: vec![GroundContact {
            x: 50,
            y: 80,
            width: 20,
        }],
    };
    let bad = h
        .app
        .submit_scene_art_with_background(
            &id,
            beat,
            svg.clone(),
            None,
            Some(help.clone()),
            Some(p.version),
        )
        .await
        .unwrap();
    assert!(!bad.ok);
    assert_eq!(h.app.get(&id).await.unwrap().version, p.version);
    help.place = "bosque".into();
    let report = h
        .app
        .submit_scene_art_with_background(
            &id,
            beat,
            svg.clone(),
            None,
            Some(help.clone()),
            Some(p.version),
        )
        .await
        .unwrap();
    assert!(report.ok, "{:?}", report.validation.errors);
    let saved = h.app.get_scene(&id, beat).await.unwrap().escena.unwrap();
    assert_eq!(saved.spec.bg.assistance, Some(help));
    assert!(saved.spec.bg.local_png.is_none());
    let render = |spec: &ferimenty_domain::SceneSpec| {
        ferimenty_scene::compile_to_html(
            spec,
            &ferimenty_scene::StyleTokens::load(&spec.style_ref, None).unwrap(),
            ferimenty_scene::AssetCatalog::embedded(),
        )
        .html
    };
    let html = render(&saved.spec);
    assert!(html.contains("bg-bosque") && html.contains("data-assisted-background"));
    assert!(html.find("data-assisted-background").unwrap() < html.find("faroles").unwrap());
    let report = h
        .app
        .submit_scene_art(&id, beat, svg, None, None)
        .await
        .unwrap();
    assert!(report.ok, "{:?}", report.validation.errors);
    let stale = h
        .app
        .submit_scene_art(
            &id,
            beat,
            include_str!("../../../bench/fidelidad/integracion/zorro.svg").into(),
            None,
            Some(p.version),
        )
        .await;
    assert!(matches!(
        stale,
        Err(ferimenty_domain::FerimentyError::Conflict { .. })
    ));
    let full = h.app.get_scene(&id, beat).await.unwrap().escena.unwrap();
    assert_eq!(full.spec.art, saved.spec.art);
    assert!(!render(&full.spec).contains("data-assisted-background"));
}

#[tokio::test]
async fn external_calls_reuse_checked_pixels_and_recover_from_corruption() {
    use ferimenty_domain::{ArtBackdrop, Aspect, CancelToken, FerimentyError};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    struct Engine(AtomicUsize, bool);
    #[async_trait::async_trait]
    impl ferimenty_ports::LocalIllustrator for Engine {
        async fn backdrop(
            &self,
            prompt: &str,
            seed: u32,
            _aspect: Aspect,
            _cancel: &CancelToken,
        ) -> Result<String, FerimentyError> {
            assert!(prompt.contains("forest") && !prompt.contains("Ana"));
            assert_eq!(seed, 42);
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(if self.1 {"invalid"} else {"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="}.into())
        }
    }
    for corrupt in [false, true] {
        let engine = Arc::new(Engine(AtomicUsize::new(0), corrupt));
        let (h, id) = ready_with_options(
            AiMode::Optimizado,
            Opts {
                illustrator: Some(engine.clone()),
                ..Opts::default()
            },
        )
        .await;
        plan_all(&h, &id).await;
        let p = h.app.get(&id).await.unwrap();
        let (w, height) = p.ajustes.estilo.size();
        let svg = include_str!("../../../bench/fidelidad/integracion/zorro.svg")
            .replace("0 0 1080 1920", &format!("0 0 {w} {height}"));
        for beat in p.beats.iter().take(if corrupt { 1 } else { 2 }) {
            let report = h
                .app
                .submit_scene_art_with_background(
                    &id,
                    &beat.id,
                    svg.clone(),
                    None,
                    Some(ArtBackdrop {
                        place: "bosque".into(),
                        contacts: vec![],
                    }),
                    None,
                )
                .await
                .unwrap();
            assert!(report.ok, "{:?}", report.validation.errors);
            assert_eq!(
                report.validation.metrics["assisted_background"]["source"],
                if corrupt { "vector" } else { "local_png" }
            );
            assert_eq!(
                report
                    .validation
                    .warnings
                    .iter()
                    .any(|i| i.code == "diffusion_unavailable"),
                corrupt
            );
        }
        assert_eq!(engine.0.load(Ordering::SeqCst), 1);
    }
}

#[tokio::test]
async fn continuation_imports_only_selected_pieces_and_dependencies() {
    let (h, source) = ready_project(AiMode::Detallado).await;
    let source_art = r##"<svg><defs><g id="tela"><circle cx="10" cy="10" r="5" fill="#ffffff"/></g><g id="ana"><use href="#tela"/></g><g id="plaza"><rect width="4" height="6" fill="#ff0000"/></g></defs></svg>"##;
    h.app
        .define_art_assets(&source, source_art.into())
        .await
        .unwrap();
    assert!(
        h.app
            .import_art_assets(&source, vec!["ana".into()])
            .await
            .is_err()
    );
    let mut next = create_req(4);
    next.ajustes.ia.mode = AiMode::Detallado;
    next.ajustes.ia.cast_from_project = Some(source.clone());
    let id = h.app.create(next).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    h.app.submit_story_memory(&id,serde_json::json!({
        "research":{"real_subject":false},"protagonist":{"name":"Ana","appearance":"pelo corto negro, abrigo rojo"}
    })).await.unwrap();
    assert!(
        h.app
            .import_art_assets(&id, vec!["falta".into(), "ana".into()])
            .await
            .is_err()
    );
    assert!(h.app.art_assets(&id).await.unwrap().is_empty());
    for _ in 0..2 {
        assert_eq!(
            h.app
                .import_art_assets(&id, vec!["ana".into()])
                .await
                .unwrap(),
            ["ana", "tela"]
        );
    }
    h.app
        .define_art_assets(&source, source_art.replace("#ffffff", "#000000"))
        .await
        .unwrap();
    assert!(
        h.app
            .import_art_assets(&id, vec!["ana".into(), "plaza".into()])
            .await
            .is_err()
    );
    assert_eq!(h.app.art_assets(&id).await.unwrap(), ["ana", "tela"]);
}
