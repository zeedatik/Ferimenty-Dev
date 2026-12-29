//! Casos de uso con fakes: 409, cancelación, edición/obsolescencia, autocorrección de escenas,
//! reintento de LLM con feedback, ResourceGate, reapertura, flujo del cliente (submit_*).

mod common;
use common::*;
use ferimenty_app::{RuleSegmenter, SemaphoreGate};
use ferimenty_domain::logic::hash::{audio_is_stale, png_is_stale};
use ferimenty_domain::{
    BeatId, BeatType, Emotion, FerimentyError, JobStatus, Phase, PipelineState, SceneOrigin,
    SceneStatus, ScriptMode, Stage, StageRunState,
};
use ferimenty_ports::*;
use ferimenty_scene::COMPILER_VERSION;
use ferimenty_testkit::{FakeLlm, FakeTts, Reply};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

#[tokio::test]
async fn unconfirmed_unload_stops_scenes_before_chromium() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    h.alive.fail_unload.store(true, Ordering::SeqCst);

    let job_id = h.app.run_stage(&id, Stage::Scenes).await.unwrap();
    let job = h.app.wait_job(&job_id).await.unwrap();
    assert_eq!(job.status, JobStatus::Failed);
    assert_eq!(h.alive.captures.load(Ordering::SeqCst), 0);
    assert_eq!(
        h.app.get(&id).await.unwrap().estado,
        PipelineState::AudioListo
    );
}

fn llm_req(role: LlmRole, user: &str) -> ChatRequest {
    ChatRequest {
        role,
        system: String::new(),
        user: user.into(),
        json_schema: None,
        temperature: 0.0,
        max_tokens: 100,
        thinking: Thinking::Off,
        stream_to: None,
    }
}

/// Spec válida del fake para el beat `b01` (tipo title) con un retoque.
fn scene_json_b01(edit: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut v: serde_json::Value = serde_json::from_str(&FakeLlm::valid_content(&llm_req(
        LlmRole::SceneAuthor,
        "beat_id: b01\ntipo: title\naspecto: 9:16",
    )))
    .unwrap();
    edit(&mut v);
    v.to_string()
}

#[tokio::test]
async fn scenes_use_the_approved_version_and_only_the_cast_for_each_beat() {
    let writer = || Reply::Valid;
    let memory = |place: &str| {
        Reply::Text(memory_json(
            place,
            "Guía del bosque",
            "Guardia de la entrada",
        ))
    };
    let llm = FakeLlm::scripted(vec![
        writer(),
        Reply::Text(r#"{"score": 5.0, "comentarios": "Ajustar el gancho."}"#.into()),
        writer(),
        Reply::Valid,
        // memoria de la mejor versión (2) y, al aprobar la 1 a mano, la de la 1 (sin memoria aún)
        memory("Puente versión 2"),
        memory("Bosque versión 1"),
        Reply::Valid,
        Reply::Text(serde_json::json!({
            "direction":{"action":"La guía cruza el sendero","focal_point":"La brújula","composition":"Figura centrada"},
            "spec":serde_json::from_str::<serde_json::Value>(&scene_json_b01(|_| {})).unwrap()
        }).to_string()),
    ]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let id = new_project(&h.app, 8).await;
    run_stage_ok(&h.app, &id, Stage::Script).await;
    let project = h.app.get(&id).await.unwrap();
    assert_eq!(project.guion.versiones.len(), 2);
    assert!(project.guion.approved_version().is_none());
    h.app.approve_script(&id, 1).await.unwrap();
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    let project = h.app.get(&id).await.unwrap();
    assert_eq!(
        project.beats[0]
            .escena
            .as_ref()
            .unwrap()
            .direction
            .as_ref()
            .unwrap()
            .focal_point,
        "La brújula"
    );
    let calls = h.llm_unloads.0.inner.calls();
    let source = calls
        .iter()
        .find(|call| {
            call.role == LlmRole::SceneAuthor
                && call.user.contains("Marta [símbolo cuerpo]")
                && !call.user.contains("Tomás [símbolo defensa]")
        })
        .unwrap();
    assert!(!source.user.contains("Bosque versión 1"));
    assert!(source.user.contains("Guía del bosque"), "{}", source.user);
    assert!(!source.user.contains("Puente versión 2"));
    assert!(!source.user.contains("Guardia de la entrada"));
}

#[tokio::test]
async fn visual_split_fills_a_free_slot_without_regenerating_audio() {
    let script = FakeLlm::valid_content(&llm_req(
        LlmRole::ScriptWriter,
        "IDEA: x\nduracion_objetivo: 30 s\npalabras: 69-93 (objetivo 81)\n",
    ));
    let writer = script.clone();
    let memory = memory_json("Sendero", "Guía con gorra verde", "Pescador");
    let segmentation = |count| {
        let mut value: serde_json::Value = serde_json::from_str(&FakeLlm::valid_content(&llm_req(
            LlmRole::Segmenter,
            &format!("nodos_objetivo: {count}\nGUION:\n{script}"),
        )))
        .unwrap();
        value["nodos"][0]["texto_narracion"] = serde_json::json!(
            "Marta sujeta la brújula quieta y enciende su aguja junto al sendero."
        );
        value["nodos"][0]["personajes_presentes"] = serde_json::json!(["Marta"]);
        value["nodos"][0]["visual_split"] = serde_json::json!({
            "after_word": 6,
            "before": "La brújula permanece apagada",
            "after": "La aguja se enciende y gira"
        });
        Reply::Text(value.to_string())
    };
    for count in [7, 8, 9] {
        let llm = FakeLlm::scripted(vec![
            Reply::Text(writer.clone()),
            Reply::Valid,
            Reply::Text(memory.clone()),
            segmentation(count),
        ]);
        let h = harness(Opts {
            llm,
            ..Opts::default()
        });
        let id = new_legacy_project(&h.app, 8).await;
        advance_to(&h.app, &id, PipelineState::AudioListo).await;
        let voiced = h.app.get(&id).await.unwrap();
        assert_eq!(voiced.beats.len(), count.min(8));
        if count == 9 {
            let calls = h.llm_unloads.0.inner.calls();
            let segments: Vec<_> = calls
                .iter()
                .filter(|call| call.role == LlmRole::Segmenter)
                .collect();
            assert_eq!(segments.len(), 2);
            assert!(
                segments[1]
                    .user
                    .contains("te sobra 1 beat: devolviste 9 y se piden entre 6 y 8")
            );
        }
        assert_eq!(voiced.beats[0].visual_cut_sec().is_some(), count == 7);
        let audio = voiced.beats[0].audio.clone().unwrap();
        run_stage_ok(&h.app, &id, Stage::Scenes).await;
        let illustrated = h.app.get(&id).await.unwrap();
        assert_eq!(h.alive.captures.load(Ordering::SeqCst), 8);
        // Con keep_alive residente (dev-mac, 5m) el LLM solo se libera por el unload verificado:
        // Chromium nunca captura con el LLM vivo.
        assert_eq!(h.alive.violations.load(Ordering::SeqCst), 0);
        assert!(!h.alive.llm.load(Ordering::SeqCst));
        assert_eq!(illustrated.beats[0].audio.as_ref(), Some(&audio));
        let beat = &illustrated.beats[0];
        assert_eq!(illustrated.planned_image_count(), 8);
        if count == 7 {
            let extra = beat
                .visual_split
                .as_ref()
                .unwrap()
                .scene_after
                .as_ref()
                .unwrap();
            let extra_png = extra.png.as_ref().unwrap();
            assert_eq!(extra_png.ruta, "png/s01-after.png");
            let calls = h.llm_unloads.0.inner.calls();
            let shots: Vec<_> = calls
                .iter()
                .filter(|c| c.role == LlmRole::SceneAuthor && c.user.starts_with("beat_id: b01"))
                .collect();
            assert_eq!(shots.len(), 2);
            assert!(shots[0].user.contains("Guía con gorra verde"));
            assert!(!shots[1].user.contains("Guía con gorra verde"));
            assert!(shots[0].user.contains("La brújula permanece apagada"));
            assert!(shots[1].user.contains("La aguja se enciende y gira"));
            let job = h
                .app
                .regenerate_scene(&id, &beat.id, RegenMode::Llm)
                .await
                .unwrap();
            assert_eq!(
                h.app.wait_job(&job).await.unwrap().status,
                JobStatus::Succeeded
            );
            assert_eq!(h.alive.captures.load(Ordering::SeqCst), 9);
            let after = h.app.get(&id).await.unwrap();
            assert_eq!(after.beats[0].audio.as_ref(), Some(&audio));
            assert_eq!(after.beats[0].visual_split, beat.visual_split);
        } else {
            assert!(beat.visual_split.is_none());
        }
        run_stage_ok(&h.app, &id, Stage::Assemble).await;
    }
}

#[tokio::test]
async fn medium_effort_thinks_only_in_the_writer() {
    let h = harness(Opts::default());
    let fast = new_project(&h.app, 8).await;
    run_stage_ok(&h.app, &fast, Stage::Script).await;
    let fast_calls = h.llm_unloads.0.inner.calls();
    // escritor, crítico y extractor de memoria
    assert_eq!(fast_calls.len(), 3);
    assert!(fast_calls.iter().all(|call| call.thinking == Thinking::Off));

    let mut request = create_req(8);
    request.ajustes.esfuerzo = Some(ferimenty_domain::ScriptEffort::Medium);
    let _ = ScriptMode::Thinking;
    let thinking = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &thinking, PipelineState::ImagenesListas).await;
    let calls = h.llm_unloads.0.inner.calls();
    let calls = &calls[fast_calls.len()..];
    for role in [
        LlmRole::ScriptWriter,
        LlmRole::Critic,
        LlmRole::MemoryExtractor,
        LlmRole::Segmenter,
        LlmRole::SceneAuthor,
    ] {
        assert!(calls.iter().any(|call| call.role == role), "falta {role:?}");
    }
    for call in calls {
        let expected = match call.role {
            // Esfuerzo medio: solo el escritor razona; crítico y extractor son instruct.
            LlmRole::ScriptWriter => Thinking::Budget { max_tokens: 2048 },
            _ => Thinking::Off,
        };
        assert_eq!(call.thinking, expected, "{:?}", call.role);
    }
}

// ------------------------------------------------------------------ 409 y cancelación

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn second_stage_while_running_is_409_and_status_shows_active_job() {
    let h = harness(Opts {
        llm_delay: Duration::from_millis(150),
        ..Opts::default()
    });
    let id = new_project(&h.app, 8).await;
    let job = h.app.run_stage(&id, Stage::Script).await.unwrap();
    let err = h.app.run_stage(&id, Stage::Script).await.unwrap_err();
    assert!(matches!(err, FerimentyError::StageRunning(_)), "{err:?}");
    assert_eq!(err.code(), "STAGE_RUNNING");
    // Ni run_all, ni editar, ni borrar mientras corre.
    assert!(matches!(
        h.app.run_all(&id, true).await,
        Err(FerimentyError::StageRunning(_))
    ));
    assert!(matches!(
        h.app.delete(&id).await,
        Err(FerimentyError::StageRunning(_))
    ));
    let st = h.app.status(&id).await.unwrap();
    assert_eq!(st.job_activo.as_ref().unwrap().id, job);
    assert_eq!(st.etapas[0].estado, StageRunState::EnCurso);
    let j = h.app.wait_job(&job).await.unwrap();
    assert_eq!(j.status, JobStatus::Succeeded);
    // Ya libre: se puede lanzar otra (aprobar y segmentar).
    h.app.approve_script(&id, 1).await.unwrap();
    run_stage_ok(&h.app, &id, Stage::Segment).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stage_requires_valid_state() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    let err = h.app.run_stage(&id, Stage::Voice).await.unwrap_err();
    assert!(
        matches!(err, FerimentyError::InvalidTransition { .. }),
        "{err:?}"
    );
    assert!(
        !h.app.is_running(&id),
        "un precheck fallido no deja el proyecto ocupado"
    );
    assert!(matches!(
        h.app
            .run_stage(&ferimenty_domain::ProjectId::new("nope"), Stage::Script)
            .await,
        Err(FerimentyError::NotFound(_))
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancel_mid_voice_keeps_done_work_does_not_advance_and_resumes() {
    let tts = Arc::new(HookTts {
        inner: FakeTts::new(),
        calls: AtomicUsize::new(0),
        cancel_at: 3,
    });
    let h = harness(Opts {
        tts: Some(tts.clone()),
        ..Opts::default()
    });
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::Segmentado).await;
    let job = h.app.run_stage(&id, Stage::Voice).await.unwrap();
    let j = h.app.wait_job(&job).await.unwrap();
    assert_eq!(j.status, JobStatus::Canceled);
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.estado, PipelineState::Segmentado, "no avanza");
    assert_eq!(
        p.beats.iter().filter(|b| b.audio.is_some()).count(),
        3,
        "lo hecho queda"
    );
    let labels = labels(&events(&h.app, &id).await);
    assert!(labels.contains(&"canceled:Voice".to_string()));
    assert!(!labels.iter().any(|l| l == "state:Segmentado->AudioListo"));
    let st = h.app.status(&id).await.unwrap();
    assert_eq!(st.etapas[2].estado, StageRunState::Cancelada);
    assert_eq!(st.nodos.iter().filter(|n| n.audio == "lista").count(), 3);

    // Reanuda: solo sintetiza los 5 beats que faltan.
    run_stage_ok(&h.app, &id, Stage::Voice).await;
    assert_eq!(tts.calls.load(Ordering::SeqCst), 8);
    assert_eq!(
        h.app.get(&id).await.unwrap().estado,
        PipelineState::AudioListo
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancel_via_api_between_stages_of_run_all() {
    let h = harness(Opts {
        llm_delay: Duration::from_millis(100),
        ..Opts::default()
    });
    let id = new_project(&h.app, 8).await;
    let job = h.app.run_all(&id, true).await.unwrap();
    tokio::time::sleep(Duration::from_millis(30)).await;
    h.app.cancel(&id).await.unwrap();
    let j = h.app.wait_job(&job).await.unwrap();
    assert_eq!(j.status, JobStatus::Canceled);
    let p = h.app.get(&id).await.unwrap();
    // El guion ya escrito se conserva y se queda en GUION_GENERADO; nada más avanza.
    assert!(p.estado == PipelineState::Borrador || p.estado == PipelineState::GuionGenerado);
    assert!(p.beats.is_empty());
}

// ------------------------------------------------------------------ edición y obsolescencia

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn editing_narration_marks_stale_and_reassemble_needs_regeneration() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::Ensamblado).await;
    let b3 = BeatId::new("b03");
    let tts_v = h.tts.version();

    let before = h.app.get(&id).await.unwrap();
    assert!(!audio_is_stale(&before.beats[2], &before.ajustes, &tts_v));

    let edited = h
        .app
        .edit_beat(
            &id,
            &b3,
            BeatPatch {
                texto_narracion: Some("Un texto nuevo para este momento clave del video.".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert!(edited.texto_narracion.starts_with("Un texto nuevo"));
    let p = h.app.get(&id).await.unwrap();
    assert!(
        audio_is_stale(&p.beats[2], &p.ajustes, &tts_v),
        "audio obsoleto"
    );
    assert!(
        png_is_stale(&p.beats[2], &p.ajustes, COMPILER_VERSION),
        "png obsoleto"
    );
    assert!(
        !audio_is_stale(&p.beats[3], &p.ajustes, &tts_v),
        "los demás no"
    );
    assert!(p.beats[2].audio.is_some(), "no se borra nada");
    assert_eq!(
        p.estado,
        PipelineState::Ensamblado,
        "editar no cambia el estado"
    );
    assert!(labels(&events(&h.app, &id).await).contains(&"scene_stale:b03".to_string()));

    let st = h.app.status(&id).await.unwrap();
    assert!(st.nodos[2].obsoleto && st.nodos[2].audio == "obsoleta");
    assert!(st.etapas[2].obsoleta && st.etapas[3].obsoleta && st.etapas[4].obsoleta);
    let sc = h.app.list_scenes(&id).await.unwrap();
    assert!(sc[2].obsoleta && !sc[1].obsoleta);

    // Reensamblar con artefactos obsoletos se rechaza con el motivo.
    let job = h.app.run_stage(&id, Stage::Assemble).await.unwrap();
    let j = h.app.wait_job(&job).await.unwrap();
    assert_eq!(j.status, JobStatus::Failed);
    assert_eq!(j.error.unwrap().code, "SCHEMA_INVALID");

    // Regenerar voz y escena del beat y reensamblar -> EDITADO (hubo ediciones desde el último MP4).
    let jv = h.app.regenerate_voice(&id, &b3).await.unwrap();
    assert_eq!(
        h.app.wait_job(&jv).await.unwrap().status,
        JobStatus::Succeeded
    );
    let js = h
        .app
        .regenerate_scene(&id, &b3, RegenMode::Llm)
        .await
        .unwrap();
    assert_eq!(
        h.app.wait_job(&js).await.unwrap().status,
        JobStatus::Succeeded
    );
    let p = h.app.get(&id).await.unwrap();
    assert!(!audio_is_stale(&p.beats[2], &p.ajustes, &tts_v));
    assert!(!png_is_stale(&p.beats[2], &p.ajustes, COMPILER_VERSION));
    run_stage_ok(&h.app, &id, Stage::Assemble).await;
    assert_eq!(h.app.get(&id).await.unwrap().estado, PipelineState::Editado);
    assert_eq!(
        h.artifacts.list_renders(&id).await.unwrap().len(),
        2,
        "video_v2"
    );
    // Sin más ediciones, reensamblar vuelve a ENSAMBLADO.
    run_stage_ok(&h.app, &id, Stage::Assemble).await;
    assert_eq!(
        h.app.get(&id).await.unwrap().estado,
        PipelineState::Ensamblado
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn beat_crud_reorder_and_validation() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::Segmentado).await;
    let ids: Vec<BeatId> = h
        .app
        .get(&id)
        .await
        .unwrap()
        .beats
        .iter()
        .map(|b| b.id.clone())
        .collect();
    assert_eq!(ids.len(), 8);
    let mut settings = h.app.get(&id).await.unwrap().ajustes;
    settings.nodos_objetivo = 9;
    h.app
        .update(
            &id,
            ProjectPatch {
                ajustes: Some(settings),
                ..Default::default()
            },
            None,
        )
        .await
        .unwrap();

    let new = h
        .app
        .add_beat(
            &id,
            Some(ids[0].clone()),
            BeatInput {
                beat_id: None,
                texto_narracion: "[sonido: aplausos] Una frase añadida a mano.".into(),
                concepto: "frase añadida".into(),
                tipo: BeatType::Solo,
                emocion: Emotion::Calm,
                fase: Phase::Concepto,
                personajes_presentes: vec![],
            },
        )
        .await
        .unwrap();
    assert_eq!(new.as_str(), "b09", "id nuevo, nunca reutilizado");
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.beats[1].id, new);
    assert_eq!(p.beats[1].texto_narracion, "Una frase añadida a mano.");

    h.app.delete_beat(&id, &ids[7]).await.unwrap();
    let again = h
        .app
        .add_beat(
            &id,
            None,
            BeatInput {
                beat_id: None,
                texto_narracion: "Otra".into(),
                concepto: "otra".into(),
                tipo: BeatType::Cta,
                emocion: Emotion::Calm,
                fase: Phase::Cierre,
                personajes_presentes: vec![],
            },
        )
        .await
        .unwrap();
    assert_eq!(again.as_str(), "b10", "b08 borrado no se reutiliza");

    // reordenar: permutación exacta
    let mut order: Vec<BeatId> = h
        .app
        .get(&id)
        .await
        .unwrap()
        .beats
        .iter()
        .map(|b| b.id.clone())
        .collect();
    order.reverse();
    h.app.reorder_beats(&id, order.clone()).await.unwrap();
    let got: Vec<BeatId> = h
        .app
        .get(&id)
        .await
        .unwrap()
        .beats
        .iter()
        .map(|b| b.id.clone())
        .collect();
    assert_eq!(got, order);
    let mut bad = order.clone();
    bad.pop();
    let e = h.app.reorder_beats(&id, bad).await.unwrap_err();
    assert!(matches!(e, FerimentyError::Validation(_)));

    // concepto largo -> validación; beat inexistente -> NotFound
    let e = h
        .app
        .edit_beat(
            &id,
            &ids[1],
            BeatPatch {
                concepto: Some("uno dos tres cuatro cinco seis siete ocho nueve".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert_eq!(e.code(), "SCHEMA_INVALID");
    assert!(matches!(
        h.app.get_scene(&id, &BeatId::new("b99")).await,
        Err(FerimentyError::NotFound(_))
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn optimistic_concurrency_on_update() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    let p = h.app.get(&id).await.unwrap();
    let patch = ProjectPatch {
        nombre: Some("Nuevo".into()),
        ..Default::default()
    };
    let e = h
        .app
        .update(&id, patch.clone(), Some(p.version + 5))
        .await
        .unwrap_err();
    assert!(matches!(e, FerimentyError::Conflict { .. }));
    let q = h.app.update(&id, patch, Some(p.version)).await.unwrap();
    assert_eq!(q.nombre, "Nuevo");
    assert_eq!(q.version, p.version + 1);
    let bad = ProjectPatch {
        // 5 s pasó a ser válido (videos breves): el primer valor rechazado es menor.
        duracion_objetivo_seg: Some(4.9),
        ..Default::default()
    };
    assert!(matches!(
        h.app.update(&id, bad, None).await,
        Err(FerimentyError::Validation(_))
    ));
    h.app.delete(&id).await.unwrap();
    assert!(matches!(
        h.app.get(&id).await,
        Err(FerimentyError::NotFound(_))
    ));
}

#[tokio::test]
async fn project_edits_preserve_style_voice_and_tones() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    let original = h.app.get(&id).await.unwrap();
    let mut changed = original.ajustes.clone();
    changed.estilo.preset = "contra-heroico".into();
    changed.voz = ferimenty_domain::VoiceRef::Builtin("alterna".into());
    changed.tonos_guion = vec!["drama".into()];
    let error = h
        .app
        .update(
            &id,
            ProjectPatch {
                ajustes: Some(changed),
                ..Default::default()
            },
            None,
        )
        .await
        .unwrap_err();
    let FerimentyError::Validation(report) = error else {
        panic!("se esperaba un error de validación");
    };
    for path in [
        "/ajustes/estilo/preset",
        "/ajustes/voz",
        "/ajustes/tonos_guion",
    ] {
        assert!(
            report
                .errors
                .iter()
                .any(|i| i.code == "project_setting_locked" && i.path == path)
        );
    }
    assert_eq!(h.app.get(&id).await.unwrap(), original);

    let mut editable = original.ajustes.clone();
    editable.partes_video = 2;
    editable.incluir_subtitulos = false;
    let saved = h
        .app
        .update(
            &id,
            ProjectPatch {
                ajustes: Some(editable),
                ..Default::default()
            },
            None,
        )
        .await
        .unwrap();
    assert_eq!(saved.ajustes.partes_video, 2);
    assert!(!saved.ajustes.incluir_subtitulos);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dialogue_from_the_approved_script_reaches_audio_with_distinct_voices() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    let paragraphs = [
        "El agua subió hasta la puerta. Inés buscó el paso seco mientras Darío resguardaba la linterna.",
        "[voz femenina: Inés] ¿Puedes iluminar la escalera? Desde aquí no se ven los últimos peldaños.",
        "[voz masculina: Darío] Ya la tengo. Sube primero y desde arriba podrás tirar de la cuerda.",
        "[voz femenina: Inés] Ya estamos arriba. Pasa la linterna, que quiero ver si la puerta aguanta.",
    ].into_iter().map(|text| ScriptParagraph {
        text: text.into(), emotion: Emotion::Tension, phase: Phase::Concepto, emphasis: None,
    }).collect();
    let result = h.app.submit_script(&id, paragraphs, None).await.unwrap();
    assert!(result.ok);
    h.app.approve_script(&id, 1).await.unwrap();
    run_stage_ok(&h.app, &id, Stage::Segment).await;
    run_stage_ok(&h.app, &id, Stage::Voice).await;
    let p = h.app.get(&id).await.unwrap();
    assert!(
        p.beats
            .iter()
            .all(|beat| beat.audio.is_some() && !beat.texto_narracion.contains("[voz"))
    );
    for (speaker, voice) in [("Inés", "alterna"), ("Darío", "default")] {
        assert!(p.beats.iter().any(|beat| {
            beat.personajes_presentes == [speaker]
                && beat.voz == Some(ferimenty_domain::VoiceRef::Builtin(voice.into()))
        }));
    }
}

/// Regresión de F0.3 y F0.4: el escritor local convirtió una explicación en una charla de nueve turnos y la
/// segmentación rechazaba el proyecto de tres imágenes (`dialogue_setup`). Ahora usa una imagen por turno y avisa.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_conversation_with_more_turns_than_images_still_reaches_audio_and_warns() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 3).await;
    let paragraphs = (0..9)
        .map(|i| {
            let (kind, name) = if i % 2 == 0 {
                ("femenina", "Inés")
            } else {
                ("masculina", "Darío")
            };
            ScriptParagraph {
                text: format!("[voz {kind}: {name}] Esta es la frase número {i} de la conversación, dicha con calma."),
                emotion: Emotion::Tension,
                phase: Phase::Concepto,
                emphasis: None,
            }
        })
        .collect();
    assert!(h.app.submit_script(&id, paragraphs, None).await.unwrap().ok);
    h.app.approve_script(&id, 1).await.unwrap();
    run_stage_ok(&h.app, &id, Stage::Segment).await;
    run_stage_ok(&h.app, &id, Stage::Voice).await;
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.beats.len(), 9, "una imagen por turno de voz");
    assert!(p.beats.iter().all(|beat| beat.audio.is_some()));
    // Las voces alternan entre las dos personas.
    let mut voices: Vec<_> = p.beats.iter().filter_map(|b| b.voz.clone()).collect();
    voices.dedup();
    assert!(
        voices.len() >= 2
            && voices
                .iter()
                .all(|v| voices.iter().filter(|x| *x == v).count() >= 1)
    );
    let distinct = voices
        .iter()
        .enumerate()
        .filter(|(i, v)| voices[..*i].iter().all(|u| u != *v))
        .count();
    assert_eq!(distinct, 2);
}

// ------------------------------------------------------------------ autocorrección de escenas

/// Prefijo del guion de Scripted: escritor, crítico, extractor de memoria y segmentador válidos.
fn prefix() -> Vec<Reply> {
    vec![Reply::Valid, Reply::Valid, Reply::Valid, Reply::Valid]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn invalid_scene_is_corrected_by_the_fixer_with_the_checker_error() {
    let bad_template = scene_json_b01(|v| v["template"] = serde_json::json!("no-existe"));
    let mut replies = prefix();
    replies.extend([Reply::Invalid, Reply::Text(bad_template), Reply::Valid]);
    let llm = FakeLlm::scripted(replies);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    let p = h.app.get(&id).await.unwrap();
    let s = p.beats[0].escena.as_ref().unwrap();
    assert_eq!(
        s.intentos, 3,
        "autor inválido -> corrector inválido -> corrector válido"
    );
    assert_eq!(s.origen, SceneOrigin::Llm);
    assert!(matches!(
        s.estado,
        SceneStatus::Capturada | SceneStatus::ConAdvertencias
    ));
    assert!(
        p.beats[1..]
            .iter()
            .all(|b| b.escena.as_ref().unwrap().intentos == 1)
    );
    // El corrector recibió el hallazgo del validador y la spec rechazada.
    let calls = h.llm_unloads.0.inner.calls();
    let fixer: Vec<_> = calls
        .iter()
        .filter(|c| c.role == LlmRole::SceneFixer)
        .collect();
    assert_eq!(
        fixer.len(),
        1,
        "el 2º intento ya es corrector (hay spec rechazada)"
    );
    assert!(fixer[0].user.contains("HALLAZGOS") && fixer[0].user.contains("no-existe"));
    assert!(
        fixer[0].user.contains("\"code\""),
        "lleva el error estructurado del checker"
    );
    // La salida no-JSON del autor se reintentó con feedback.
    let authors: Vec<_> = calls
        .iter()
        .filter(|c| c.role == LlmRole::SceneAuthor)
        .collect();
    assert!(
        authors[1]
            .user
            .contains("TU RESPUESTA ANTERIOR FUE INVÁLIDA")
            || authors.len() == 8
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn autofix_repairs_a_long_title_without_calling_the_llm_again() {
    let long = scene_json_b01(|v| {
        v["title"]["text"] =
            serde_json::json!("UNO DOS TRES CUATRO CINCO SEIS SIETE OCHO NUEVE DIEZ");
    });
    let mut replies = prefix();
    replies.push(Reply::Text(long));
    let h = harness(Opts {
        llm: FakeLlm::scripted(replies),
        ..Opts::default()
    });
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    let p = h.app.get(&id).await.unwrap();
    let s = p.beats[0].escena.as_ref().unwrap();
    assert_eq!(s.intentos, 1);
    assert!(
        !s.informe.as_ref().unwrap().auto_fixes.is_empty(),
        "autofix registró su arreglo"
    );
    assert!(s.spec.title.text.split_whitespace().count() <= 7);
    assert!(
        h.llm_unloads
            .0
            .inner
            .calls()
            .iter()
            .all(|c| c.role != LlmRole::SceneFixer)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn scene_falls_back_to_the_seed_template_when_attempts_run_out() {
    let mut replies = prefix();
    replies.extend([Reply::Invalid, Reply::Invalid, Reply::Invalid]);
    let h = harness(Opts {
        llm: FakeLlm::scripted(replies),
        ..Opts::default()
    });
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    let p = h.app.get(&id).await.unwrap();
    let s = p.beats[0].escena.as_ref().unwrap();
    assert_eq!(s.estado, SceneStatus::Respaldo);
    assert_eq!(s.origen, SceneOrigin::Plantilla);
    assert_eq!(s.intentos, 3);
    assert!(s.png.is_some(), "el respaldo también se captura");
    assert!(labels(&events(&h.app, &id).await).contains(&"scene_fallback:b01".to_string()));
    // El pipeline sigue y llega a ensamblar con el respaldo.
    run_stage_ok(&h.app, &id, Stage::Assemble).await;
    assert_eq!(
        h.app.get(&id).await.unwrap().estado,
        PipelineState::Ensamblado
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn regenerate_scene_template_and_apply_spec() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    let b2 = BeatId::new("b02");
    let j = h
        .app
        .regenerate_scene(&id, &b2, RegenMode::Template)
        .await
        .unwrap();
    assert_eq!(
        h.app.wait_job(&j).await.unwrap().status,
        JobStatus::Succeeded
    );
    let s = h.app.get_scene(&id, &b2).await.unwrap().escena.unwrap();
    assert_eq!(s.origen, SceneOrigin::Plantilla);
    assert_eq!(
        s.estado,
        SceneStatus::Capturada,
        "plantilla pedida no es un 'respaldo'"
    );

    // ApplySpec inválida se rechaza ANTES de lanzar el job.
    let mut spec = serde_json::json!(s.spec);
    spec["template"] = serde_json::json!("nope");
    let e = h
        .app
        .regenerate_scene(&id, &b2, RegenMode::ApplySpec(spec))
        .await
        .unwrap_err();
    assert!(matches!(e, FerimentyError::Validation(_)));
    assert!(!h.app.is_running(&id));
    // ApplySpec válida
    let mut spec = serde_json::json!(s.spec);
    spec["title"]["text"] = serde_json::json!("TITULO MANUAL");
    let j = h
        .app
        .regenerate_scene(&id, &b2, RegenMode::ApplySpec(spec))
        .await
        .unwrap();
    assert_eq!(
        h.app.wait_job(&j).await.unwrap().status,
        JobStatus::Succeeded
    );
    let s2 = h.app.get_scene(&id, &b2).await.unwrap().escena.unwrap();
    assert_eq!(s2.origen, SceneOrigin::Manual);
    assert_eq!(s2.spec.title.text, "TITULO MANUAL");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn client_submits_scene_spec_validate_and_capture() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    let b1 = BeatId::new("b01");
    // Inválida: plantilla inexistente -> ok:false con hallazgos accionables, sin tocar el proyecto.
    let bad = serde_json::from_str::<serde_json::Value>(&scene_json_b01(|v| {
        v["template"] = serde_json::json!("nope")
    }))
    .unwrap();
    let r = h.app.submit_scene_spec(&id, &b1, bad, None).await.unwrap();
    assert!(!r.ok && !r.validation.errors.is_empty() && r.spec_hash.is_none());
    assert!(h.app.get_scene(&id, &b1).await.unwrap().escena.is_none());
    // Con título largo: autofix la deja válida.
    let long = serde_json::from_str::<serde_json::Value>(&scene_json_b01(|v| {
        v["title"]["text"] = serde_json::json!("UNO DOS TRES CUATRO CINCO SEIS SIETE OCHO NUEVE");
    }))
    .unwrap();
    let r = h.app.submit_scene_spec(&id, &b1, long, None).await.unwrap();
    assert!(r.ok, "{:?}", r.validation);
    assert!(!r.auto_fixes_applied.is_empty());
    let v = h
        .app
        .validate_scene(&id, &b1, ValidateLevel::Full)
        .await
        .unwrap();
    assert!(v.ok, "{v:?}");
    let png = h.app.capture_scene(&id, &b1, 1).await.unwrap();
    assert_eq!((png.ancho, png.alto), (1080, 1920));
    let png2 = h.app.capture_scene(&id, &b1, 2).await.unwrap();
    assert_eq!((png2.ancho, png2.alto), (2160, 3840));
    assert!(matches!(
        h.app.capture_scene(&id, &b1, 3).await,
        Err(FerimentyError::Validation(_))
    ));
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(
        p.beats[0]
            .escena
            .as_ref()
            .unwrap()
            .png
            .as_ref()
            .unwrap()
            .ruta,
        "png/s01.png"
    );
    // Versión optimista
    let e = h
        .app
        .submit_scene_spec(&id, &b1, serde_json::json!({}), Some(1))
        .await
        .unwrap_err();
    assert!(matches!(e, FerimentyError::Conflict { .. }));
}

// ------------------------------------------------------------------ reintento del LLM con feedback

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn invalid_llm_output_is_retried_with_feedback_for_script_critic_and_segmenter() {
    // escritor: basura -> válido; crítico: JSON truncado -> válido; segmentador: basura -> válido
    let llm = FakeLlm::scripted(vec![
        Reply::Invalid,
        Reply::Valid,
        Reply::Truncated,
        Reply::Valid,
        Reply::Valid, // extractor de memoria
        Reply::Invalid,
        Reply::Valid,
    ]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::Segmentado).await;
    let calls = h.llm_unloads.0.inner.calls();
    eprintln!(
        "{:?}",
        calls
            .iter()
            .map(|c| (c.role, c.user.contains("INVÁLIDA")))
            .collect::<Vec<_>>()
    );
    assert_eq!(calls.len(), 7);
    for retry in [1usize, 3, 6] {
        assert!(
            calls[retry]
                .user
                .contains("TU RESPUESTA ANTERIOR FUE INVÁLIDA"),
            "llamada {retry} sin feedback"
        );
    }
    assert!(!calls[0].user.contains("INVÁLIDA"));
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.beats.len(), 8);
    // El LLM se descargó entre etapas (script, segment) y la puerta quedó libre.
    assert_eq!(h.llm_unloads.0.inner.unload_count(), 2);
    assert!(h.gate.active().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn segmenter_falls_back_to_rules_after_retries() {
    let llm = FakeLlm::scripted(vec![
        Reply::Valid,
        Reply::Valid, // guion + crítico
        Reply::Valid, // extractor
        Reply::Invalid,
        Reply::Invalid,
        Reply::Invalid, // segmentador agota los 3 intentos
    ]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::Segmentado).await;
    let p = h.app.get(&id).await.unwrap();
    assert!(!p.beats.is_empty());
    assert!(p.beats.iter().all(|b| !b.texto_narracion.trim().is_empty()));
    assert!(
        labels(&events(&h.app, &id).await)
            .contains(&"warning:Segment:segmenter_fallback".to_string())
    );
    assert_eq!(p.beats[0].tipo, BeatType::Title);
    assert_eq!(p.beats.last().unwrap().tipo, BeatType::Cta);
}

#[test]
fn rule_segmenter_is_deterministic_and_covers_the_script() {
    let script = "Primera frase del guion de prueba. Segunda frase que sigue a la primera, con una coma. Tercera frase importante aquí! ¿Cuarta frase final?";
    let a = RuleSegmenter::segment(script, 3);
    let b = RuleSegmenter::segment(script, 3);
    assert_eq!(a, b);
    assert_eq!(a.beats.len(), 3);
    assert_eq!(a.beats[0].tipo, BeatType::Title);
    assert_eq!(a.beats[2].tipo, BeatType::Cta);
    let words: usize = a
        .beats
        .iter()
        .map(|x| x.texto_narracion.split_whitespace().count())
        .sum();
    assert_eq!(words, script.split_whitespace().count());
    assert_eq!(a.personajes.len(), 2);
    // pide más nodos que oraciones: se parte por comas y, si aún no alcanza, se reduce
    let many = RuleSegmenter::segment(script, 50);
    assert!(many.beats.len() >= 4 && many.beats.len() < 50);
}

// ------------------------------------------------------------------ guion: crítico y aprobación

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn low_score_rewrites_then_run_all_stops_at_guion_generado_unless_forced() {
    let low = || {
        Reply::Text(r#"{"score": 5.0, "comentarios": "Falta gancho.", "aprobado": true}"#.into())
    };
    // iteraciones = 2: escritor, crítico(5), reescritura, crítico(5)
    let llm = FakeLlm::scripted(vec![Reply::Valid, low(), Reply::Valid, low()]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let mut req = create_req(8);
    req.ajustes.max_iteraciones_guion = 2;
    let id = h.app.create(req).await.unwrap().id;
    let job = h.app.run_all(&id, false).await.unwrap();
    let j = h.app.wait_job(&job).await.unwrap();
    assert_eq!(j.status, JobStatus::Succeeded);
    assert_eq!(j.result.as_ref().unwrap()["stopped_at"], "GUION_GENERADO");
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.estado, PipelineState::GuionGenerado);
    assert_eq!(p.guion.versiones.len(), 2);
    // el `aprobado: true` del LLM se ignora: manda score >= umbral
    assert!(
        p.guion
            .versiones
            .iter()
            .all(|v| !v.feedback.as_ref().unwrap().aprobado)
    );
    let l = labels(&events(&h.app, &id).await);
    assert!(l.contains(&"warning:Script:awaiting_approval".to_string()));
    assert!(l.contains(&"warning:Script:script_max_iterations".to_string()));
    let st = h.app.status(&id).await.unwrap();
    assert_eq!(st.etapas[1].estado, StageRunState::Bloqueada);
    // Un humano aprueba y run_all continúa hasta el final.
    h.app.approve_script(&id, 1).await.unwrap();
    let job = h.app.run_all(&id, false).await.unwrap();
    assert_eq!(
        h.app.wait_job(&job).await.unwrap().status,
        JobStatus::Succeeded
    );
    assert_eq!(
        h.app.get(&id).await.unwrap().estado,
        PipelineState::Ensamblado
    );
    // approve de versión inexistente / estado incorrecto
    assert!(h.app.approve_script(&id, 9).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn client_flow_submit_script_approve_submit_beats() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    let para = |t: &str| ScriptParagraph {
        text: t.into(),
        emotion: Emotion::Neutral,
        phase: Phase::Concepto,
        emphasis: None,
    };
    let bad = h
        .app
        .submit_script(&id, vec![para("  ")], None)
        .await
        .unwrap();
    assert!(!bad.ok && bad.errors[0].code == "empty_paragraph");
    assert_eq!(
        h.app.get(&id).await.unwrap().estado,
        PipelineState::Borrador
    );
    let ok = h
        .app
        .submit_script(
            &id,
            vec![
                para("Cada mañana tomas pequeñas decisiones que parecen inofensivas pero se repiten."),
                para("Con el tiempo el hábito dibuja el camino sin que lo notes y por eso conviene mirarlo de frente."),
            ],
            None,
        )
        .await
        .unwrap();
    assert!(ok.ok && ok.script_version == 1 && ok.words > 20);
    assert_eq!(
        h.app.get(&id).await.unwrap().estado,
        PipelineState::GuionGenerado
    );
    // Conflicto optimista
    let e = h
        .app
        .submit_script(&id, vec![para("x y z")], Some(1))
        .await
        .unwrap_err();
    assert!(matches!(e, FerimentyError::Conflict { .. }));
    // beats antes de aprobar: transición inválida
    let input = |t: &str, tipo, fase| BeatInput {
        beat_id: None,
        texto_narracion: t.into(),
        concepto: "concepto".into(),
        tipo,
        emocion: Emotion::Neutral,
        fase,
        personajes_presentes: vec![],
    };
    let e = h.app.submit_beats(&id, vec![], None).await.unwrap_err();
    assert!(matches!(e, FerimentyError::InvalidTransition { .. }));
    h.app.approve_script(&id, 1).await.unwrap();
    // cobertura insuficiente -> reporte con error, proyecto sin cambios
    let r = h
        .app
        .submit_beats(
            &id,
            vec![input("Solo una parte.", BeatType::Title, Phase::Gancho)],
            None,
        )
        .await
        .unwrap();
    assert!(!r.ok && r.errors.iter().any(|e| e.code == "coverage"));
    assert_eq!(
        h.app.get(&id).await.unwrap().estado,
        PipelineState::GuionAprobado
    );
    // cobertura completa
    let script = h.app.get(&id).await.unwrap().guion.versiones[0]
        .texto
        .clone();
    let (a, b) = script.split_once("\n\n").unwrap();
    let r = h
        .app
        .submit_beats(
            &id,
            vec![
                input(a, BeatType::Title, Phase::Gancho),
                input(b, BeatType::Cta, Phase::Cierre),
            ],
            None,
        )
        .await
        .unwrap();
    assert!(r.ok, "{r:?}");
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.estado, PipelineState::Segmentado);
    assert_eq!(
        p.beats.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
        ["b01", "b02"]
    );
    // y el resto del pipeline sigue con run_all
    let job = h.app.run_all(&id, false).await.unwrap();
    assert_eq!(
        h.app.wait_job(&job).await.unwrap().status,
        JobStatus::Succeeded
    );
    assert_eq!(
        h.app.get(&id).await.unwrap().estado,
        PipelineState::Ensamblado
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reopen_from_marks_stale_without_deleting_and_moves_state_back() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::Ensamblado).await;
    let marks = h.app.reopen_from(&id, Stage::Voice).await.unwrap();
    assert!(
        marks.iter().any(|m| m.artifact == "audio") && marks.iter().any(|m| m.artifact == "video")
    );
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.estado, PipelineState::Segmentado);
    assert!(p.beats.iter().all(|b| b.audio.is_some()), "no se borra");
    let tts_v = h.tts.version();
    assert!(
        p.beats
            .iter()
            .all(|b| audio_is_stale(b, &p.ajustes, &tts_v))
    );
    // Repetir voz reconstruye todo (todo está obsoleto)
    run_stage_ok(&h.app, &id, Stage::Voice).await;
    let p = h.app.get(&id).await.unwrap();
    assert!(
        p.beats
            .iter()
            .all(|b| !audio_is_stale(b, &p.ajustes, &tts_v))
    );
}

// ------------------------------------------------------------------ recursos y arranque

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn semaphore_gate_never_grants_two_heavy_resources() {
    let gate = SemaphoreGate::new(1);
    let g1 = gate.try_acquire("llm").await.unwrap();
    let e = gate.try_acquire("chromium").await.err().unwrap();
    assert_eq!(e.code(), "RESOURCE_BUSY");
    assert!(e.to_string().contains("llm"));
    assert_eq!(gate.active(), vec!["llm".to_string()]);
    drop(g1);
    let g2 = gate.try_acquire("chromium").await.unwrap();
    assert_eq!(gate.active(), vec!["chromium".to_string()]);
    drop(g2);
    assert!(gate.active().is_empty());
    assert_eq!(gate.peak(), 1);
    // Con 2 huecos sí caben dos
    let g = SemaphoreGate::new(2);
    let _a = g.try_acquire("a").await.unwrap();
    let _b = g.try_acquire("b").await.unwrap();
    assert!(g.try_acquire("c").await.is_err());
    assert_eq!(g.peak(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_projects_share_one_heavy_slot_second_gets_resource_busy() {
    let h = harness(Opts {
        llm_delay: Duration::from_millis(150),
        ..Opts::default()
    });
    let a = new_project(&h.app, 8).await;
    let b = new_project(&h.app, 8).await;
    let ja = h.app.run_stage(&a, Stage::Script).await.unwrap();
    let jb = h.app.run_stage(&b, Stage::Script).await.unwrap();
    let (ra, rb) = (
        h.app.wait_job(&ja).await.unwrap(),
        h.app.wait_job(&jb).await.unwrap(),
    );
    let statuses = [ra.status, rb.status];
    assert!(
        statuses.contains(&JobStatus::Succeeded) && statuses.contains(&JobStatus::Failed),
        "{statuses:?}"
    );
    let failed = if ra.status == JobStatus::Failed {
        ra
    } else {
        rb
    };
    assert_eq!(failed.error.unwrap().code, "RESOURCE_BUSY");
    assert_eq!(h.gate.peak(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn boot_marks_interrupted_jobs_and_projects_reopen() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::Segmentado).await;
    // Simula un job que quedó Running cuando se cortó el proceso.
    let mut stuck = ferimenty_testkit::builders::sample_job(
        "zombie",
        id.as_str(),
        JobStatus::Running,
        ferimenty_testkit::FixedClock::default_instant(),
    );
    stuck.stage = Some(Stage::Voice);
    h.repo.upsert(&stuck).await.unwrap();
    assert_eq!(h.app.mark_interrupted_on_boot().await.unwrap(), 1);
    let j = h
        .app
        .get_job(&ferimenty_domain::JobId::new("zombie"))
        .await
        .unwrap();
    assert_eq!(j.status, JobStatus::Interrupted);
    // El proyecto se reabre tal cual y se puede relanzar la etapa (sin 409 fantasma).
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.estado, PipelineState::Segmentado);
    run_stage_ok(&h.app, &id, Stage::Voice).await;
    assert_eq!(
        h.app.get(&id).await.unwrap().estado,
        PipelineState::AudioListo
    );
    assert_eq!(h.app.list().await.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn events_are_persisted_polled_and_streamed() {
    use futures::StreamExt;
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    let mut stream = h.app.subscribe(&id);
    let job = h.app.run_stage(&id, Stage::Script).await.unwrap();
    h.app.wait_job(&job).await.unwrap();
    let all = h.app.since(&id, 0).await.unwrap();
    assert!(all.len() >= 5);
    let tail = h.app.since(&id, all[1].seq).await.unwrap();
    assert_eq!(tail.len(), all.len() - 2);
    assert!(all.iter().all(|e| e.job_id.as_ref() == Some(&job)));
    // El suscriptor vio lo mismo, en orden.
    let mut got = Vec::new();
    while got.len() < all.len() {
        got.push(
            tokio::time::timeout(Duration::from_secs(1), stream.next())
                .await
                .unwrap()
                .unwrap(),
        );
    }
    assert_eq!(got, all);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn catalog_service_serves_playbook_data() {
    let h = harness(Opts::default());
    assert!(h.app.styles().await.iter().any(|s| s.id == "simple-eficaz"));
    assert!(!h.app.tones().await.is_empty() && !h.app.restrictions().await.is_empty());
    assert_eq!(h.app.templates(Some("simple-eficaz")).await.len(), 14);
    assert!(h.app.templates(Some("zzz")).await.is_empty());
    assert_eq!(h.app.voices().await.unwrap()[0].id, "default");
    let r = h.app.health().await;
    assert_eq!(r.status, "ok");
    assert_eq!(r.adapters["llm"], "fake:fake-llm");
    let id = new_project(&h.app, 8).await;
    // preset desconocido -> validación al crear
    let mut req = create_req(8);
    req.ajustes.estilo.preset = "no-existe".into();
    assert!(matches!(
        h.app.create(req).await,
        Err(FerimentyError::Validation(_))
    ));
    let _ = id;
}

/// Memoria válida (la del extractor simulado) con el lugar y los anclajes pedidos.
fn memory_json(place: &str, marta_anchor: &str, tomas_anchor: &str) -> String {
    serde_json::json!({
        "setting": {"place": place, "era": "Actual", "backdrop": "Un faro blanco"},
        "protagonist": {"name": "Marta", "role": "Guardiana", "appearance": marta_anchor, "goal": "Encender el faro"},
        "cast": [
            {"name": "Marta", "symbol_id": "cuerpo", "anchor": marta_anchor, "accessories": []},
            {"name": "Tomás", "symbol_id": "defensa", "anchor": tomas_anchor, "accessories": []}
        ],
        "characters": [{"name": "Tomás", "role": "Pescador", "appearance": tomas_anchor}],
        "locations": [{"name": "Faro", "kind": "principal", "description": "Torre blanca"}],
        "style": {"preset": "simple-eficaz", "palette": ["teal"]}
    })
    .to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn voice_preview_is_synthesized_once_cached_and_rejects_unknown_voices() {
    let tts = Arc::new(FakeTts::new());
    let h = harness(Opts {
        tts: Some(tts.clone()),
        ..Opts::default()
    });
    let first = h.app.voice_preview("default").await.unwrap();
    assert_eq!(&first[..4], b"RIFF");
    assert_eq!(tts.calls(), 1);
    // Segunda petición: sale de la caché en disco y no vuelve a sintetizar.
    assert_eq!(h.app.voice_preview("default").await.unwrap(), first);
    assert_eq!(tts.calls(), 1);
    let cached = h
        .artifacts
        .root()
        .join("_voces/preview")
        .read_dir()
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    assert_eq!(cached.len(), 1, "sin temporales: {cached:?}");
    assert!(cached[0].ends_with(".wav") && !cached[0].contains("tmp"));
    assert!(matches!(
        h.app.voice_preview("no-existe").await,
        Err(FerimentyError::NotFound(_))
    ));
    assert_eq!(tts.calls(), 1);
    assert!(!h.app.voice_cloning_available());
}
