//! El esfuerzo del guion alcanza el adaptador Ollama con modelos y topes por rol (contrato v8):
//! medio = escritor thinking con el tope del perfil y crítico y extractor instruct; alto = escritor
//! thinking 4096, crítico thinking 1024 y extractor instruct; bajo = todo instruct.

use ferimenty::{build, load_profile};
use ferimenty_domain::{EventKind, JobStatus, ScriptEffort, Stage};
use ferimenty_ports::{
    ChatRequest, CreateProject, EventQuery, LlmRole, PipelineService, ProjectService, Thinking,
};
use ferimenty_testkit::FakeLlm;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const THINKING_MODEL: &str = "thinking-mock";
const INSTRUCT_MODEL: &str = "qwen3:4b-instruct-2507-q4_K_M";
const REASONING: &str = "MARCADOR_INTERNO_DE_RAZONAMIENTO";

fn fake(role: LlmRole, user: &str) -> String {
    FakeLlm::valid_content(&ChatRequest {
        role,
        system: String::new(),
        user: user.into(),
        json_schema: None,
        temperature: 0.0,
        max_tokens: 100,
        thinking: Thinking::Off,
        stream_to: None,
    })
}

fn story() -> String {
    fake(
        LlmRole::ScriptWriter,
        "IDEA: x\npalabras: 69-93 (objetivo 81)",
    )
}

fn critic_json() -> String {
    json!({"criterios":{"gancho":2,"protagonista":2,"conflicto_apuestas":2,"arco":2,"cierre":2,"desarrollo":2,"ritmo_claridad":2},"comentarios":"Sólido."}).to_string()
}

fn ndjson(rows: &[Value]) -> ResponseTemplate {
    let body = rows
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    ResponseTemplate::new(200).set_body_raw(body, "application/x-ndjson")
}

fn role_of(body: &Value) -> &'static str {
    let system = body["messages"][0]["content"]
        .as_str()
        .or_else(|| body["prompt"].as_str())
        .unwrap_or("");
    if system.contains("guionista") {
        "writer"
    } else if system.contains("crítico") || system.contains("Evalúa la narración") {
        // Una idea abierta (`Editorial::Auto`) usa la rúbrica genérica, que no nombra al crítico.
        "critic"
    } else if system.contains("analista de continuidad") {
        "extractor"
    } else {
        "other"
    }
}

/// Responde por rol. El escritor del modelo thinking razona y responde en el mismo flujo (termina
/// antes del tope), salvo que `cut_writer` sea `true`: entonces solo razona y obliga al completado
/// con `/api/generate` (budget forcing).
async fn mount_ollama(mock: &MockServer, cut_writer: bool) {
    let generate_calls = std::sync::Arc::new(AtomicUsize::new(0));
    let counter = generate_calls.clone();
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .respond_with(move |request: &Request| {
            let body: Value = request.body_json().unwrap();
            let role = role_of(&body);
            let content = match role {
                "writer" if cut_writer => {
                    return ndjson(&[
                        json!({"message":{"thinking":REASONING},"done":false}),
                        json!({"message":{"thinking":" Segunda idea."},"done":false}),
                        json!({"message":{"thinking":" Tercera idea."},"done":false}),
                    ]);
                }
                "writer" => story(),
                "critic" => critic_json(),
                "extractor" => fake(LlmRole::MemoryExtractor, &story()),
                _ => "{}".into(),
            };
            let mut rows = Vec::new();
            if body["think"] == true {
                rows.push(json!({"message":{"thinking":REASONING},"done":false}));
            }
            rows.push(json!({"message":{"content":content},"done":false}));
            rows.push(json!({"done":true,"done_reason":"stop","eval_count":27}));
            ndjson(&rows)
        })
        .mount(mock)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .respond_with(move |request: &Request| {
            let body: Value = request.body_json().unwrap();
            if body["keep_alive"] == 0 {
                return ResponseTemplate::new(200).set_body_json(json!({"done":true}));
            }
            counter.fetch_add(1, Ordering::SeqCst);
            ndjson(&[
                json!({"response":story(),"done":false}),
                json!({"done":true,"done_reason":"stop","eval_count":27}),
            ])
        })
        .mount(mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/ps"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"models":[]})))
        .mount(mock)
        .await;
}

struct Seen {
    model: String,
    role: &'static str,
    think: bool,
    raw: bool,
    num_predict: u64,
}

async fn seen(mock: &MockServer) -> Vec<Seen> {
    mock.received_requests()
        .await
        .unwrap()
        .iter()
        .filter_map(|r| {
            let body: Value = r.body_json().ok()?;
            if body["keep_alive"] == 0 || body["model"].is_null() {
                return None;
            }
            Some(Seen {
                model: body["model"].as_str()?.to_string(),
                role: role_of(&body),
                think: body["think"] == true,
                raw: body["raw"] == true,
                num_predict: body["options"]["num_predict"].as_u64().unwrap_or(0),
            })
        })
        .collect()
}

async fn run_effort(
    effort: ScriptEffort,
    thinking_budget: Option<u32>,
    cut_writer: bool,
) -> (
    MockServer,
    ferimenty_domain::Project,
    ferimenty_domain::Job,
    Vec<String>,
) {
    let mock = MockServer::start().await;
    mount_ollama(&mock, cut_writer).await;
    let data = tempfile::tempdir().unwrap();
    let mut profile = load_profile("fake").unwrap();
    profile.llm.adapter = "ollama".into();
    profile.llm.base_url = Some(mock.uri());
    if let Some(budget) = thinking_budget {
        profile.llm.thinking_model = Some(THINKING_MODEL.into());
        profile.llm.thinking_budget_tokens = Some(budget);
    }
    let built = build(&profile, Some(data.path())).unwrap();
    let mut create: CreateProject = serde_json::from_value(json!({
        "nombre":"Esfuerzo", "prompt_inicial":"Una guardiana y un faro", "duracion_objetivo_seg":30
    }))
    .unwrap();
    create.ajustes.esfuerzo = Some(effort);
    let project_id = built.app.create(create).await.unwrap().id;
    let job_id = built
        .app
        .run_stage(&project_id, Stage::Script)
        .await
        .unwrap();
    let job = built.app.wait_job(&job_id).await.unwrap();
    let project = built.app.get(&project_id).await.unwrap();
    let events = EventQuery::since(&built.app, &project_id, 0).await.unwrap();
    let warnings: Vec<String> = events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Warning { code, .. } => Some(code.clone()),
            _ => None,
        })
        .collect();
    assert!(
        !serde_json::to_string(&(&project, &job, &events))
            .unwrap()
            .contains(REASONING),
        "el razonamiento bruto no se publica"
    );
    (mock, project, job, warnings)
}

#[tokio::test]
async fn low_effort_uses_the_instruct_model_for_every_role() {
    let (mock, project, job, _) = run_effort(ScriptEffort::Low, None, false).await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    let calls = seen(&mock).await;
    let roles: Vec<_> = calls.iter().map(|c| c.role).collect();
    assert_eq!(roles, ["writer", "critic", "extractor"]);
    assert!(calls.iter().all(|c| c.model == INSTRUCT_MODEL && !c.think));
    assert_eq!(project.guion.versiones.len(), 1);
    assert!(project.guion.versiones[0].continuity.is_some());
    assert_eq!(
        calls[2].num_predict, 800,
        "tope de salida del extractor básico"
    );
}

#[tokio::test]
async fn medium_effort_writes_with_thinking_and_judges_and_extracts_with_instruct() {
    let (mock, project, job, warnings) = run_effort(ScriptEffort::Medium, Some(2), true).await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    let calls = seen(&mock).await;
    let writer: Vec<_> = calls.iter().filter(|c| c.role == "writer").collect();
    // Razona hasta el tope del perfil (2 + 4096) y completa con el MISMO modelo vía /api/generate.
    assert_eq!(writer.len(), 2);
    assert!(
        writer
            .iter()
            .all(|c| c.model == THINKING_MODEL && (c.think || c.raw))
    );
    assert_eq!(writer[0].num_predict, 4098);
    for call in calls.iter().filter(|c| c.role != "writer") {
        assert_eq!(call.model, INSTRUCT_MODEL, "{}", call.role);
        assert!(!call.think, "{}", call.role);
    }
    assert!(calls.iter().any(|c| c.role == "critic"));
    assert!(calls.iter().any(|c| c.role == "extractor"));
    assert!(warnings.contains(&"thinking_budget_reached".to_string()));
    let version = &project.guion.versiones[0];
    assert!(version.feedback.as_ref().unwrap().aprobado);
    assert!(version.continuity.is_some() && version.story_memory.is_some());
}

#[tokio::test]
async fn high_effort_thinks_in_writer_and_critic_with_their_caps() {
    let (mock, project, job, _) = run_effort(ScriptEffort::High, Some(2048), false).await;
    assert_eq!(job.status, JobStatus::Succeeded, "{:?}", job.error);
    let calls = seen(&mock).await;
    let writer = calls.iter().find(|c| c.role == "writer").unwrap();
    assert!(writer.think && writer.model == THINKING_MODEL);
    assert_eq!(
        writer.num_predict,
        4096 + 4096,
        "razonamiento 4096 + respuesta"
    );
    let critic = calls.iter().find(|c| c.role == "critic").unwrap();
    assert!(critic.think && critic.model == THINKING_MODEL);
    assert_eq!(
        critic.num_predict,
        1024 + 600,
        "razonamiento 1024 + respuesta"
    );
    let extractor = calls.iter().find(|c| c.role == "extractor").unwrap();
    assert!(!extractor.think && extractor.model == INSTRUCT_MODEL);
    assert_eq!(extractor.num_predict, 2000);
    assert_eq!(
        project.guion.versiones[0]
            .continuity
            .as_ref()
            .unwrap()
            .meta
            .depth,
        ferimenty_domain::MemoryDepth::Profunda
    );
}

#[tokio::test]
async fn medium_and_high_without_a_thinking_model_fail_before_any_inference() {
    for effort in [ScriptEffort::Medium, ScriptEffort::High] {
        let (mock, _, job, _) = run_effort(effort, None, false).await;
        assert_eq!(job.status, JobStatus::Failed);
        assert_eq!(job.error.unwrap().code, "TOOL_MISSING");
        assert!(mock.received_requests().await.unwrap().is_empty());
    }
}
