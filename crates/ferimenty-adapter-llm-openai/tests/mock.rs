//! Servidor simulado: chat con y sin `json_schema`, errores, cancelación, listado y sondeo.

use ferimenty_adapter_llm_openai::{OpenAiBackend, OpenAiConfig, candidates, list_models, probe};
use ferimenty_domain::{CancelToken, FerimentyError};
use ferimenty_ports::{ChatRequest, LlmBackend, LlmRole, Thinking};
use serde_json::json;
use std::time::{Duration, Instant};
use wiremock::matchers::{body_partial_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn request(schema: bool) -> ChatRequest {
    ChatRequest {
        role: LlmRole::SceneDirector,
        system: "sistema".into(),
        user: "usuario".into(),
        json_schema: schema.then(|| json!({"type": "object"})),
        temperature: 0.2,
        max_tokens: 100,
        thinking: Thinking::Off,
        stream_to: None,
    }
}

fn ok(content: &str, finish: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "choices": [{"message": {"role": "assistant", "content": content}, "finish_reason": finish}],
        "usage": {"prompt_tokens": 11, "completion_tokens": 7}
    }))
}

fn backend(server: &MockServer) -> OpenAiBackend {
    OpenAiBackend::new(OpenAiConfig::local(
        &format!("{}/v1/", server.uri()),
        "modelo-x",
    ))
    .unwrap()
}

#[tokio::test]
async fn chat_reads_content_usage_and_truncation() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(body_partial_json(
            json!({"model": "modelo-x", "stream": false}),
        ))
        .respond_with(ok("hola", "length"))
        .mount(&server)
        .await;
    let r = backend(&server)
        .chat(request(false), &CancelToken::new())
        .await
        .unwrap();
    assert_eq!(
        (r.content.as_str(), r.tokens_in, r.tokens_out, r.truncated),
        ("hola", 11, 7, true)
    );
}

#[tokio::test]
async fn schema_is_sent_and_then_dropped_for_servers_that_reject_it() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(body_partial_json(
            json!({"response_format": {"type": "json_schema"}}),
        ))
        .respond_with(
            ResponseTemplate::new(400).set_body_json(json!({"error": {"message": "no soportado"}})),
        )
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(ok("{\"a\":1}", "stop"))
        .mount(&server)
        .await;
    let llm = backend(&server);
    let cancel = CancelToken::new();
    assert_eq!(
        llm.chat(request(true), &cancel).await.unwrap().content,
        "{\"a\":1}"
    );
    // Segunda llamada: ya no vuelve a intentar el esquema (la expectativa de 1 lo verifica).
    llm.chat(request(true), &cancel).await.unwrap();
    let sent = server.received_requests().await.unwrap();
    let last: serde_json::Value = serde_json::from_slice(&sent.last().unwrap().body).unwrap();
    assert!(last.get("response_format").is_none());
    assert!(
        last["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("esquema")
    );
}

#[tokio::test]
async fn errors_are_readable_and_never_leak_the_key() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(header("authorization", "Bearer secreto-123"))
        .respond_with(
            ResponseTemplate::new(401)
                .set_body_json(json!({"error": {"message": "bad key secreto-123"}})),
        )
        .mount(&server)
        .await;
    let mut cfg = OpenAiConfig::local(&server.uri(), "m");
    cfg.api_key = Some("secreto-123".into());
    let err = OpenAiBackend::new(cfg)
        .unwrap()
        .chat(request(false), &CancelToken::new())
        .await
        .unwrap_err();
    let FerimentyError::External {
        message, retryable, ..
    } = err
    else {
        panic!("{err:?}")
    };
    assert!(message.contains("clave") && !message.contains("secreto-123") && !retryable);
}

#[tokio::test]
async fn a_key_is_refused_over_plain_http_to_another_machine() {
    let mut cfg = OpenAiConfig::local("http://192.168.1.50:1234", "m");
    cfg.api_key = Some("k".into());
    assert!(OpenAiBackend::new(cfg).is_err());
    let mut local = OpenAiConfig::local("http://127.0.0.1:1234", "m");
    local.api_key = Some("k".into());
    assert!(OpenAiBackend::new(local).is_ok());
    assert!(OpenAiBackend::new(OpenAiConfig::local("ftp://x", "m")).is_err());
}

#[tokio::test]
async fn cancel_returns_quickly_even_if_the_server_is_silent() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ok("tarde", "stop").set_delay(Duration::from_secs(10)))
        .mount(&server)
        .await;
    let llm = backend(&server);
    let cancel = CancelToken::new();
    let trigger = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(150)).await;
        trigger.cancel();
    });
    let start = Instant::now();
    let err = llm.chat(request(false), &cancel).await.unwrap_err();
    assert!(matches!(err, FerimentyError::Cancelled));
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[tokio::test]
async fn models_are_listed_and_probe_finds_only_live_servers() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "a"}, {"id": "b"}]})),
        )
        .mount(&server)
        .await;
    assert_eq!(list_models(&server.uri(), None).await.unwrap(), ["a", "b"]);
    let found = probe(vec![
        ("vivo".into(), server.uri()),
        ("muerto".into(), "http://127.0.0.1:1".into()),
    ])
    .await;
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].name.as_str(), found[0].models.len()), ("vivo", 2));
    // Los puertos conocidos se arman con el host indicado.
    let known = candidates("127.0.0.1");
    assert!(
        known
            .iter()
            .any(|(n, u)| n == "Ollama" && u == "http://127.0.0.1:11434")
    );
    assert!(
        known
            .iter()
            .any(|(n, u)| n == "LM Studio" && u == "http://127.0.0.1:1234")
    );
    assert_eq!(known.len(), 6);
}

#[tokio::test]
async fn diagnostics_reports_whether_the_chosen_model_is_installed() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "modelo-x"}]})),
        )
        .mount(&server)
        .await;
    let d = backend(&server).diagnostics().await.unwrap();
    assert!(d.connected && d.models[0].installed);
    let down = OpenAiBackend::new(OpenAiConfig::local("http://127.0.0.1:1", "m")).unwrap();
    assert!(!down.diagnostics().await.unwrap().connected);
}
