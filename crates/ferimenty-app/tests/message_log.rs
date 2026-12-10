//! Comprobación de equivalencia entre binarios (A, plan de fidelidad): con las banderas apagadas, dos
//! commits deben enviar al LLM exactamente los mismos mensajes y producir las mismas specs.
//!
//! No comprueba nada por sí sola: si `FERIMENTY_EQUIV_OUT` está definida escribe ahí un JSON con la
//! lista ordenada de llamadas al LLM (rol, sistema y usuario) y el proyecto final (specs, direcciones
//! e informes) de un escenario fijo con LLM y capturador simulados. Se copia sin cambios a los dos
//! commits, se corre en cada uno y se comparan los dos archivos con `git diff --no-index`. Funciona
//! igual en macOS, Windows y Linux: solo usa `cargo test` y rutas que da el entorno.
//!
//! ```text
//! FERIMENTY_EQUIV_OUT=/tmp/a.json cargo test --locked -p ferimenty-app --test message_log
//! git diff --no-index /tmp/a.json /tmp/b.json
//! ```

mod common;

use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{PipelineState, SceneAuthoring, Stage};
use ferimenty_ports::ProjectService;
use serde_json::json;

async fn scenario(authoring: SceneAuthoring) -> serde_json::Value {
    let h = harness(Opts::default());
    let mut request = create_req(6);
    request.ajustes.scene_authoring = authoring;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    let before = h.llm_unloads.0.inner.call_count();
    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    let calls: Vec<_> = h.llm_unloads.0.inner.calls()[before..]
        .iter()
        .map(|c| {
            json!({
                "role": c.role,
                "system": c.system,
                "user": c.user,
                "max_tokens": c.max_tokens,
                "temperature": c.temperature,
                "has_schema": c.json_schema.is_some(),
            })
        })
        .collect();
    let project = h.app.get(&id).await.unwrap();
    let scenes: Vec<_> = project
        .beats
        .iter()
        .map(|b| {
            let scene = b.escena.as_ref().expect("escena");
            json!({
                "beat": b.id,
                "spec": scene.spec,
                "direction": scene.direction,
                "estado": scene.estado,
                "intentos": scene.intentos,
                "warnings": scene.informe.as_ref().map(|r| &r.warnings),
            })
        })
        .collect();
    json!({"llm_calls": calls, "scenes": scenes})
}

#[tokio::test]
async fn write_the_llm_messages_and_scenes_when_asked() {
    let Some(out) = std::env::var_os("FERIMENTY_EQUIV_OUT") else {
        return; // Uso normal de `cargo test`: no hace nada.
    };
    let two_stage = scenario(SceneAuthoring::TwoStage).await;
    let single = scenario(SceneAuthoring::Single).await;
    let text =
        serde_json::to_string_pretty(&json!({"two_stage": two_stage, "single": single})).unwrap();
    std::fs::write(out, text + "\n").unwrap();
}
