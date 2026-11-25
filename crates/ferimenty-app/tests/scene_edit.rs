//! Edición por escena (contrato v9): rehacer solo una escena, editar la narración, cambiar su voz,
//! editar el prompt (dirección) de la imagen, volver a una versión anterior y reensamblar sin
//! recalcular las demás. Las demás escenas se comprueban por igualdad completa del `Beat` (hashes
//! de spec, PNG y audio incluidos).

mod common;
use common::*;
use ferimenty_domain::{
    Beat, BeatId, JobStatus, PipelineState, Project, ProjectId, SceneAuthoring, Stage, VoiceRef,
};
use ferimenty_ports::*;
use serde_json::Value;

async fn assembled() -> (Harness, ProjectId) {
    let h = harness(Opts::default());
    let mut request = create_req(8);
    request.ajustes.scene_authoring = SceneAuthoring::TwoStage;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::Ensamblado).await;
    (h, id)
}

fn b(n: u32) -> BeatId {
    BeatId::from_counter(n)
}

async fn wait_ok(h: &Harness, out: &SceneEditOutcome) {
    let job = out.job_id.clone().expect("la acción lanza un trabajo");
    let j = h.app.wait_job(&job).await.unwrap();
    assert_eq!(j.status, JobStatus::Succeeded, "{:?}", j.error);
}

fn others(p: &Project, except: &BeatId) -> Vec<Beat> {
    p.beats
        .iter()
        .filter(|x| &x.id != except)
        .cloned()
        .collect()
}

async fn reassemble(h: &Harness, id: &ProjectId) -> Value {
    let job = h.app.run_stage(id, Stage::Assemble).await.unwrap();
    let j = h.app.wait_job(&job).await.unwrap();
    assert_eq!(j.status, JobStatus::Succeeded, "{:?}", j.error);
    j.result.unwrap()["report"].clone()
}

fn direction_of(view: &ScenePromptView) -> ferimenty_domain::SceneDirection {
    view.direction
        .clone()
        .expect("dos etapas guarda la dirección")
}

#[tokio::test]
async fn editing_the_prompt_regenerates_only_that_scene() {
    let (h, id) = assembled().await;
    let before = h.app.get(&id).await.unwrap();
    let target = b(3);
    let view = h.app.scene_prompt(&id, &target).await.unwrap();
    assert!(view.author_prompt.is_some() && view.director_prompt.contains("CATÁLOGO"));
    assert!(view.revisions.is_empty());
    let old = view.png.clone().unwrap();

    let mut direction = direction_of(&view);
    direction.title = Some("  nuevo titulo editado ".into());
    direction.user_note = Some("Que el personaje mire a la derecha".into());
    let calls = h.llm_unloads.0.inner.call_count();
    let captures = h.alive.captures.load(std::sync::atomic::Ordering::SeqCst);
    let out = h
        .app
        .regenerate_image_with_direction(&id, &target, direction)
        .await
        .unwrap();
    wait_ok(&h, &out).await;

    // Solo corrió el autor (sin director) y se capturó una sola escena.
    let roles: Vec<_> = h.llm_unloads.0.inner.calls()[calls..]
        .iter()
        .map(|c| c.role)
        .collect();
    assert_eq!(roles, [ferimenty_ports::LlmRole::SceneAuthor]);
    assert_eq!(
        h.alive.captures.load(std::sync::atomic::Ordering::SeqCst),
        captures + 1
    );
    let author_input = &h.llm_unloads.0.inner.calls()[calls].user;
    assert!(author_input.contains("NUEVO TITULO EDITADO"));
    assert!(author_input.contains("INDICACIÓN DEL USUARIO"));

    let after = h.app.get(&id).await.unwrap();
    assert_eq!(others(&before, &target), others(&after, &target));
    let scene = after.beats[2].escena.as_ref().unwrap();
    assert_eq!(scene.spec.title.text, "NUEVO TITULO EDITADO");
    assert_eq!(
        scene.direction.as_ref().unwrap().user_note.as_deref(),
        Some("Que el personaje mire a la derecha")
    );
    let png = scene.png.as_ref().unwrap();
    assert_ne!(png.sha256, old.sha256);
    assert_ne!(png.ruta, old.ruta, "el PNG nuevo no pisa el anterior");
    assert!(
        h.artifacts.exists(&id, &old.ruta).await,
        "el anterior sigue en disco"
    );
    assert_eq!(scene.historial.len(), 1);
    assert_eq!(scene.historial[0].motivo, "prompt_editado");
    assert_eq!(scene.historial[0].png.as_ref().unwrap().sha256, old.sha256);

    // El MP4 se reensambla reutilizando los clips de las otras siete escenas.
    let report = reassemble(&h, &id).await;
    assert_eq!(report["clips_total"], 8);
    assert_eq!(report["clips_reused"], 7);
    assert_eq!(h.app.get(&id).await.unwrap().estado, PipelineState::Editado);
}

#[tokio::test]
async fn reverting_restores_the_previous_image_and_keeps_the_edit_in_history() {
    let (h, id) = assembled().await;
    let target = b(2);
    let original = h.app.get(&id).await.unwrap();
    let old = original.beats[1].escena.clone().unwrap();
    let view = h.app.scene_prompt(&id, &target).await.unwrap();
    let mut direction = direction_of(&view);
    direction.title = Some("OTRO TITULO".into());
    let out = h
        .app
        .regenerate_image_with_direction(&id, &target, direction)
        .await
        .unwrap();
    wait_ok(&h, &out).await;
    let edited = h.app.get(&id).await.unwrap().beats[1]
        .escena
        .clone()
        .unwrap();
    assert_ne!(edited.spec_hash, old.spec_hash);

    let reverted = h.app.revert_scene_image(&id, &target, 1).await.unwrap();
    assert!(reverted.reensamblar);
    let now = h.app.get(&id).await.unwrap();
    let scene = now.beats[1].escena.as_ref().unwrap();
    assert_eq!(scene.spec, old.spec);
    assert_eq!(scene.spec_hash, old.spec_hash);
    assert_eq!(
        scene.png, old.png,
        "se restaura el mismo PNG sin recapturar"
    );
    // La edición no se pierde: queda archivada y se puede volver a ella.
    assert_eq!(scene.historial.len(), 1);
    assert_eq!(scene.historial[0].spec_hash, edited.spec_hash);
    assert_eq!(scene.historial[0].motivo, "restaurada");
    assert_eq!(others(&original, &target), others(&now, &target));
    assert!(matches!(
        h.app.revert_scene_image(&id, &target, 99).await,
        Err(ferimenty_domain::FerimentyError::NotFound(_))
    ));
    let events = events(&h.app, &id).await;
    assert!(labels(&events).contains(&"scene_edited:b02:revertir".to_string()));
}

#[tokio::test]
async fn editing_the_narration_invalidates_only_the_audio_unless_the_image_is_requested() {
    let (h, id) = assembled().await;
    let target = b(4);
    let before = h.app.get(&id).await.unwrap();
    let captures = h.alive.captures.load(std::sync::atomic::Ordering::SeqCst);
    let calls = h.llm_unloads.0.inner.call_count();
    let out = h
        .app
        .edit_narration(
            &id,
            &target,
            NarrationEdit {
                texto: "Una frase nueva que cuenta lo mismo con otras palabras.".into(),
                regenerar_voz: false,
                regenerar_imagen: false,
            },
        )
        .await
        .unwrap();
    assert!(out.job_id.is_none());
    assert_eq!(out.obsoletos, ["audio"]);
    assert!(out.reensamblar);
    assert!(
        out.warnings
            .iter()
            .any(|w| w.code == "image_not_regenerated")
    );
    let mid = h.app.get(&id).await.unwrap();
    assert_eq!(
        before.beats[3].escena, mid.beats[3].escena,
        "la imagen no se invalida"
    );
    assert_eq!(others(&before, &target), others(&mid, &target));
    // Reensamblar con el audio obsoleto se rechaza con `stale_audio`.
    let job = h.app.run_stage(&id, Stage::Assemble).await.unwrap();
    assert_eq!(
        h.app.wait_job(&job).await.unwrap().status,
        JobStatus::Failed
    );

    // Regenerar solo la voz de esa escena.
    let out = h
        .app
        .edit_narration(
            &id,
            &target,
            NarrationEdit {
                texto: "Una frase nueva que cuenta lo mismo con otras palabras.".into(),
                regenerar_voz: true,
                regenerar_imagen: false,
            },
        )
        .await
        .unwrap();
    wait_ok(&h, &out).await;
    let after = h.app.get(&id).await.unwrap();
    assert_ne!(
        before.beats[3].audio.as_ref().unwrap().sha256,
        after.beats[3].audio.as_ref().unwrap().sha256
    );
    assert_eq!(before.beats[3].escena, after.beats[3].escena);
    assert_eq!(others(&before, &target), others(&after, &target));
    assert_eq!(
        h.alive.captures.load(std::sync::atomic::Ordering::SeqCst),
        captures
    );
    assert_eq!(h.llm_unloads.0.inner.call_count(), calls, "sin LLM");
}

#[tokio::test]
async fn editing_the_narration_with_image_redoes_direction_and_image() {
    let (h, id) = assembled().await;
    let target = b(5);
    let before = h.app.get(&id).await.unwrap();
    let out = h
        .app
        .edit_narration(
            &id,
            &target,
            NarrationEdit {
                texto: "Ahora la escena cuenta algo distinto y claro.".into(),
                regenerar_voz: true,
                regenerar_imagen: true,
            },
        )
        .await
        .unwrap();
    wait_ok(&h, &out).await;
    let after = h.app.get(&id).await.unwrap();
    assert_ne!(before.beats[4].escena, after.beats[4].escena);
    assert_eq!(after.beats[4].escena.as_ref().unwrap().historial.len(), 1);
    assert_eq!(others(&before, &target), others(&after, &target));
}

#[tokio::test]
async fn a_scene_can_have_its_own_voice_from_the_current_catalog() {
    let (h, id) = assembled().await;
    let target = b(2);
    let before = h.app.get(&id).await.unwrap();
    let unknown = h
        .app
        .set_scene_voice(&id, &target, Some("no-existe".into()), true)
        .await;
    assert!(matches!(
        unknown,
        Err(ferimenty_domain::FerimentyError::Validation(_))
    ));
    let out = h
        .app
        .set_scene_voice(&id, &target, Some("alterna".into()), true)
        .await
        .unwrap();
    wait_ok(&h, &out).await;
    let after = h.app.get(&id).await.unwrap();
    assert_eq!(
        after.beats[1].voz,
        Some(VoiceRef::Builtin("alterna".into()))
    );
    assert_ne!(
        before.beats[1].audio.as_ref().unwrap().sha256,
        after.beats[1].audio.as_ref().unwrap().sha256
    );
    assert_eq!(before.beats[1].escena, after.beats[1].escena);
    assert_eq!(others(&before, &target), others(&after, &target));
    // El audio vigente coincide con la voz de la escena: no queda obsoleto.
    let status = h.app.status(&id).await.unwrap();
    assert_eq!(status.nodos[1].audio, "lista");
    // Volver a la voz del proyecto es otra edición propia de esa escena.
    let out = h
        .app
        .set_scene_voice(&id, &target, None, true)
        .await
        .unwrap();
    wait_ok(&h, &out).await;
    let back = h.app.get(&id).await.unwrap();
    assert_eq!(back.beats[1].voz, None);
    assert_eq!(
        before.beats[1].audio.as_ref().unwrap().sha256,
        back.beats[1].audio.as_ref().unwrap().sha256
    );
}

#[tokio::test]
async fn redoing_the_whole_scene_rewrites_narration_then_image_then_voice() {
    let (h, id) = assembled().await;
    let target = b(3);
    let before = h.app.get(&id).await.unwrap();
    let out = h
        .app
        .redo_scene(
            &id,
            &target,
            RedoScene {
                narracion: true,
                imagen: true,
                voz: true,
            },
        )
        .await
        .unwrap();
    wait_ok(&h, &out).await;
    let after = h.app.get(&id).await.unwrap();
    assert!(
        after.beats[2]
            .texto_narracion
            .starts_with("Dicho de otro modo")
    );
    assert_ne!(before.beats[2].audio, after.beats[2].audio);
    assert_ne!(before.beats[2].escena, after.beats[2].escena);
    assert_eq!(
        after.beats[2].escena.as_ref().unwrap().historial[0].motivo,
        "rehecha"
    );
    assert_eq!(others(&before, &target), others(&after, &target));
    // Orden fijo de los pasos y eventos por escena.
    let ev = events(&h.app, &id).await;
    let beat_progress = ev
        .iter()
        .filter_map(|e| match &e.kind {
            ferimenty_domain::EventKind::Progress {
                stage,
                beat_id: Some(bid),
                ..
            } if bid == &target => Some(*stage),
            _ => None,
        })
        .collect::<Vec<_>>();
    let first_voice = beat_progress
        .iter()
        .position(|s| *s == Stage::Voice)
        .unwrap();
    assert!(
        beat_progress[..first_voice]
            .iter()
            .all(|s| *s == Stage::Scenes)
    );
    assert!(matches!(
        h.app
            .redo_scene(
                &id,
                &target,
                RedoScene {
                    narracion: false,
                    imagen: false,
                    voz: false
                }
            )
            .await,
        Err(ferimenty_domain::FerimentyError::Validation(_))
    ));
}

#[tokio::test]
async fn validators_warn_but_never_block_a_manual_prompt_edit() {
    let (h, id) = assembled().await;
    let target = b(1);
    let view = h.app.scene_prompt(&id, &target).await.unwrap();
    let mut direction = direction_of(&view);
    direction.props = vec!["objeto-que-no-existe".into()];
    direction.title = Some("TITULO CON AVISOS".into());
    direction.action = "x".repeat(200); // supera los 160 caracteres que pide el validador
    let check = h
        .app
        .check_direction(&id, &target, direction.clone())
        .await
        .unwrap();
    assert!(!check.warnings.is_empty());
    assert_eq!(
        check.direction.brief_hash.as_deref(),
        Some(view.brief.hash.as_str())
    );
    let out = h
        .app
        .regenerate_image_with_direction(&id, &target, direction)
        .await
        .unwrap();
    assert!(!out.warnings.is_empty());
    wait_ok(&h, &out).await;
    let after = h.app.get(&id).await.unwrap();
    assert_eq!(after.beats[0].escena.as_ref().unwrap().historial.len(), 1);
}

#[tokio::test]
async fn history_keeps_every_png_on_disk_even_across_full_stage_reruns() {
    let (h, id) = assembled().await;
    let target = b(2);
    for n in 0..3 {
        let view = h.app.scene_prompt(&id, &target).await.unwrap();
        let mut direction = direction_of(&view);
        direction.title = Some(format!("VERSION {n}"));
        let out = h
            .app
            .regenerate_image_with_direction(&id, &target, direction)
            .await
            .unwrap();
        wait_ok(&h, &out).await;
    }
    let p = h.app.get(&id).await.unwrap();
    let scene = p.beats[1].escena.as_ref().unwrap();
    assert_eq!(scene.historial.len(), 3);
    let mut paths: Vec<_> = scene
        .historial
        .iter()
        .filter_map(|r| r.png.as_ref().map(|x| x.ruta.clone()))
        .chain(scene.png.iter().map(|x| x.ruta.clone()))
        .collect();
    for rel in &paths {
        assert!(h.artifacts.exists(&id, rel).await, "{rel}");
    }
    paths.sort();
    paths.dedup();
    assert_eq!(paths.len(), 4, "cuatro PNG distintos");
    // Una captura manual no pisa un PNG archivado.
    h.app.capture_scene(&id, &target, 1).await.unwrap();
    let p = h.app.get(&id).await.unwrap();
    for r in &p.beats[1].escena.as_ref().unwrap().historial {
        assert!(h.artifacts.exists(&id, &r.png.as_ref().unwrap().ruta).await);
    }
}

/// Autoría en una etapa (`single`): no hay director, así que la vista no trae dirección ni prompt
/// del autor, pero sí la spec y el PNG; se puede escribir una dirección, validarla y regenerar solo
/// esa imagen (con el autor de dos etapas), y rehacer narración, imagen y voz.
#[tokio::test]
async fn single_authoring_shows_the_spec_and_still_allows_writing_a_direction() {
    let h = harness(Opts::default());
    let mut request = create_req(8);
    request.ajustes.scene_authoring = SceneAuthoring::Single;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::Ensamblado).await;
    let target = b(3);
    let before = h.app.get(&id).await.unwrap();
    let view = h.app.scene_prompt(&id, &target).await.unwrap();
    assert_eq!(view.scene_authoring, SceneAuthoring::Single);
    assert!(view.direction.is_none() && view.author_prompt.is_none());
    assert!(view.spec.is_some() && view.png.is_some());

    let mut direction = ferimenty_domain::SceneDirection::basic(
        "Una exploradora mira la brújula",
        "la brújula",
        "plano medio centrado",
    );
    direction.title = Some("TITULO MANUAL".into());
    let check = h
        .app
        .check_direction(&id, &target, direction.clone())
        .await
        .unwrap();
    assert!(!check.author_prompt.is_empty());
    let out = h
        .app
        .regenerate_image_with_direction(&id, &target, direction)
        .await
        .unwrap();
    wait_ok(&h, &out).await;
    let after = h.app.get(&id).await.unwrap();
    assert_eq!(others(&before, &target), others(&after, &target));
    assert_eq!(after.beats[2].escena.as_ref().unwrap().historial.len(), 1);

    let redo = h
        .app
        .redo_scene(
            &id,
            &b(4),
            RedoScene {
                narracion: true,
                imagen: true,
                voz: true,
            },
        )
        .await
        .unwrap();
    wait_ok(&h, &redo).await;
}
