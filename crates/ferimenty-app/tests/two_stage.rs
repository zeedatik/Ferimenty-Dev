//! Autoría de escenas en dos etapas (contrato v7): director -> autor con el mismo modelo y la misma
//! carga pesada, validación Rust de cada etapa, reintentos acotados, respaldo y persistencia.

mod common;
use common::*;
use ferimenty_domain::{
    BeatId, JobStatus, PipelineState, SceneAuthoring, SceneOrigin, SceneStatus, ShotKind, Stage,
};
use ferimenty_ports::*;
use ferimenty_testkit::{FakeLlm, Reply};
use serde_json::{Value, json};

fn req(role: LlmRole, user: &str) -> ChatRequest {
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
fn spec_b01(edit: impl FnOnce(&mut Value)) -> String {
    let mut v: Value = serde_json::from_str(&FakeLlm::valid_content(&req(
        LlmRole::SceneAuthor,
        "beat_id: b01\ntipo: title\naspecto: 9:16",
    )))
    .unwrap();
    edit(&mut v);
    v.to_string()
}

/// Guion, crítico y segmentador con salida válida antes de las escenas.
fn prefix() -> Vec<Reply> {
    vec![Reply::Valid, Reply::Valid, Reply::Valid, Reply::Valid]
}

async fn two_stage(
    llm: FakeLlm,
    cancel_after: Option<LlmRole>,
) -> (Harness, ferimenty_domain::ProjectId) {
    let h = harness(Opts {
        llm,
        cancel_after,
        ..Opts::default()
    });
    let mut request = create_req(8);
    request.ajustes.scene_authoring = SceneAuthoring::TwoStage;
    request.ajustes.tonos_guion = vec!["suspenso".into()];
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    (h, id)
}

fn scene_roles(h: &Harness, from: usize) -> Vec<LlmRole> {
    h.llm_unloads.0.inner.calls()[from..]
        .iter()
        .map(|c| c.role)
        .collect()
}

#[tokio::test]
async fn happy_path_writes_a_direction_then_a_spec_with_one_heavy_load() {
    let (h, id) = two_stage(FakeLlm::new(), None).await;
    let before = h.llm_unloads.0.inner.call_count();
    let unloads = h.llm_unloads.0.inner.unload_count();
    run_stage_ok(&h.app, &id, Stage::Scenes).await;

    let roles = scene_roles(&h, before);
    // 8 escenas: director y autor; las que piden un objeto de la biblioteca que la spec no trae
    // (p. ej. el faro de b01) añaden UN reintento del autor por cobertura (contrato v13).
    let directors = roles
        .iter()
        .filter(|r| **r == LlmRole::SceneDirector)
        .count();
    assert_eq!(directors, 8);
    assert!(roles.len() >= 16 && roles.len() <= 24, "{}", roles.len());
    assert_eq!(roles[0], LlmRole::SceneDirector);
    assert_eq!(
        h.llm_unloads.0.inner.unload_count(),
        unloads + 1,
        "una sola carga y una descarga"
    );
    assert_eq!(
        h.alive.violations.load(std::sync::atomic::Ordering::SeqCst),
        0
    );

    let p = h.app.get(&id).await.unwrap();
    let calls = h.llm_unloads.0.inner.calls();
    let director = &calls[before];
    assert!(director.system.contains("director de escena"));
    assert!(
        director
            .user
            .contains("tono de la historia: suspenso — Anticipación constante"),
        "{}",
        director.user
    );
    assert!(director.user.contains("simple-eficaz"));
    let author = &calls[before + 1];
    assert!(author.system.contains("SOLO la `SceneSpec`"));
    assert!(author.user.contains("DIRECCIÓN ACEPTADA"));
    assert!(author.user.contains("beat_id: b01"));
    for beat in &p.beats {
        let scene = beat.escena.as_ref().unwrap();
        assert!(scene.intentos <= 2, "{}: {}", beat.id, scene.intentos);
        assert_eq!(scene.origen, SceneOrigin::Llm);
        let d = scene.direction.as_ref().unwrap();
        assert_eq!(
            d.title.as_deref(),
            Some(scene.spec.title.text.as_str()),
            "título impuesto"
        );
        assert!(d.brief_hash.as_deref().is_some_and(|h| h.len() == 64));
        // Contrato v10: el director deja la acción visual resuelta y el prompt de la imagen.
        let va = d.visual_action.as_ref().expect("visual_action");
        assert!(!va.verb.is_empty() && !va.must_show.is_empty() && !va.resolved.is_empty());
        assert!(ferimenty_playbook::fidelity::image_prompt(d).is_some());
        assert!(matches!(
            scene.estado,
            SceneStatus::Capturada | SceneStatus::ConAdvertencias
        ));
    }
}

#[tokio::test]
async fn invalid_direction_is_retried_with_structured_findings() {
    let mut replies = prefix();
    replies.push(Reply::Invalid);
    let (h, id) = two_stage(FakeLlm::scripted(replies), None).await;
    let before = h.llm_unloads.0.inner.call_count();
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    let roles = scene_roles(&h, before);
    assert_eq!(
        roles[..3],
        [
            LlmRole::SceneDirector,
            LlmRole::SceneDirector,
            LlmRole::SceneAuthor
        ]
    );
    let retry = &h.llm_unloads.0.inner.calls()[before + 1];
    assert!(retry.user.contains("HALLAZGOS DE UN INTENTO ANTERIOR"));
    assert!(retry.user.contains("direction_schema"));
    let p = h.app.get(&id).await.unwrap();
    let first = p.beats[0].escena.as_ref().unwrap();
    assert_eq!(
        first.intentos, 3,
        "un reintento de la etapa 1 cuenta como intento (más el de cobertura de b01)"
    );
    assert_eq!(first.origen, SceneOrigin::Llm);
    assert!(first.direction.as_ref().unwrap().title.is_some());
}

#[tokio::test]
async fn invalid_spec_is_fixed_by_stage_two_without_repeating_stage_one() {
    let mut replies = prefix();
    replies.extend([
        Reply::Valid,
        Reply::Text(spec_b01(|v| v["template"] = json!("no-existe"))),
    ]);
    let (h, id) = two_stage(FakeLlm::scripted(replies), None).await;
    let before = h.llm_unloads.0.inner.call_count();
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    let roles = scene_roles(&h, before);
    assert_eq!(
        roles[..3],
        [
            LlmRole::SceneDirector,
            LlmRole::SceneAuthor,
            LlmRole::SceneFixer
        ]
    );
    let fixer = &h.llm_unloads.0.inner.calls()[before + 2];
    assert!(fixer.user.contains("CANDIDATO ACTUAL") && fixer.user.contains("HALLAZGOS"));
    assert!(
        fixer.user.contains("DIRECCIÓN ACEPTADA"),
        "la corrección conserva la dirección"
    );
    let p = h.app.get(&id).await.unwrap();
    let first = p.beats[0].escena.as_ref().unwrap();
    assert_eq!((first.intentos, first.origen), (3, SceneOrigin::Llm));
    assert!(first.direction.is_some());
}

#[tokio::test]
async fn direction_that_never_validates_degrades_to_single_and_then_to_the_template() {
    let mut replies = prefix();
    replies.extend(std::iter::repeat_n(Reply::Invalid, 4));
    let (h, id) = two_stage(FakeLlm::scripted(replies), None).await;
    let before = h.llm_unloads.0.inner.call_count();
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    let roles = scene_roles(&h, before);
    assert_eq!(
        roles[..4],
        [
            LlmRole::SceneDirector,
            LlmRole::SceneDirector,
            LlmRole::SceneAuthor,
            LlmRole::SceneAuthor
        ]
    );
    let p = h.app.get(&id).await.unwrap();
    let first = p.beats[0].escena.as_ref().unwrap();
    assert_eq!(first.origen, SceneOrigin::Plantilla);
    assert_eq!(first.estado, SceneStatus::Respaldo);
    assert!(first.direction.is_none());
    let evs = labels(&events(&h.app, &id).await);
    assert!(evs.contains(&"warning:Scenes:direction_degraded".to_string()));
    assert!(evs.contains(&"scene_fallback:b01".to_string()));
    let second = p.beats[1].escena.as_ref().unwrap();
    assert_eq!(
        second.origen,
        SceneOrigin::Llm,
        "las demás escenas siguen en dos etapas"
    );
    assert!(second.direction.as_ref().unwrap().title.is_some());
}

#[tokio::test]
async fn cancelling_between_the_stages_stops_before_the_author_and_saves_nothing() {
    let (h, id) = two_stage(FakeLlm::new(), Some(LlmRole::SceneDirector)).await;
    let before = h.llm_unloads.0.inner.call_count();
    let unloads = h.llm_unloads.0.inner.unload_count();
    let job = h.app.run_stage(&id, Stage::Scenes).await.unwrap();
    let j = h.app.wait_job(&job).await.unwrap();
    assert_eq!(j.status, JobStatus::Canceled);
    assert_eq!(scene_roles(&h, before), [LlmRole::SceneDirector]);
    assert_eq!(
        h.llm_unloads.0.inner.unload_count(),
        unloads + 1,
        "descarga aun cancelada"
    );
    assert_eq!(
        h.alive.captures.load(std::sync::atomic::Ordering::SeqCst),
        0
    );
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.estado, PipelineState::AudioListo);
    assert!(p.beats.iter().all(|b| b.escena.is_none()));
}

#[tokio::test]
async fn single_mode_is_unchanged_and_never_calls_the_director() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    assert_eq!(
        h.app.get(&id).await.unwrap().ajustes.scene_authoring,
        SceneAuthoring::Single
    );
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    let calls = h.llm_unloads.0.inner.calls();
    assert!(!calls.iter().any(|c| c.role == LlmRole::SceneDirector));
    assert!(
        calls
            .iter()
            .filter(|c| c.role == LlmRole::SceneAuthor)
            .all(|c| c.user.starts_with("beat_id: b"))
    );
}

#[tokio::test]
async fn brief_view_shows_context_direction_and_flags_a_stale_direction() {
    let (h, id) = two_stage(FakeLlm::new(), None).await;
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    let b01 = BeatId::new("b01");
    let view = h
        .app
        .scene_brief(&id, &b01, ShotKind::Single)
        .await
        .unwrap();
    assert_eq!(view.scene_authoring, SceneAuthoring::TwoStage);
    assert_eq!(view.brief.tone[0].id, "suspenso");
    assert_eq!(view.brief.beat.id, "b01");
    assert!(view.direction.is_some() && !view.direction_stale);
    assert_eq!(
        view.direction.unwrap().brief_hash.as_deref(),
        Some(view.brief.hash.as_str())
    );

    // Cambiar el formato modifica el contexto y deja obsoleta la dirección guardada.
    let mut patch = ProjectPatch::default();
    let mut ajustes = h.app.get(&id).await.unwrap().ajustes;
    ajustes.estilo.aspecto = ferimenty_domain::Aspect::Square;
    patch.ajustes = Some(ajustes);
    h.app.update(&id, patch, None).await.unwrap();
    let view = h
        .app
        .scene_brief(&id, &b01, ShotKind::Single)
        .await
        .unwrap();
    assert!(view.direction_stale);
    assert_eq!(view.brief.tone[0].id, "suspenso");
    assert_eq!(view.brief.canvas.aspect, "1:1");
    assert!(
        h.app.scene_brief(&id, &b01, ShotKind::After).await.is_err(),
        "sin corte no hay segundo plano"
    );
    assert!(
        h.app
            .scene_brief(&id, &BeatId::new("b99"), ShotKind::Single)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn regenerating_a_scene_feeds_the_previous_findings_to_the_director() {
    let (h, id) = two_stage(FakeLlm::new(), None).await;
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    // Un aviso real del informe de la escena entra como hallazgo previo.
    let b01 = BeatId::new("b01");
    let mut p = h.app.get(&id).await.unwrap();
    p.beats[0]
        .escena
        .as_mut()
        .unwrap()
        .informe
        .as_mut()
        .unwrap()
        .warnings
        .push(ferimenty_domain::ValidationIssue {
            code: "low_contrast".into(),
            path: "/bg/token".into(),
            message: "contraste bajo".into(),
            hint: Some("cambia el fondo".into()),
            fix: None,
        });
    h.repo.save(&p, p.version).await.unwrap();
    let before = h.llm_unloads.0.inner.call_count();
    let job = h
        .app
        .regenerate_scene(&id, &b01, RegenMode::Llm)
        .await
        .unwrap();
    assert_eq!(
        h.app.wait_job(&job).await.unwrap().status,
        JobStatus::Succeeded
    );
    let director = &h.llm_unloads.0.inner.calls()[before];
    assert_eq!(director.role, LlmRole::SceneDirector);
    assert!(director.user.contains("low_contrast"), "{}", director.user);
}

#[tokio::test]
async fn a_missing_drawable_object_gets_one_targeted_retry_and_then_a_deterministic_composition() {
    let (h, id) = two_stage(FakeLlm::new(), None).await;
    let before = h.llm_unloads.0.inner.call_count();
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    let calls = h.llm_unloads.0.inner.calls();
    // b01 («la linterna del faro»): el director pide el faro y el autor del fake no lo dibuja
    let retry = calls[before..]
        .iter()
        .find(|c| c.user.contains("coverage_missing") && c.user.contains("beat_id: b01"))
        .expect("un reintento con el mensaje de cobertura");
    assert!(retry.user.contains("falta: ") && retry.user.contains("ic-building-lighthouse"));
    assert_eq!(
        calls[before..]
            .iter()
            .filter(|c| c.user.contains("coverage_missing") && c.user.contains("beat_id: b01"))
            .count(),
        1,
        "un solo reintento por cobertura"
    );
    // como el fake repite la misma spec, Rust compone el elemento y lo deja anotado
    let p = h.app.get(&id).await.unwrap();
    let b01 = p.beats[0].escena.as_ref().unwrap();
    assert!(
        b01.spec
            .props
            .iter()
            .any(|p| p.id == "ic-building-lighthouse"),
        "{:?}",
        b01.spec.props
    );
    let report = b01.informe.as_ref().unwrap();
    assert!(report.warnings.iter().any(|w| w.code == "coverage_imposed"));
}

/// FI.1.1: con la traza activa, cada llamada de las escenas queda atribuida a su plano y el texto
/// guardado es el que recibió el LLM (no cambia el comportamiento: mismo número de llamadas).
#[tokio::test]
async fn llm_trace_attributes_scene_calls_to_their_beat() {
    let dir = tempfile::tempdir().unwrap();
    let h = harness(Opts {
        trace_dir: Some(dir.path().to_path_buf()),
        ..Opts::default()
    });
    let mut request = create_req(3);
    request.ajustes.scene_authoring = SceneAuthoring::TwoStage;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    let before = h.llm_unloads.0.inner.call_count();
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    let received = h.llm_unloads.0.inner.calls()[before..].to_vec();

    let traced: Vec<Value> = std::fs::read_to_string(dir.path().join("llm-trace.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let scenes: Vec<&Value> = traced
        .iter()
        .filter(|l| {
            matches!(
                l["role"].as_str(),
                Some("scene_director" | "scene_author" | "scene_fixer")
            )
        })
        .collect();
    assert_eq!(
        scenes.len(),
        received.len(),
        "una línea por llamada de escena"
    );
    for (line, call) in scenes.iter().zip(&received) {
        assert_eq!(line["request"]["system"], call.system);
        assert_eq!(line["request"]["user"], call.user);
        assert_eq!(line["scope_source"], "scope", "{line}");
        assert!(line["scope"].as_str().unwrap().starts_with('b'));
    }
}
