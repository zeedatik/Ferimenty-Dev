//! La API normal de proyectos alcanza el adaptador Ollama con el presupuesto del perfil.

use ferimenty::{build, load_profile};
use ferimenty_domain::{EventKind, JobStatus, ScriptMode, Stage};
use ferimenty_ports::{CreateProject, EventQuery, PipelineService, ProjectService};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};
use wiremock::matchers::{body_partial_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const THINKING_MODEL: &str = "thinking-mock";
const REASONING: &str = "MARCADOR_INTERNO_DE_RAZONAMIENTO";
const SCRIPT: &str = "Una brújula guarda los recuerdos de una viajera. Al seguir su aguja encuentra una foto que creía perdida y puede regresar a casa.";

fn ndjson(rows: &[Value]) -> ResponseTemplate {
    let body = rows
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    ResponseTemplate::new(200).set_body_raw(body, "application/x-ndjson")
}

#[tokio::test]
async fn project_thinking_reaches_ollama_without_publishing_reasoning() {
    let mock = MockServer::start().await;
    let attempts = AtomicUsize::new(0);
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .and(body_partial_json(json!({
            "model":THINKING_MODEL, "think":true,"options":{"num_predict":4098}
        })))
        .respond_with(ndjson(&[
            json!({"message":{"thinking":REASONING},"done":false}),
            json!({"message":{"thinking":" Una segunda idea."},"done":false}),
            json!({"message":{"thinking":" Una tercera idea."},"done":false}),
        ]))
        .expect(2)
        .mount(&mock)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .and(body_partial_json(json!({
            "model":THINKING_MODEL, "raw":true,"options":{"num_predict":4096}
        })))
        .respond_with(move |_: &wiremock::Request| {
            let content = if attempts.fetch_add(1, Ordering::SeqCst) == 0 {
                SCRIPT.into()
            } else {
                json!({
                    "text":SCRIPT,
                    "story_memory": {
                        "setting":{"place":"Camino del pueblo","era":"Actual","backdrop":"Sendero y casa"},
                        "cast":[{"name":"Viajera","symbol_id":"cuerpo","anchor":"Sostiene la brújula","accessories":[]}],
                        "style":{"preset":"simple-eficaz","palette":["blanco","marino"]}
                    }
                }).to_string()
            };
            ndjson(&[
                json!({"response":content,"done":false}),
                json!({"done":true,"done_reason":"stop","eval_count":27}),
            ])
        })
        .expect(2)
        .mount(&mock)
        .await;
    Mock::given(method("POST")).and(path("/api/chat"))
        .and(body_partial_json(json!({
            "model":THINKING_MODEL, "think":true,"options":{"num_predict":514}
        })))
        .respond_with(ndjson(&[
            json!({"message":{"content":"{\"score\":9.1,\"comentarios\":\"El gancho funciona.\"}"},"done":false}),
            json!({"done":true,"done_reason":"stop","eval_count":14}),
        ]))
        .expect(1)
        .mount(&mock).await;
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .and(body_partial_json(json!({"keep_alive":0})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"done":true})))
        .mount(&mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/ps"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"models":[]})))
        .mount(&mock)
        .await;

    let data = tempfile::tempdir().unwrap();
    let mut profile = load_profile("fake").unwrap();
    profile.llm.adapter = "ollama".into();
    profile.llm.base_url = Some(mock.uri());
    profile.llm.thinking_model = Some(THINKING_MODEL.into());
    profile.llm.thinking_budget_tokens = Some(2);
    let built = build(&profile, Some(data.path())).unwrap();
    let mut create: CreateProject = serde_json::from_value(json!({
        "nombre":"Modo razonado", "prompt_inicial":"Una brújula de recuerdos", "duracion_objetivo_seg":30
    })).unwrap();
    create.ajustes.modo_guion = ScriptMode::Thinking;
    let project_id = built.app.create(create).await.unwrap().id;
    let job_id = built
        .app
        .run_stage(&project_id, Stage::Script)
        .await
        .unwrap();
    let job = built.app.wait_job(&job_id).await.unwrap();
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);

    let project = built.app.get(&project_id).await.unwrap();
    assert_eq!(project.ajustes.modo_guion, ScriptMode::Thinking);
    assert_eq!(project.guion.versiones.len(), 1);
    assert_eq!(project.guion.versiones[0].texto, SCRIPT);
    let memory = project.guion.versiones[0].story_memory.as_ref().unwrap();
    assert_eq!(memory.setting.place, "Camino del pueblo");
    assert_eq!(memory.cast[0].symbol_id, "cuerpo");
    let events = EventQuery::since(&built.app, &project_id, 0).await.unwrap();
    assert!(events.iter().any(|event| matches!(
        &event.kind, EventKind::Warning {code, ..} if code == "thinking_budget_reached"
    )));
    assert!(
        !serde_json::to_string(&(project, job, events))
            .unwrap()
            .contains(REASONING)
    );
    let requests = mock.received_requests().await.unwrap();
    assert!(requests.iter().any(|request| {
        let body: Value = request.body_json().unwrap();
        body["messages"].as_array().is_some_and(|messages| {
            messages.iter().any(|message| {
                message["role"] == "user"
                    && message["content"].as_str().is_some_and(|content| {
                        content.contains("devuelve un objeto JSON con text y story_memory")
                    })
            })
        })
    }));
    assert!(requests.iter().any(|request| {
        let body: Value = request.body_json().unwrap();
        body["raw"] == true
            && body["model"] == THINKING_MODEL
            && body["prompt"]
                .as_str()
                .is_some_and(|prompt| prompt.contains(REASONING))
    }));
}

#[tokio::test]
async fn project_thinking_without_a_model_fails_before_requesting_inference() {
    let mock = MockServer::start().await;
    let data = tempfile::tempdir().unwrap();
    let mut profile = load_profile("fake").unwrap();
    profile.llm.adapter = "ollama".into();
    profile.llm.base_url = Some(mock.uri());
    let built = build(&profile, Some(data.path())).unwrap();
    let mut create: CreateProject = serde_json::from_value(json!({
        "nombre":"Con razonamiento", "prompt_inicial":"Una brújula", "duracion_objetivo_seg":30
    }))
    .unwrap();
    create.ajustes.modo_guion = ScriptMode::Thinking;
    let project_id = built.app.create(create).await.unwrap().id;
    let job_id = built
        .app
        .run_stage(&project_id, Stage::Script)
        .await
        .unwrap();
    let job = built.app.wait_job(&job_id).await.unwrap();
    assert_eq!(job.status, JobStatus::Failed);
    assert_eq!(job.error.unwrap().code, "TOOL_MISSING");
    assert!(mock.received_requests().await.unwrap().is_empty());
}
