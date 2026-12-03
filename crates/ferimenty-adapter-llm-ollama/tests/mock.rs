//! Pruebas contra un servidor Ollama simulado (`wiremock`) + suite de conformidad del testkit.

use async_trait::async_trait;
use ferimenty_adapter_llm_ollama::{OllamaBackend, OllamaConfig, RequestLimits};
use ferimenty_domain::{BackendInfo, CancelToken, FerimentyError};
use ferimenty_ports::{ChatRequest, ChatResponse, LlmBackend, LlmRole, Thinking, TokenSink};
use serde_json::{Value, json};
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wiremock::matchers::{body_partial_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn ndjson(lines: &[Value]) -> ResponseTemplate {
    let body: String = lines.iter().map(|l| format!("{l}\n")).collect();
    ResponseTemplate::new(200).set_body_raw(body, "application/x-ndjson")
}

fn chunk(content: &str) -> Value {
    json!({"message": {"role": "assistant", "content": content}, "done": false})
}
fn think_chunk(t: &str) -> Value {
    json!({"message": {"role": "assistant", "content": "", "thinking": t}, "done": false})
}
fn done(reason: &str, tin: u32, tout: u32) -> Value {
    json!({"message": {"role": "assistant", "content": ""}, "done": true, "done_reason": reason,
           "prompt_eval_count": tin, "eval_count": tout})
}

fn req(role: LlmRole) -> ChatRequest {
    ChatRequest {
        role,
        system: "Eres un asistente.".into(),
        user: "Hola".into(),
        json_schema: None,
        temperature: 0.3,
        max_tokens: 256,
        thinking: Thinking::Off,
        stream_to: None,
    }
}

fn backend(server: &MockServer, thinking: bool) -> OllamaBackend {
    let mut cfg = OllamaConfig::fast();
    cfg.base_url = server.uri();
    if thinking {
        cfg = cfg.with_thinking();
    }
    OllamaBackend::new(cfg).unwrap()
}

async fn no_resident_models(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/api/ps"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"models": []})))
        .mount(server)
        .await;
}

// ---------- conformidad ----------

struct Sut {
    inner: OllamaBackend,
    _server: MockServer,
}

#[async_trait]
impl LlmBackend for Sut {
    async fn chat(&self, r: ChatRequest, c: &CancelToken) -> Result<ChatResponse, FerimentyError> {
        self.inner.chat(r, c).await
    }
    async fn unload(&self) -> Result<(), FerimentyError> {
        self.inner.unload().await
    }
    fn describe(&self) -> BackendInfo {
        self.inner.describe()
    }
}

async fn make_sut() -> Sut {
    let server = MockServer::start().await;
    no_resident_models(&server).await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .respond_with(ndjson(&[
            chunk("Respuesta "),
            chunk("válida."),
            done("stop", 10, 4),
        ]))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"done": true})))
        .mount(&server)
        .await;
    Sut {
        inner: backend(&server, false),
        _server: server,
    }
}

ferimenty_testkit::llm_backend_suite!(ollama_mock, make_sut().await);

// ---------- comportamiento específico ----------

#[tokio::test]
async fn streams_ndjson_counts_tokens_and_feeds_sink() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .and(body_partial_json(json!({
            "model": "qwen3:4b-instruct-2507-q4_K_M",
            "stream": true,
            "options": {"num_predict": 256, "num_ctx": 8192}
        })))
        .respond_with(ndjson(&[
            chunk("Hola"),
            chunk(" mundo"),
            done("stop", 21, 2),
        ]))
        .expect(1)
        .mount(&server)
        .await;
    struct Sink(Mutex<Vec<(String, u32)>>);
    impl TokenSink for Sink {
        fn on_tokens(&self, d: &str, t: u32) {
            self.0.lock().unwrap().push((d.into(), t));
        }
    }
    let sink = Arc::new(Sink(Mutex::new(vec![])));
    let mut r = req(LlmRole::ScriptWriter);
    r.stream_to = Some(sink.clone());
    let out = backend(&server, false)
        .chat(r, &CancelToken::new())
        .await
        .unwrap();
    assert_eq!(out.content, "Hola mundo");
    assert_eq!(
        (out.tokens_in, out.tokens_out, out.truncated),
        (21, 2, false)
    );
    assert_eq!(
        *sink.0.lock().unwrap(),
        vec![("Hola".to_string(), 1), (" mundo".to_string(), 2)]
    );
}

#[tokio::test]
async fn json_schema_goes_in_format() {
    let schema = json!({"type": "object", "properties": {"score": {"type": "number"}}, "required": ["score"]});
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .and(body_partial_json(json!({"format": schema.clone()})))
        .respond_with(ndjson(&[chunk("{\"score\":7}"), done("stop", 5, 6)]))
        .expect(1)
        .mount(&server)
        .await;
    let mut r = req(LlmRole::Critic);
    r.json_schema = Some(schema);
    let out = backend(&server, false)
        .chat(r, &CancelToken::new())
        .await
        .unwrap();
    assert_eq!(out.content, "{\"score\":7}");
}

#[tokio::test]
async fn role_limits_only_cap_the_selected_request() {
    let server = MockServer::start().await;
    no_resident_models(&server).await;
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;
    let schema = json!({"type": "object"});
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .and(body_partial_json(json!({
            "format": schema,
            "options": {"num_ctx": 4096, "num_predict": 192}
        })))
        .respond_with(ndjson(&[json!({"done":true, "eval_count":192})]))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .and(body_partial_json(json!({
            "options": {"num_ctx": 8192, "num_predict": 6144}
        })))
        .respond_with(ndjson(&[done("stop", 5, 1000)]))
        .expect(1)
        .mount(&server)
        .await;
    let mut cfg = OllamaConfig::fast();
    cfg.base_url = server.uri();
    cfg.role_limits.push((
        LlmRole::SceneAuthor,
        RequestLimits {
            num_ctx: NonZeroU32::new(4096),
            max_output_tokens: NonZeroU32::new(192),
        },
    ));
    let backend = OllamaBackend::new(cfg).unwrap();
    let mut scene = req(LlmRole::SceneAuthor);
    scene.json_schema = Some(schema);
    assert!(
        backend
            .chat(scene, &CancelToken::new())
            .await
            .unwrap()
            .truncated
    );
    let mut segment = req(LlmRole::Segmenter);
    segment.max_tokens = 6144;
    assert!(
        !backend
            .chat(segment, &CancelToken::new())
            .await
            .unwrap()
            .truncated
    );
}

#[tokio::test]
async fn scene_director_shares_the_author_context_so_the_model_is_not_reloaded() {
    let server = MockServer::start().await;
    no_resident_models(&server).await;
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;
    for predict in [640, 192] {
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .and(body_partial_json(json!({
                "options": {"num_ctx": 4096, "num_predict": predict}
            })))
            .respond_with(ndjson(&[done("stop", 5, predict)]))
            .expect(1)
            .mount(&server)
            .await;
    }
    let mut cfg = OllamaConfig::fast();
    cfg.base_url = server.uri();
    cfg.role_limits.push((
        LlmRole::SceneAuthor,
        RequestLimits {
            num_ctx: NonZeroU32::new(4096),
            max_output_tokens: NonZeroU32::new(192),
        },
    ));
    let backend = OllamaBackend::new(cfg).unwrap();
    let mut director = req(LlmRole::SceneDirector);
    director.max_tokens = 640;
    backend.chat(director, &CancelToken::new()).await.unwrap();
    let mut author = req(LlmRole::SceneAuthor);
    author.max_tokens = 640;
    backend.chat(author, &CancelToken::new()).await.unwrap();
}

#[tokio::test]
async fn token_cap_sets_truncated() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .respond_with(ndjson(&[chunk("{\"a\":"), done("length", 5, 256)]))
        .mount(&server)
        .await;
    let out = backend(&server, false)
        .chat(req(LlmRole::Segmenter), &CancelToken::new())
        .await
        .unwrap();
    assert!(out.truncated);
}

#[tokio::test]
async fn unload_sends_keep_alive_zero() {
    let server = MockServer::start().await;
    no_resident_models(&server).await;
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .and(body_partial_json(
            json!({"model": "qwen3:4b-instruct-2507-q4_K_M", "keep_alive": 0}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"done": true})))
        .expect(1)
        .mount(&server)
        .await;
    backend(&server, false).unload().await.unwrap();
}

#[tokio::test]
async fn unload_waits_until_managed_model_disappears() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"done":true})))
        .expect(1)
        .mount(&server)
        .await;
    let count = Arc::new(AtomicUsize::new(0));
    let calls = count.clone();
    Mock::given(method("GET"))
        .and(path("/api/ps"))
        .respond_with(move |_: &wiremock::Request| {
            let model = "qwen3:4b-instruct-2507-q4_K_M";
            let models = if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                json!([{"name":model,"model":model}])
            } else {
                json!([{"name":"modelo-ajeno:latest"}])
            };
            ResponseTemplate::new(200).set_body_json(json!({"models":models}))
        })
        .mount(&server)
        .await;
    backend(&server, false).unload().await.unwrap();
    assert_eq!(count.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn change_of_model_waits_for_previous_residency_confirmation() {
    let server = MockServer::start().await;
    let mut cfg = OllamaConfig::fast();
    cfg.base_url = server.uri();
    cfg.writer_model = "writer".into();
    cfg.planner_model = "planner".into();
    for model in ["writer", "planner"] {
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .and(body_partial_json(json!({"model": model})))
            .respond_with(ndjson(&[chunk("ok"), done("stop", 1, 1)]))
            .expect(1)
            .mount(&server)
            .await;
    }
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .and(body_partial_json(json!({"model":"writer", "keep_alive":0})))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;
    no_resident_models(&server).await;
    let backend = OllamaBackend::new(cfg).unwrap();
    let cancel = CancelToken::new();
    backend
        .chat(req(LlmRole::ScriptWriter), &cancel)
        .await
        .unwrap();
    backend.chat(req(LlmRole::Critic), &cancel).await.unwrap();
    let calls: Vec<_> = server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .map(|r| r.url.path().to_string())
        .collect();
    assert_eq!(
        calls,
        ["/api/chat", "/api/generate", "/api/ps", "/api/chat"]
    );
}

#[tokio::test]
async fn a_resident_previous_model_prevents_loading_the_next_until_deadline() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .and(body_partial_json(json!({"model":"writer"})))
        .respond_with(ndjson(&[chunk("ok"), done("stop", 1, 1)]))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/ps"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "models":[{"model":"writer:latest"}]
        })))
        .mount(&server)
        .await;
    let mut cfg = OllamaConfig::fast();
    cfg.base_url = server.uri();
    cfg.writer_model = "writer".into();
    cfg.planner_model = "planner".into();
    cfg.unload_timeout = Duration::from_millis(250);
    let backend = OllamaBackend::new(cfg).unwrap();
    let cancel = CancelToken::new();
    backend
        .chat(req(LlmRole::ScriptWriter), &cancel)
        .await
        .unwrap();
    let fault = backend
        .chat(req(LlmRole::Critic), &cancel)
        .await
        .unwrap_err();
    assert!(matches!(
        fault,
        FerimentyError::External {
            retryable: true,
            ..
        }
    ));
    let calls = server.received_requests().await.unwrap();
    assert_eq!(
        calls.iter().filter(|r| r.url.path() == "/api/chat").count(),
        1
    );
}

#[tokio::test]
async fn unload_also_unloads_thinking_model() {
    let server = MockServer::start().await;
    no_resident_models(&server).await;
    for m in [
        "qwen3:4b-instruct-2507-q4_K_M",
        "qwen3:4b-thinking-2507-q4_K_M",
    ] {
        Mock::given(method("POST"))
            .and(path("/api/generate"))
            .and(body_partial_json(json!({"model": m, "keep_alive": 0})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"done": true})))
            .expect(1)
            .mount(&server)
            .await;
    }
    backend(&server, true).unload().await.unwrap();
}

#[tokio::test]
async fn thinking_uses_think_model_with_hard_cap_and_returns_reasoning() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .and(body_partial_json(json!({
            "model": "qwen3:4b-thinking-2507-q4_K_M",
            "think": true,
            "options": {"num_predict": 556}
        })))
        .respond_with(ndjson(&[
            think_chunk("Pienso en el gancho. "),
            chunk("Guion final."),
            done("stop", 30, 12),
        ]))
        .expect(1)
        .mount(&server)
        .await;
    let mut r = req(LlmRole::ScriptWriter);
    r.thinking = Thinking::Budget { max_tokens: 300 };
    let out = backend(&server, true)
        .chat(r, &CancelToken::new())
        .await
        .unwrap();
    assert_eq!(out.content, "Guion final.");
    assert_eq!(out.thinking.as_deref(), Some("Pienso en el gancho. "));
    assert!(!out.truncated);
}

fn gen_chunk(t: &str) -> Value {
    json!({"model": "m", "response": t, "done": false})
}

#[tokio::test]
async fn thinking_budget_forcing_same_model_with_partial_reasoning() {
    let schema = json!({"type": "object", "properties": {"score": {"type": "number"}}});
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .and(body_partial_json(
            json!({"model": "qwen3:4b-thinking-2507-q4_K_M", "think": true}),
        ))
        .respond_with(ndjson(&[
            think_chunk("Primero esto. "),
            think_chunk("Luego aquello. "),
            think_chunk("Y entonc"),
            think_chunk("es nunca llega"),
            done("length", 30, 4),
        ]))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .and(body_partial_json(json!({
            "model": "qwen3:4b-thinking-2507-q4_K_M",
            "raw": true,
            "format": schema.clone(),
            "options": {"num_predict": 256}
        })))
        .respond_with(ndjson(&[
            gen_chunk("{\"score\":"),
            gen_chunk("8}"),
            json!({"response": "", "done": true, "done_reason": "stop", "prompt_eval_count": 50, "eval_count": 5}),
        ]))
        .expect(1)
        .mount(&server)
        .await;
    let mut r = req(LlmRole::Critic);
    r.thinking = Thinking::Budget { max_tokens: 2 };
    r.json_schema = Some(schema);
    let out = backend(&server, true)
        .chat_detailed(r, &CancelToken::new())
        .await
        .unwrap();
    assert!(out.thinking_truncated);
    assert_eq!(out.thinking_tokens, 3);
    assert_eq!(out.response.content, "{\"score\":8}");
    // Razonamiento conservado hasta la última oración completa.
    assert_eq!(
        out.response.thinking.as_deref(),
        Some("Primero esto. Luego aquello.")
    );
    assert_eq!(out.response.tokens_in, 50);
    // Nunca se llamó al instruct: todas las peticiones fueron al modelo thinking.
    let reqs = server.received_requests().await.unwrap();
    assert_eq!(reqs.len(), 2);
    let gen_body: Value = serde_json::from_slice(&reqs[1].body).unwrap();
    assert_eq!(gen_body["model"], "qwen3:4b-thinking-2507-q4_K_M");
    let prompt = gen_body["prompt"].as_str().unwrap();
    assert!(prompt.starts_with("<|im_start|>system\nEres un asistente.<|im_end|>\n<|im_start|>user\nHola<|im_end|>\n<|im_start|>assistant\n<think>\nPrimero esto. Luego aquello."));
    assert!(prompt.ends_with("\n</think>\n\n"));
    assert_eq!(prompt.matches("<think>").count(), 1);
    assert_eq!(prompt.matches("</think>").count(), 1);
    assert!(!prompt.contains("entonc"));
}

#[tokio::test]
async fn thinking_applies_role_context_to_both_passes_and_caps_output() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .and(body_partial_json(json!({
            "think": true,
            "options": {"num_ctx": 6144, "num_predict": 66}
        })))
        .respond_with(ndjson(&[
            think_chunk("Razón uno."),
            think_chunk("Razón dos."),
            think_chunk("Continuación"),
        ]))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .and(body_partial_json(json!({
            "raw": true,
            "options": {"num_ctx": 6144, "num_predict": 64}
        })))
        .respond_with(ndjson(&[gen_chunk("Respuesta."), done("stop", 50, 5)]))
        .expect(1)
        .mount(&server)
        .await;
    let mut cfg = OllamaConfig::fast().with_thinking();
    cfg.base_url = server.uri();
    cfg.role_limits.push((
        LlmRole::Critic,
        RequestLimits {
            num_ctx: NonZeroU32::new(6144),
            max_output_tokens: NonZeroU32::new(64),
        },
    ));
    let mut request = req(LlmRole::Critic);
    request.thinking = Thinking::Budget { max_tokens: 2 };
    let detail = OllamaBackend::new(cfg)
        .unwrap()
        .chat_detailed(request, &CancelToken::new())
        .await
        .unwrap();
    assert!(detail.thinking_truncated);
    assert_eq!(detail.response.content, "Respuesta.");
}

#[tokio::test]
async fn thinking_hard_cap_without_answer_also_forces_answer() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .respond_with(ndjson(&[
            think_chunk("Idea uno.\nIdea dos a med"),
            done("length", 9, 1),
        ]))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/generate"))
        .and(body_partial_json(json!({"raw": true})))
        .respond_with(ndjson(&[
            gen_chunk("Guion."),
            json!({"response": "", "done": true, "done_reason": "stop", "eval_count": 2}),
        ]))
        .expect(1)
        .mount(&server)
        .await;
    let mut r = req(LlmRole::ScriptWriter);
    r.thinking = Thinking::Budget { max_tokens: 100 };
    let out = backend(&server, true)
        .chat_detailed(r, &CancelToken::new())
        .await
        .unwrap();
    assert!(out.thinking_truncated);
    assert_eq!(out.response.content, "Guion.");
    assert_eq!(out.response.thinking.as_deref(), Some("Idea uno."));
}

#[tokio::test]
async fn thinking_without_thinking_model_is_plain_chat() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .respond_with(ndjson(&[chunk("ok"), done("stop", 1, 1)]))
        .mount(&server)
        .await;
    let mut r = req(LlmRole::ScriptWriter);
    r.thinking = Thinking::Budget { max_tokens: 100 };
    let out = backend(&server, false)
        .chat(r, &CancelToken::new())
        .await
        .unwrap();
    assert_eq!(out.content, "ok");
}

#[tokio::test]
async fn cancel_during_silent_server_returns_in_under_2s() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .respond_with(
            ndjson(&[chunk("tarde"), done("stop", 1, 1)]).set_delay(Duration::from_secs(30)),
        )
        .mount(&server)
        .await;
    let b = backend(&server, false);
    let cancel = CancelToken::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        c2.cancel();
    });
    let t = Instant::now();
    let e = b.chat(req(LlmRole::Critic), &cancel).await.unwrap_err();
    assert_eq!(e, FerimentyError::Cancelled);
    assert!(
        t.elapsed() < Duration::from_secs(2),
        "tardó {:?}",
        t.elapsed()
    );
}

#[tokio::test]
async fn model_not_found_is_non_retryable_external() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({"error": "model not found"})))
        .mount(&server)
        .await;
    let e = backend(&server, false)
        .chat(req(LlmRole::Critic), &CancelToken::new())
        .await
        .unwrap_err();
    match e {
        FerimentyError::External {
            service,
            message,
            retryable,
        } => {
            assert_eq!(service, "ollama");
            assert!(message.contains("ollama pull"), "{message}");
            assert!(!retryable);
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn server_down_is_retryable_and_unload_remains_unconfirmed() {
    let mut cfg = OllamaConfig::fast();
    cfg.base_url = "http://127.0.0.1:1".into();
    let b = OllamaBackend::new(cfg).unwrap();
    let e = b
        .chat(req(LlmRole::Critic), &CancelToken::new())
        .await
        .unwrap_err();
    assert!(
        matches!(
            e,
            FerimentyError::External {
                retryable: true,
                ..
            }
        ),
        "{e:?}"
    );
    assert!(matches!(
        b.unload().await,
        Err(FerimentyError::External {
            retryable: true,
            ..
        })
    ));
}

#[tokio::test]
async fn mid_stream_error_line_is_reported() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .respond_with(ndjson(&[chunk("x"), json!({"error": "out of memory"})]))
        .mount(&server)
        .await;
    let e = backend(&server, false)
        .chat(req(LlmRole::Critic), &CancelToken::new())
        .await
        .unwrap_err();
    assert!(
        matches!(e, FerimentyError::External { ref message, .. } if message.contains("out of memory"))
    );
}

#[tokio::test]
async fn list_models_reads_tags() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/tags"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"models": [{"name": "a:1"}, {"name": "b:2"}]})),
        )
        .mount(&server)
        .await;
    assert_eq!(
        backend(&server, false).list_models().await.unwrap(),
        vec!["a:1", "b:2"]
    );
}

#[tokio::test]
async fn list_models_rejects_an_unrelated_service_and_redirects() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/tags"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": true})))
        .mount(&server)
        .await;
    assert!(backend(&server, false).list_models().await.is_err());
    server.reset().await;
    Mock::given(method("GET"))
        .and(path("/api/tags"))
        .respond_with(ResponseTemplate::new(302).insert_header("location", "/other"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/other"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"models": []})))
        .expect(0)
        .mount(&server)
        .await;
    assert!(backend(&server, false).list_models().await.is_err());
}

// ---------- prueba real opcional ----------

#[tokio::test]
#[ignore = "requiere Ollama real: FERIMENTY_IT_OLLAMA=1 cargo test -p ferimenty-adapter-llm-ollama -- --ignored"]
async fn real_ollama_instruct_smoke() {
    if std::env::var("FERIMENTY_IT_OLLAMA").as_deref() != Ok("1") {
        eprintln!("FERIMENTY_IT_OLLAMA!=1: omitida");
        return;
    }
    let b = OllamaBackend::new(OllamaConfig::fast()).unwrap();
    let schema = json!({
        "type": "object",
        "properties": {"score": {"type": "number"}, "comentarios": {"type": "string"}, "aprobado": {"type": "boolean"}},
        "required": ["score", "comentarios", "aprobado"]
    });
    let mut r = req(LlmRole::Critic);
    r.system = "Eres un crítico de guiones. Responde SOLO en JSON.".into();
    r.user = "Guion: Imagina que cada mañana empieza con una decisión pequeña. Empieza hoy con un solo paso.".into();
    r.json_schema = Some(schema);
    r.max_tokens = 200;
    r.temperature = 0.2;
    let t = Instant::now();
    let out = b.chat(r, &CancelToken::new()).await.unwrap();
    let secs = t.elapsed().as_secs_f32();
    eprintln!(
        "REAL: {} tokens_out en {secs:.1}s ({:.1} tok/s incl. carga), tokens_in={}, truncated={}, contenido={}",
        out.tokens_out,
        out.tokens_out as f32 / secs,
        out.tokens_in,
        out.truncated,
        out.content
    );
    let v: Value = serde_json::from_str(out.content.trim()).expect("JSON válido");
    assert!(v["score"].is_number());
    b.unload().await.unwrap();
}

#[tokio::test]
#[ignore = "requiere Ollama real y el modelo thinking"]
async fn real_ollama_thinking_budget_forcing() {
    if std::env::var("FERIMENTY_IT_OLLAMA").as_deref() != Ok("1") {
        return;
    }
    let b = OllamaBackend::new(OllamaConfig::fast().with_thinking()).unwrap();
    let schema = json!({
        "type": "object",
        "properties": {"score": {"type": "number"}, "comentarios": {"type": "string"}, "aprobado": {"type": "boolean"}},
        "required": ["score", "comentarios", "aprobado"]
    });
    let mut r = req(LlmRole::Critic);
    r.system = "Eres un crítico de guiones. Responde SOLO en JSON.".into();
    r.user = "Evalúa este guion: Imagina que cada mañana empieza con una decisión pequeña. Esa decisión se repite cientos de veces y dibuja tu camino. Empieza hoy con un solo paso.".into();
    r.json_schema = Some(schema);
    r.max_tokens = 300;
    r.temperature = 0.3;
    r.thinking = Thinking::Budget { max_tokens: 300 };
    let t = Instant::now();
    let out = b.chat_detailed(r, &CancelToken::new()).await.unwrap();
    let secs = t.elapsed().as_secs_f32();
    let total = out.response.tokens_out;
    eprintln!(
        "REAL-THINK: thinking_truncated={} thinking_tokens~{} tokens_out={total} en {secs:.1}s ({:.1} tok/s incl. carga) truncated={}\nRAZONAMIENTO(fin): ...{}\nCONTENIDO: {}",
        out.thinking_truncated,
        out.thinking_tokens,
        total as f32 / secs,
        out.response.truncated,
        out.response
            .thinking
            .as_deref()
            .unwrap_or("")
            .chars()
            .rev()
            .take(200)
            .collect::<String>()
            .chars()
            .rev()
            .collect::<String>(),
        out.response.content
    );
    let v: Value = serde_json::from_str(out.response.content.trim()).expect("JSON válido");
    assert!(v["score"].is_number());
    b.unload().await.unwrap();
}

#[tokio::test]
async fn illustrator_uses_its_configured_model_and_releases_it() {
    let server = MockServer::start().await;
    no_resident_models(&server).await;
    for model in ["scene", "illustration"] {
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .and(body_partial_json(json!({"model": model})))
            .respond_with(ndjson(&[chunk("ok"), done("stop", 1, 1)]))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/generate"))
            .and(body_partial_json(json!({"model": model, "keep_alive": 0})))
            .respond_with(ResponseTemplate::new(200))
            .expect(if model == "scene" { 2 } else { 1 })
            .mount(&server)
            .await;
    }
    let mut cfg = OllamaConfig::fast();
    cfg.base_url = server.uri();
    cfg.scene_model = "scene".into();
    cfg.illustration_model = Some("illustration".into());
    let backend = OllamaBackend::new(cfg).unwrap();
    let cancel = CancelToken::new();
    for role in [LlmRole::SceneAuthor, LlmRole::SceneIllustrator] {
        backend.chat(req(role), &cancel).await.unwrap();
    }
    backend.unload().await.unwrap();
}
