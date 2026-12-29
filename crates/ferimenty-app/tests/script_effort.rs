//! Guion por esfuerzo (contrato v8) con `FakeLlm`: flujo bajo/medio/alto, pre-gate de validadores,
//! veto del crítico, extractor de memoria tras aprobar, edición que invalida y re-extrae, extracción
//! fallida que no tumba la historia, una sola carga pesada y cancelación.

mod common;
use common::*;
use ferimenty_domain::logic::hash::script_text_hash;
use ferimenty_domain::{JobStatus, MemoryDepth, PipelineState, ProjectId, ScriptEffort, Stage};
use ferimenty_ports::*;
use ferimenty_testkit::{FakeLlm, Reply};
use serde_json::json;
use std::sync::atomic::Ordering;
use std::time::Duration;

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

/// Guion válido para 30 s (banda 69-93 palabras).
fn good_story() -> String {
    FakeLlm::valid_content(&llm_req(
        LlmRole::ScriptWriter,
        "IDEA: x\npalabras: 69-93 (objetivo 81)",
    ))
}

const NO_NAME_STORY: &str = "¿Qué ocultaba el desván de la casa vieja? La niña subió despacio y encontró una caja llena de cartas amarillas. La niña leyó la primera y sintió miedo, porque nadie le había contado esa historia. Al final guardó la caja y bajó a cenar con una sonrisa extraña, y nunca volvió a preguntar por el desván.";

fn critic(protagonista: u8, gancho: u8, comentarios: &str) -> Reply {
    Reply::Text(
        json!({"criterios":{"gancho":gancho,"protagonista":protagonista,"conflicto_apuestas":2,
        "arco":2,"cierre":2,"desarrollo":2,"ritmo_claridad":2},"comentarios":comentarios})
        .to_string(),
    )
}

async fn project_with(h: &Harness, effort: ScriptEffort) -> ProjectId {
    let mut request = create_req(8);
    request.prompt_inicial = format!("Una historia sobre {}", request.prompt_inicial);
    request.ajustes.esfuerzo = Some(effort);
    request.ajustes.max_iteraciones_guion = 5;
    request.ajustes.umbral_aprobacion_guion = 8.0;
    h.app.create(request).await.unwrap().id
}

fn roles(h: &Harness) -> Vec<LlmRole> {
    h.llm_unloads
        .0
        .inner
        .calls()
        .iter()
        .map(|c| c.role)
        .collect()
}

#[tokio::test]
async fn low_effort_writes_critiques_and_extracts_in_one_heavy_turn() {
    let h = harness(Opts::default());
    let id = h.app.create(create_req(8)).await.unwrap().id;
    let project = h.app.get(&id).await.unwrap();
    assert_eq!(project.ajustes.effective_effort(), ScriptEffort::Low);
    assert_eq!(
        project.ajustes.max_iteraciones_guion, 2,
        "política del esfuerzo"
    );
    run_stage_ok(&h.app, &id, Stage::Script).await;
    assert_eq!(
        roles(&h),
        [
            LlmRole::ScriptWriter,
            LlmRole::Critic,
            LlmRole::MemoryExtractor
        ]
    );
    let calls = h.llm_unloads.0.inner.calls();
    assert!(calls.iter().all(|c| c.thinking == Thinking::Off));
    assert_eq!(calls[2].max_tokens, 800);
    // Ritmo base 1,15: 30 s de video son 34,5 s de voz.
    assert!(calls[0].user.contains("palabras: 79-107 (objetivo 93)"));
    assert!(!calls[0].system.contains("{{"));
    assert!(!calls[0].system.contains("palabras por segundo"));
    // Una sola carga pesada: un unload y una sola tenencia de la puerta.
    assert_eq!(h.llm_unloads.0.inner.unload_count(), 1);
    assert_eq!(h.gate.peak(), 1);
    let p = h.app.get(&id).await.unwrap();
    let v = &p.guion.versiones[0];
    let c = v.continuity.as_ref().unwrap();
    assert_eq!(c.meta.text_sha256, script_text_hash(&v.texto));
    assert_eq!(c.meta.depth, MemoryDepth::Basica);
    assert_eq!(c.protagonist.name, "Marta");
    assert!(
        v.story_memory.is_some(),
        "el puente para las escenas sigue vivo"
    );
    assert_eq!(p.estado, PipelineState::GuionGenerado);
}

#[tokio::test]
async fn high_story_depth_expands_a_short_script_even_with_fast_effort() {
    let short = good_story()
        .split_whitespace()
        .take(68)
        .collect::<Vec<_>>()
        .join(" ");
    // La ampliación simulada añade párrafos enteros y se pasa del tope: se da una dentro de banda.
    let llm = FakeLlm::scripted(vec![
        Reply::Text(format!("{short}.")),
        Reply::Text(good_story()),
    ]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let mut request = create_req(8);
    request.prompt_inicial = format!("Una historia sobre {}", request.prompt_inicial);
    request.ajustes.profundidad_historia = Some(ferimenty_domain::StoryDepth::High);
    let p = h.app.create(request).await.unwrap();
    run_stage_ok(&h.app, &p.id, Stage::Script).await;
    let calls = h.llm_unloads.0.inner.calls();
    assert_eq!(calls[0].thinking, Thinking::Off);
    assert!(calls[0].user.contains("palabras: 91-108 (objetivo 101)"));
    assert!(calls[0].user.contains("una decisión con un costo"));
    assert_eq!(calls[1].role, LlmRole::ScriptWriter);
    assert!(calls[1].user.contains("Añade unas"));
    assert_eq!(calls[2].role, LlmRole::Critic);
    let p = h.app.get(&p.id).await.unwrap();
    assert_eq!(p.duracion_objetivo_seg, 30.0);
    assert_eq!(p.guion.versiones.len(), 2);
    assert!(p.guion.versiones[1].feedback.as_ref().unwrap().aprobado);
}

#[tokio::test]
async fn high_effort_caps_reasoning_per_role_and_asks_for_deep_memory() {
    let h = harness(Opts::default());
    let id = project_with(&h, ScriptEffort::High).await;
    run_stage_ok(&h.app, &id, Stage::Script).await;
    let calls = h.llm_unloads.0.inner.calls();
    assert_eq!(calls[0].thinking, Thinking::Budget { max_tokens: 4096 });
    assert_eq!(calls[1].thinking, Thinking::Budget { max_tokens: 1024 });
    assert_eq!(calls[2].role, LlmRole::MemoryExtractor);
    assert_eq!(calls[2].thinking, Thinking::Off);
    assert_eq!(calls[2].max_tokens, 2000);
    assert!(calls[1].system.contains("Antes de puntuar, razona"));
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(
        p.guion.versiones[0].continuity.as_ref().unwrap().meta.depth,
        MemoryDepth::Profunda
    );
}

#[tokio::test]
async fn medium_effort_critic_and_extractor_are_instruct() {
    let h = harness(Opts::default());
    let id = project_with(&h, ScriptEffort::Medium).await;
    run_stage_ok(&h.app, &id, Stage::Script).await;
    let thinking: Vec<_> = h
        .llm_unloads
        .0
        .inner
        .calls()
        .iter()
        .map(|c| (c.role, c.thinking))
        .collect();
    assert_eq!(
        thinking,
        [
            (LlmRole::ScriptWriter, Thinking::Budget { max_tokens: 2048 }),
            (LlmRole::Critic, Thinking::Off),
            (LlmRole::MemoryExtractor, Thinking::Off),
        ]
    );
}

#[tokio::test]
async fn validators_pre_gate_rewrites_without_calling_the_critic() {
    let llm = FakeLlm::scripted(vec![
        Reply::Text(NO_NAME_STORY.into()),
        Reply::Valid, // reescritura válida
        Reply::Valid, // crítico
    ]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let id = project_with(&h, ScriptEffort::Medium).await;
    run_stage_ok(&h.app, &id, Stage::Script).await;
    assert_eq!(
        roles(&h),
        [
            LlmRole::ScriptWriter,
            LlmRole::ScriptWriter,
            LlmRole::Critic,
            LlmRole::MemoryExtractor
        ]
    );
    let calls = h.llm_unloads.0.inner.calls();
    assert!(calls[1].user.contains("HALLAZGOS DEL PROGRAMA"));
    assert!(calls[1].user.contains("protagonista"));
    assert!(calls[1].user.contains("GUION ANTERIOR"));
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.guion.versiones.len(), 2);
    assert!(
        p.guion.versiones[0].feedback.is_none(),
        "no se gastó al crítico"
    );
    assert!(p.guion.versiones[1].feedback.as_ref().unwrap().aprobado);
    // La memoria se extrae de la versión final, no de la rechazada.
    assert!(p.guion.versiones[0].continuity.is_none());
    assert!(p.guion.versiones[1].continuity.is_some());
    let labels = labels(&events(&h.app, &id).await);
    assert!(labels.contains(&"warning:Script:sin_protagonista_nombrado".to_string()));
}

#[tokio::test]
async fn critic_veto_blocks_approval_even_with_a_high_score_and_feeds_the_rewrite() {
    let llm = FakeLlm::scripted(vec![
        Reply::Valid,
        critic(0, 2, "No hay protagonista."), // 8,0 en puntaje pero vetado
        Reply::Valid,
        critic(2, 2, "Bien."),
    ]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let id = project_with(&h, ScriptEffort::Low).await;
    run_stage_ok(&h.app, &id, Stage::Script).await;
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.guion.versiones.len(), 2);
    let first = p.guion.versiones[0].feedback.as_ref().unwrap();
    assert!(first.score >= 7.0 && !first.aprobado, "{first:?}");
    assert!(first.comentarios.contains("VETO"));
    assert!(p.guion.versiones[1].feedback.as_ref().unwrap().aprobado);
    let calls = h.llm_unloads.0.inner.calls();
    assert!(calls[2].user.contains("FEEDBACK DEL CRÍTICO") && calls[2].user.contains("VETO"));
    assert_eq!(calls[3].role, LlmRole::Critic);
}

#[tokio::test]
async fn out_of_rounds_the_last_round_is_still_evaluated_and_the_best_version_wins() {
    // Siempre sin protagonista: 2 rondas (bajo). La ronda 2 se evalúa aunque tenga errores.
    let llm = FakeLlm::scripted(vec![
        Reply::Text(NO_NAME_STORY.into()),
        Reply::Text(NO_NAME_STORY.into()),
        critic(1, 1, "Sin nombre."),
    ]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let id = h.app.create(create_req(8)).await.unwrap().id;
    run_stage_ok(&h.app, &id, Stage::Script).await;
    assert_eq!(
        roles(&h),
        [
            LlmRole::ScriptWriter,
            LlmRole::ScriptWriter,
            LlmRole::Critic,
            LlmRole::MemoryExtractor,
            LlmRole::MemoryExtractor
        ]
    );
    let p = h.app.get(&id).await.unwrap();
    assert!(!p.guion.versiones[1].feedback.as_ref().unwrap().aprobado);
    let l = labels(&events(&h.app, &id).await);
    assert!(l.contains(&"warning:Script:script_max_iterations".to_string()));
    // La memoria se intenta sobre la mejor versión evaluada; el protagonista del extractor no
    // aparece en ese texto, así que tras un reintento degrada sin tumbar la etapa.
    assert!(
        l.contains(&"warning:Script:memory_fallback".to_string()),
        "{l:?}"
    );
    assert!(
        p.guion
            .versiones
            .iter()
            .all(|v| !v.texto.is_empty() && v.continuity.is_none())
    );
}

#[tokio::test]
async fn failing_extraction_degrades_without_losing_the_story() {
    let llm = FakeLlm::scripted(vec![
        Reply::Valid,
        Reply::Valid,
        Reply::Invalid, // extractor, intento 1
        Reply::Invalid, // extractor, intento 2
    ]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let id = h.app.create(create_req(8)).await.unwrap().id;
    let job = h.app.run_stage(&id, Stage::Script).await.unwrap();
    let job = h.app.wait_job(&job).await.unwrap();
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.estado, PipelineState::GuionGenerado);
    let v = &p.guion.versiones[0];
    assert_eq!(v.texto, good_story());
    assert!(v.continuity.is_none() && v.story_memory.is_none());
    assert!(v.feedback.as_ref().unwrap().aprobado);
    let l = labels(&events(&h.app, &id).await);
    assert!(
        l.contains(&"warning:Script:memory_fallback".to_string()),
        "{l:?}"
    );
    assert_eq!(
        roles(&h)
            .iter()
            .filter(|r| **r == LlmRole::MemoryExtractor)
            .count(),
        2,
        "un reintento y se degrada"
    );
    // Aprobarla ahora vuelve a intentar la extracción (el fake ya responde bien).
    h.app.approve_script(&id, 1).await.unwrap();
    let p = h.app.get(&id).await.unwrap();
    assert!(p.guion.versiones[0].continuity.is_some());
    assert_eq!(p.estado, PipelineState::GuionAprobado);
}

#[tokio::test]
async fn a_failing_extraction_on_approval_does_not_block_the_approval() {
    let llm = FakeLlm::scripted(vec![
        Reply::Valid,
        Reply::Valid,
        Reply::Invalid,
        Reply::Invalid,
        Reply::Invalid, // aprobar: intento 1
        Reply::Invalid, // aprobar: intento 2
    ]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let id = h.app.create(create_req(8)).await.unwrap().id;
    run_stage_ok(&h.app, &id, Stage::Script).await;
    assert_eq!(
        h.app.approve_script(&id, 1).await.unwrap(),
        PipelineState::GuionAprobado
    );
    assert!(
        h.app.get(&id).await.unwrap().guion.versiones[0]
            .continuity
            .is_none()
    );
}

fn paragraphs(text: &str) -> Vec<ScriptParagraph> {
    text.split("\n\n")
        .map(|t| ScriptParagraph {
            text: t.to_string(),
            emotion: ferimenty_domain::Emotion::Neutral,
            phase: ferimenty_domain::Phase::Concepto,
            emphasis: None,
        })
        .collect()
}

#[tokio::test]
async fn an_edit_with_another_hash_is_re_extracted_on_approval_and_whitespace_is_not() {
    let h = harness(Opts::default());
    let id = h.app.create(create_req(8)).await.unwrap().id;
    run_stage_ok(&h.app, &id, Stage::Script).await;
    let before = roles(&h).len();
    let original = h.app.get(&id).await.unwrap().guion.versiones[0].clone();

    // 1. Solo espacios y saltos: mismo hash, la memoria se hereda y aprobar no llama al extractor.
    let spaced = original.texto.replace("\n\n", "  \n\n\n\n");
    let report = h
        .app
        .submit_script(&id, paragraphs(&spaced.replace("\n\n\n\n", "\n\n")), None)
        .await
        .unwrap();
    assert!(report.ok && report.script_version == 2);
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(
        script_text_hash(&p.guion.versiones[1].texto),
        script_text_hash(&original.texto)
    );
    assert_eq!(p.guion.versiones[1].continuity, original.continuity);
    h.app.approve_script(&id, 2).await.unwrap();
    assert_eq!(roles(&h).len(), before, "no se volvió a extraer");

    // 2. Edición real: nace sin memoria; al aprobar se re-extrae y el hash coincide con el texto.
    h.app.reopen_from(&id, Stage::Script).await.unwrap();
    let edited = format!(
        "{}\n\nMarta miró el faro una última vez y sonrió, porque la isla seguía en pie.",
        original.texto
    );
    let report = h
        .app
        .submit_script(&id, paragraphs(&edited), None)
        .await
        .unwrap();
    assert!(report.ok && report.script_version == 3);
    let p = h.app.get(&id).await.unwrap();
    assert!(p.guion.versiones[2].continuity.is_none());
    h.app.approve_script(&id, 3).await.unwrap();
    assert_eq!(
        roles(&h)[before..],
        [LlmRole::MemoryExtractor],
        "una re-extracción automática"
    );
    let p = h.app.get(&id).await.unwrap();
    let v = &p.guion.versiones[2];
    assert_eq!(
        v.continuity.as_ref().unwrap().meta.text_sha256,
        script_text_hash(&v.texto)
    );
    assert_eq!(v.texto, edited, "el extractor no modifica el texto");
    let l = labels(&events(&h.app, &id).await);
    assert!(l.contains(&"warning:Script:memory_stale".to_string()));
}

#[tokio::test]
async fn manual_refresh_re_extracts_the_visible_version_without_touching_the_text() {
    let memory = json!({
        "setting": {"place": "Isla nueva", "era": "Actual", "backdrop": "Faro"},
        "protagonist": {"name": "Marta", "role": "Guardiana", "appearance": "Chaqueta roja", "goal": "Proteger el faro"},
        "cast": [{"name": "Marta", "symbol_id": "cuerpo", "anchor": "Chaqueta roja", "accessories": []}],
        "locations": [{"name": "Faro", "kind": "principal", "description": "Torre blanca"}],
        "style": {"preset": "simple-eficaz", "palette": ["teal"]}
    });
    let llm = FakeLlm::scripted(vec![
        Reply::Valid,
        Reply::Valid,
        Reply::Valid,
        Reply::Text(memory.to_string()),
    ]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let id = h.app.create(create_req(8)).await.unwrap().id;
    run_stage_ok(&h.app, &id, Stage::Script).await;
    let before = h.app.get(&id).await.unwrap().guion.versiones[0].clone();
    let job = h.app.refresh_memory(&id, None).await.unwrap();
    let job = h.app.wait_job(&job).await.unwrap();
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    let after = h.app.get(&id).await.unwrap().guion.versiones[0].clone();
    assert_eq!(after.texto, before.texto);
    assert_eq!(
        after.story_memory.as_ref().unwrap().setting.place,
        "Isla nueva"
    );
    assert_eq!(
        after.continuity.as_ref().unwrap().protagonist.appearance,
        "Chaqueta roja"
    );
    // Inexistente: 404 antes de lanzar nada.
    assert!(h.app.refresh_memory(&id, Some(9)).await.is_err());
    assert_eq!(h.llm_unloads.0.inner.unload_count(), 2);
}

#[tokio::test]
async fn cancelling_after_the_critic_keeps_the_version_and_skips_the_extractor() {
    let h = harness(Opts {
        cancel_after: Some(LlmRole::Critic),
        ..Opts::default()
    });
    let id = h.app.create(create_req(8)).await.unwrap().id;
    let job = h.app.run_stage(&id, Stage::Script).await.unwrap();
    let job = h.app.wait_job(&job).await.unwrap();
    assert_eq!(job.status, JobStatus::Canceled);
    assert_eq!(roles(&h), [LlmRole::ScriptWriter, LlmRole::Critic]);
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.estado, PipelineState::GuionGenerado);
    assert_eq!(p.guion.versiones.len(), 1);
    assert!(p.guion.versiones[0].feedback.is_some());
    assert!(p.guion.versiones[0].continuity.is_none());
    assert_eq!(h.llm_unloads.0.inner.unload_count(), 1);
    assert!(h.gate.active().is_empty());
}

#[tokio::test]
async fn the_soft_time_budget_stops_rewriting_with_a_warning() {
    let llm = FakeLlm::scripted(vec![
        Reply::Text(NO_NAME_STORY.into()),
        critic(1, 1, "Flojo."),
    ]);
    let h = harness(Opts {
        llm,
        script_time_budget: Some(Duration::ZERO),
        ..Opts::default()
    });
    let id = project_with(&h, ScriptEffort::Medium).await;
    run_stage_ok(&h.app, &id, Stage::Script).await;
    let l = labels(&events(&h.app, &id).await);
    assert!(
        l.contains(&"warning:Script:script_time_budget".to_string()),
        "{l:?}"
    );
    assert_eq!(roles(&h)[..2], [LlmRole::ScriptWriter, LlmRole::Critic]);
    assert_eq!(h.app.get(&id).await.unwrap().guion.versiones.len(), 1);
}

#[tokio::test]
async fn run_all_approves_only_what_the_critic_and_validators_accept() {
    let llm = FakeLlm::scripted(vec![
        Reply::Valid,
        critic(2, 0, "Gancho flojo."), // veto por gancho
        Reply::Valid,
        critic(2, 0, "Sigue flojo."),
    ]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let id = h.app.create(create_req(8)).await.unwrap().id;
    let job = h.app.run_all(&id, false).await.unwrap();
    let job = h.app.wait_job(&job).await.unwrap();
    assert_eq!(job.status, JobStatus::Succeeded);
    assert_eq!(job.result.as_ref().unwrap()["stopped_at"], "GUION_GENERADO");
    assert_eq!(h.alive.captures.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_writer_that_insists_on_too_many_words_gets_a_trimmed_version() {
    let long = "Una idea pequeña cambia los hábitos de la casa. ".to_string()
        + &"Luego la tarde sigue tranquila y sin ninguna novedad. ".repeat(20);
    let llm = FakeLlm::scripted(vec![
        Reply::Text(long.clone()),
        Reply::Text(long.clone()),
        critic(2, 2, "Bien."),
    ]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let mut request = create_req(8);
    // 15 s: por encima del tramo que además se compara con la idea.
    request.duracion_objetivo_seg = 15.0;
    let id = h.app.create(request).await.unwrap().id;
    run_stage_ok(&h.app, &id, Stage::Script).await;
    let p = h.app.get(&id).await.unwrap();
    let versions = &p.guion.versiones;
    assert_eq!(versions.len(), 3);
    assert_eq!(versions[1].texto, long.trim());
    assert!(versions[2].texto.starts_with("Una idea pequeña"));
    assert!(versions[2].texto.split_whitespace().count() <= 61);
    let l = labels(&events(&h.app, &id).await);
    assert!(
        l.contains(&"warning:Script:script_trimmed".to_string()),
        "{l:?}"
    );
}

/// Proyecto de 5 s con una idea propia y las respuestas del modelo local en orden.
async fn brief_run(idea: &str, seconds: f32, replies: Vec<Reply>) -> (Harness, ProjectId) {
    let h = harness(Opts {
        llm: FakeLlm::scripted(replies),
        ..Opts::default()
    });
    let mut request = create_req(8);
    request.prompt_inicial = idea.into();
    request.duracion_objetivo_seg = seconds;
    let id = h.app.create(request).await.unwrap().id;
    run_stage_ok(&h.app, &id, Stage::Script).await;
    (h, id)
}

fn said(text: &str) -> Reply {
    Reply::Text(text.into())
}

fn writer_calls(h: &Harness) -> usize {
    roles(h)
        .into_iter()
        .filter(|r| *r == LlmRole::ScriptWriter)
        .count()
}

#[tokio::test]
async fn brief_local_scripts_keep_consequences_and_drop_inventions() {
    // Una consecuencia natural se conserva sin más llamadas.
    let melt = "El helado al sol se derrite despacio y gotea en un charco.";
    let (h, id) = brief_run(
        "un helado al sol",
        5.0,
        vec![said(melt), critic(2, 2, "Bien.")],
    )
    .await;
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.guion.versiones.len(), 1);
    assert_eq!(p.guion.versiones[0].texto, melt);
    assert_eq!(writer_calls(&h), 1);

    // Un suceso ajeno en medio se quita sin llamar otra vez.
    let (h, id) = brief_run(
        "un abuelo lanza un avión de papel",
        5.0,
        vec![
            said("El abuelo lanza el avión de papel con fuerza. Suena una campana. El avión de papel planea muy lejos."),
            critic(2, 2, "Bien."),
        ],
    )
    .await;
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(
        p.guion.versiones.last().unwrap().texto,
        "El abuelo lanza el avión de papel con fuerza. El avión de papel planea muy lejos."
    );
    assert_eq!(writer_calls(&h), 1);

    // Si el invento es el final, se pide otro intento en vez de entregar un guion sin cierre.
    let fixed = "Dos carritos de juguete chocan de frente y sueltan humo.";
    let (h, id) = brief_run(
        "dos carritos de juguete chocan",
        5.0,
        vec![
            said("Dos carritos de juguete chocan de frente con mucha fuerza. Llega un perro."),
            critic(2, 2, "Bien."),
            said(fixed),
        ],
    )
    .await;
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.guion.versiones.last().unwrap().texto, fixed);
    assert_eq!(writer_calls(&h), 2);
}

#[tokio::test]
async fn long_local_scripts_and_scripts_written_by_others_are_left_alone() {
    // 30 s: el desarrollo que la idea no dice es legítimo.
    let long = "¿Qué esconde el desván? Nora encuentra una brújula vieja. Nora la limpia con la manga y la aguja gira sola. Baja corriendo, cruza el huerto de manzanos rojos y sigue la flecha hasta el pozo. Allí aparecen tres cartas atadas con una cinta azul. Su abuela las lee en voz baja, sonríe y le cuenta quién las escribió hace muchos años. Desde esa tarde Nora guarda la brújula junto a su cama, por si vuelve a moverse.";
    let (h, id) = brief_run(
        "una niña encuentra una brújula",
        30.0,
        vec![said(long), critic(2, 2, "Bien.")],
    )
    .await;
    let p = h.app.get(&id).await.unwrap();
    assert!(p.guion.versiones.iter().all(|v| v.texto == long));

    // El texto que entrega una persona o una IA externa no se toca, aunque añada cosas.
    let theirs = "Sergio pincha tres globos morados. El perro queda manchado.";
    let report = h
        .app
        .submit_script(&id, paragraphs(theirs), None)
        .await
        .unwrap();
    assert!(report.ok, "{:?}", report.errors);
    h.app
        .approve_script(&id, report.script_version)
        .await
        .unwrap();
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.guion.approved_version().unwrap().texto, theirs);
}
