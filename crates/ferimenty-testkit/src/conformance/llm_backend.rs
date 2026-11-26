use ferimenty_domain::{CancelToken, FerimentyError};
use ferimenty_ports::{ChatRequest, LlmBackend, LlmRole, Thinking};

fn req(role: LlmRole) -> ChatRequest {
    ChatRequest {
        role,
        system: "Eres un asistente.".into(),
        user: "Escribe sobre hábitos. tipo solo b01".into(),
        json_schema: None,
        temperature: 0.0,
        max_tokens: 512,
        thinking: Thinking::Off,
        stream_to: None,
    }
}

pub async fn every_role_returns_content(l: &dyn LlmBackend) {
    for role in [
        LlmRole::ScriptWriter,
        LlmRole::Critic,
        LlmRole::Segmenter,
        LlmRole::SceneAuthor,
        LlmRole::SceneFixer,
        LlmRole::SceneDirector,
        LlmRole::SceneIllustrator,
        LlmRole::MemoryExtractor,
    ] {
        let r = l.chat(req(role), &CancelToken::new()).await.unwrap();
        assert!(!r.content.trim().is_empty(), "{role:?}: contenido vacío");
        assert!(
            !r.truncated,
            "{role:?}: no debe truncarse con max_tokens holgado"
        );
    }
}

pub async fn cancelled_token_returns_cancelled(l: &dyn LlmBackend) {
    let c = CancelToken::new();
    c.cancel();
    let e = l.chat(req(LlmRole::Critic), &c).await.unwrap_err();
    assert_eq!(e, FerimentyError::Cancelled);
}

pub async fn describe_and_unload(l: &dyn LlmBackend) {
    let d = l.describe();
    assert!(!d.adapter.is_empty() && !d.model.is_empty());
    l.unload().await.unwrap();
}
