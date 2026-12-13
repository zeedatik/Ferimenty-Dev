//! Densidad de escenas (contrato v15): el segmentador recibe la cantidad como objetivo exacto, un
//! reintento con retroalimentación puntual, ajuste determinista y propagación a escenas y estado.

mod common;
use common::*;
use ferimenty_domain::logic::density::joined_narration;
use ferimenty_domain::{PipelineState, Project, ProjectId, SceneDensity};
use ferimenty_ports::*;
use ferimenty_testkit::{FakeLlm, Reply};

fn req(nodos: u32, densidad: Option<SceneDensity>) -> CreateProject {
    let mut r = create_req(nodos);
    r.ajustes.densidad = densidad;
    r
}

async fn project_with(h: &Harness, r: CreateProject) -> ProjectId {
    h.app.create(r).await.unwrap().id
}

fn chat(role: LlmRole, user: &str) -> ChatRequest {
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

/// Respuestas hasta el segmentador (escritor, crítico, memoria) y la del segmentador con `counts`
/// nodos cada una, como un LLM que no respeta la cantidad.
fn scripted(counts: &[u32]) -> (FakeLlm, Vec<String>) {
    let script = FakeLlm::valid_content(&chat(
        LlmRole::ScriptWriter,
        "IDEA: x\nduracion_objetivo: 30 s\npalabras: 69-93 (objetivo 81)\n",
    ));
    let mut replies = vec![Reply::Text(script.clone()), Reply::Valid, Reply::Valid];
    let mut texts = Vec::new();
    for count in counts {
        let content = FakeLlm::valid_content(&chat(
            LlmRole::Segmenter,
            &format!("nodos_objetivo: {count}\nGUION:\n{script}"),
        ));
        texts.push(content.clone());
        replies.push(Reply::Text(content));
    }
    (FakeLlm::scripted(replies), texts)
}

fn narration_of(json: &str) -> String {
    let v: serde_json::Value = serde_json::from_str(json).unwrap();
    v["nodos"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|n| n["texto_narracion"].as_str().unwrap().split_whitespace())
        .collect::<Vec<_>>()
        .join(" ")
}

async fn segmenter_calls(h: &Harness) -> Vec<ChatRequest> {
    h.llm_unloads
        .0
        .inner
        .calls()
        .into_iter()
        .filter(|c| c.role == LlmRole::Segmenter)
        .collect()
}

async fn warnings(h: &Harness, id: &ProjectId) -> Vec<String> {
    labels(&events(&h.app, id).await)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_mode_yields_the_exact_number_of_beats_and_pngs() {
    // 30 s: ritmo 2 s = 15, ritmo 6 s = 5; automático = 4..=12 (el fake devuelve el punto medio).
    let cases: Vec<(&str, CreateProject, std::ops::RangeInclusive<usize>)> = vec![
        ("cantidad 4", req(4, Some(SceneDensity::Cantidad)), 4..=4),
        (
            "cantidad 12",
            req(12, Some(SceneDensity::Cantidad)),
            12..=12,
        ),
        ("cantidad 3", req(3, Some(SceneDensity::Cantidad)), 3..=3),
        (
            "ritmo 2 s",
            req(8, Some(SceneDensity::Ritmo { segundos: 2.0 })),
            15..=15,
        ),
        (
            "ritmo 6 s",
            req(8, Some(SceneDensity::Ritmo { segundos: 6.0 })),
            5..=5,
        ),
        ("automático", req(8, Some(SceneDensity::Automatico)), 4..=12),
        ("sin modo (nuevo)", req(6, None), 6..=6),
    ];
    for (name, request, expected) in cases {
        let h = harness(Opts::default());
        let id = project_with(&h, request).await;
        advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
        let p = h.app.get(&id).await.unwrap();
        assert!(
            expected.contains(&p.beats.len()),
            "{name}: {} beats",
            p.beats.len()
        );
        let pngs = p
            .beats
            .iter()
            .filter(|b| b.escena.as_ref().is_some_and(|s| s.png.is_some()))
            .count();
        assert_eq!(pngs, p.beats.len(), "{name}: un PNG por beat");
        assert_eq!(
            p.planned_image_count(),
            p.beats.len(),
            "{name}: sin segundos planos"
        );
        assert!(
            p.planned_image_count() <= p.ajustes.nodos_objetivo as usize,
            "{name}"
        );
        assert!(p.beats.iter().all(|b| !b.texto_narracion.trim().is_empty()));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wrong_count_gets_one_retry_with_pointed_feedback() {
    let (llm, _) = scripted(&[6]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let id = project_with(&h, req(8, Some(SceneDensity::Cantidad))).await;
    advance_to(&h.app, &id, PipelineState::Segmentado).await;
    assert_eq!(h.app.get(&id).await.unwrap().beats.len(), 8);
    let calls = segmenter_calls(&h).await;
    assert_eq!(calls.len(), 2, "una llamada y UN reintento");
    assert!(calls[0].user.contains("modo_densidad: exacto"));
    assert!(calls[0].user.contains("EXACTAMENTE 8"));
    assert!(
        calls[1]
            .user
            .contains("te faltan 2 beats: devolviste 6 y se piden EXACTAMENTE 8")
    );
    assert!(
        !warnings(&h, &id)
            .await
            .contains(&"warning:Segment:segment_count_adjusted".to_string())
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn still_wrong_after_the_retry_is_adjusted_in_code_keeping_the_text() {
    for (first, second, target) in [(6, 10, 8u32), (5, 4, 7), (14, 13, 9)] {
        let (llm, texts) = scripted(&[first, second]);
        let h = harness(Opts {
            llm,
            ..Opts::default()
        });
        let id = project_with(&h, req(target, Some(SceneDensity::Cantidad))).await;
        advance_to(&h.app, &id, PipelineState::Segmentado).await;
        let p: Project = h.app.get(&id).await.unwrap();
        assert_eq!(p.beats.len() as u32, target, "{first}/{second} -> {target}");
        assert_eq!(segmenter_calls(&h).await.len(), 2);
        assert!(
            warnings(&h, &id)
                .await
                .contains(&"warning:Segment:segment_count_adjusted".to_string())
        );
        // El texto del guion no cambia: la narración concatenada tiene el mismo contenido que la del LLM.
        let reference =
            if (first as i64 - target as i64).abs() >= (second as i64 - target as i64).abs() {
                &texts[1]
            } else {
                &texts[0]
            };
        assert_eq!(joined_narration(&p.beats), narration_of(reference));
        assert!(p.beats.iter().all(|b| !b.texto_narracion.trim().is_empty()));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rule_fallback_also_reaches_the_exact_count() {
    let llm = FakeLlm::scripted(vec![
        Reply::Valid,
        Reply::Valid,
        Reply::Valid,
        Reply::Invalid,
        Reply::Invalid,
        Reply::Invalid,
    ]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let id = project_with(&h, req(10, Some(SceneDensity::Cantidad))).await;
    advance_to(&h.app, &id, PipelineState::Segmentado).await;
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.beats.len(), 10);
    assert!(
        warnings(&h, &id)
            .await
            .contains(&"warning:Segment:segmenter_fallback".to_string())
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn automatic_accepts_any_count_in_its_range_without_retry() {
    // 30 s: rango 4..=12; 11 beats es válido y no se toca.
    let (llm, _) = scripted(&[11]);
    let h = harness(Opts {
        llm,
        ..Opts::default()
    });
    let id = project_with(&h, req(8, Some(SceneDensity::Automatico))).await;
    advance_to(&h.app, &id, PipelineState::Segmentado).await;
    assert_eq!(h.app.get(&id).await.unwrap().beats.len(), 11);
    let calls = segmenter_calls(&h).await;
    assert_eq!(calls.len(), 1);
    assert!(calls[0].user.contains("modo_densidad: rango"));
    assert!(
        calls[0].user.contains("nodos_minimo: 4") && calls[0].user.contains("nodos_maximo: 12")
    );
}

#[tokio::test]
async fn legacy_projects_keep_their_maximum_and_two_beat_tolerance() {
    let h = harness(Opts::default());
    let id = new_legacy_project(&h.app, 10).await;
    let p = h.app.get(&id).await.unwrap();
    assert!(p.ajustes.densidad.is_none());
    assert_eq!(p.ajustes.nodos_objetivo, 10);
    let json = serde_json::to_value(&p.ajustes).unwrap();
    assert!(
        json.get("densidad").is_none(),
        "no se escribe el campo nuevo"
    );
}

#[tokio::test]
async fn settings_update_resolves_rhythm_and_validates_ranges() {
    let h = harness(Opts::default());
    let id = project_with(&h, req(8, Some(SceneDensity::Ritmo { segundos: 3.0 }))).await;
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.ajustes.nodos_objetivo, 10, "30 s / 3 s");
    // Cambiar la duración recalcula el N del ritmo.
    let patch = ProjectPatch {
        duracion_objetivo_seg: Some(60.0),
        ..Default::default()
    };
    let p = h.app.update(&id, patch, None).await.unwrap();
    assert_eq!(p.ajustes.nodos_objetivo, 20);
    // Ritmo fuera de rango y cantidad por debajo del mínimo se rechazan.
    let mut bad = req(8, Some(SceneDensity::Ritmo { segundos: 1.0 }));
    assert!(h.app.create(bad.clone()).await.is_err());
    bad.ajustes.densidad = Some(SceneDensity::Cantidad);
    bad.ajustes.nodos_objetivo = 2;
    assert!(h.app.create(bad.clone()).await.is_err());
    bad.ajustes.nodos_objetivo = 201;
    assert!(h.app.create(bad).await.is_err());
}
