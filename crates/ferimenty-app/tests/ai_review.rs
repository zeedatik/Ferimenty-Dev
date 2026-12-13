//! La IA de pago revisa SU guion con la rúbrica del crítico y entrega la memoria de la historia.

mod common;

use common::{Opts, advance_to, create_req, harness};
use ferimenty_domain::PipelineState;
use ferimenty_ports::{PipelineService, ProjectService};
use serde_json::json;

fn criteria(n: u64) -> serde_json::Value {
    json!({"gancho":n,"protagonista":n,"conflicto_apuestas":n,"arco":n,"cierre":n,"desarrollo":n,"ritmo_claridad":n})
}

fn weaknesses() -> Vec<String> {
    vec![
        "el gancho tarda dos frases en llegar al conflicto".into(),
        "el tramo del medio repite la misma idea tres veces".into(),
    ]
}

#[tokio::test]
async fn a_reviewed_script_is_scored_by_the_code_and_stored_as_its_evaluation() {
    let h = harness(Opts::default());
    let id = h.app.create(create_req(4)).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::GuionGenerado).await;
    // Honestidad mínima: dos debilidades concretas aunque apruebe.
    let e = h
        .app
        .review_script(&id, criteria(2), vec!["flojo".into()], String::new())
        .await
        .unwrap_err();
    assert!(format!("{e:?}").contains("weaknesses"), "{e:?}");
    // Un criterio fuera de rango se rechaza.
    let mut bad = criteria(2);
    bad["arco"] = json!(5);
    assert!(
        h.app
            .review_script(&id, bad, weaknesses(), String::new())
            .await
            .is_err()
    );
    // Con todo en 2 pasa; el puntaje lo calcula el servidor y queda como evaluación de la versión.
    let report = h
        .app
        .review_script(&id, criteria(2), weaknesses(), "sólido".into())
        .await
        .unwrap();
    assert!(
        report.approved && (report.score - 10.0).abs() < 1e-3,
        "{report:?}"
    );
    let stored = h.app.get(&id).await.unwrap();
    let feedback = stored
        .guion
        .versiones
        .last()
        .unwrap()
        .feedback
        .as_ref()
        .unwrap();
    assert!(feedback.aprobado && feedback.comentarios.contains("Debilidades detectadas"));
    // Sin protagonista con nombre propio hay veto aunque la nota sea alta.
    let mut vetoed = criteria(2);
    vetoed["protagonista"] = json!(0);
    let report = h
        .app
        .review_script(&id, vetoed, weaknesses(), String::new())
        .await
        .unwrap();
    assert!(!report.approved && report.veto.is_some(), "{report:?}");
}

#[tokio::test]
async fn the_story_memory_comes_from_the_ai_and_is_not_overwritten_by_the_local_extractor() {
    let h = harness(Opts::default());
    let id = h.app.create(create_req(4)).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::GuionGenerado).await;
    let memory = json!({
        "research": {"real_subject": false},
        "protagonist": {"name": "Matt Hagen", "appearance": "rubio, ojos azules, ~35 años", "inferred": false},
        "characters": [{"name": "Caitlyn Corr", "role": "doctora", "appearance": "trenzas oscuras, bata clara"}],
        "locations": [{"id": "lab", "name": "Laboratorio", "kind": "principal", "light": "fría"}],
        "tone": "oscuro"
    });
    h.app.submit_story_memory(&id, memory).await.unwrap();
    let stored = h.app.get(&id).await.unwrap();
    let c = stored
        .guion
        .versiones
        .last()
        .unwrap()
        .continuity
        .as_ref()
        .unwrap();
    assert_eq!(c.protagonist.name, "Matt Hagen");
    assert_eq!(c.meta.extractor, "external_ai");
    // Sin protagonista, o con campos desconocidos, se rechaza.
    assert!(
        h.app
            .submit_story_memory(&id, json!({"protagonist": {"name": ""}}))
            .await
            .is_err()
    );
    assert!(
        h.app
            .submit_story_memory(&id, json!({"protagonist": {"name": "X", "extra": 1}}))
            .await
            .is_err()
    );
}
