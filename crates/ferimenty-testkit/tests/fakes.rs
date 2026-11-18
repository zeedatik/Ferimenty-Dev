//! Comportamiento propio de los fakes (no es contrato de los adaptadores reales).

use ferimenty_domain::{BeatType, CancelToken, Clock, FerimentyError, Phase, SceneSpec, VoiceRef};
use ferimenty_ports::{
    CaptureLevel, CaptureRequest, ChatRequest, LlmBackend, LlmRole, SceneCapturer, SpeechRequest,
    SpeechSynthesizer, Thinking,
};
use ferimenty_testkit::{FakeCapturer, FakeLlm, FakeTts, FixedClock, Reply, wav_duration};
use serde_json::Value;

fn req(role: LlmRole, user: &str) -> ChatRequest {
    ChatRequest {
        role,
        system: "sys".into(),
        user: user.into(),
        json_schema: None,
        temperature: 0.0,
        max_tokens: 1024,
        thinking: Thinking::Off,
        stream_to: None,
    }
}

async fn chat(l: &FakeLlm, role: LlmRole, user: &str) -> ferimenty_ports::ChatResponse {
    l.chat(req(role, user), &CancelToken::new()).await.unwrap()
}

#[tokio::test]
async fn script_has_six_sentences_and_critic_scores_8_5() {
    let l = FakeLlm::new();
    let s = chat(&l, LlmRole::ScriptWriter, "tema").await.content;
    assert_eq!(s.matches('.').count(), 6);
    let c: Value = serde_json::from_str(&chat(&l, LlmRole::Critic, "x").await.content).unwrap();
    assert_eq!(c["score"], 8.5);
}

#[tokio::test]
async fn segmenter_honors_nodos_objetivo_and_is_stable() {
    let l = FakeLlm::new();
    let u = "nodos_objetivo: 12\nImagina que cada mañana empieza con una decisión pequeña.";
    let a = chat(&l, LlmRole::Segmenter, u).await.content;
    assert_eq!(
        a,
        chat(&l, LlmRole::Segmenter, u).await.content,
        "determinista"
    );
    let v: Value = serde_json::from_str(&a).unwrap();
    let nodos = v["nodos"].as_array().unwrap();
    assert_eq!(nodos.len(), 12);
    assert_eq!(nodos[0]["tipo"], "title");
    assert_eq!(nodos[11]["tipo"], "cta");
    for n in nodos {
        serde_json::from_value::<BeatType>(n["tipo"].clone()).unwrap();
        serde_json::from_value::<Phase>(n["fase"].clone()).unwrap();
    }
}

#[tokio::test]
async fn scene_author_emits_valid_scene_spec_for_every_beat_type() {
    let l = FakeLlm::new();
    for tipo in [
        "title", "solo", "duo", "prop", "compare", "thought", "alert", "stat", "quote", "list",
        "cta",
    ] {
        let u = format!("beat_id b07 tipo: {tipo} aspecto 16:9");
        let out = chat(&l, LlmRole::SceneAuthor, &u).await.content;
        let spec: SceneSpec = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{tipo}: {e}"));
        assert_eq!(spec.beat_id, "b07");
        assert_eq!(spec.scene_id, "s07");
    }
}

#[tokio::test]
async fn scripted_modes_force_invalid_truncated_think_and_errors() {
    let l = FakeLlm::scripted(vec![
        Reply::Truncated,
        Reply::Invalid,
        Reply::Think,
        Reply::Text("hola".into()),
        Reply::Error(FerimentyError::External {
            service: "ollama".into(),
            message: "caído".into(),
            retryable: true,
        }),
    ]);
    let t = chat(&l, LlmRole::SceneAuthor, "b01").await;
    assert!(t.truncated && serde_json::from_str::<Value>(&t.content).is_err());
    let i = chat(&l, LlmRole::Critic, "x").await;
    assert!(serde_json::from_str::<Value>(&i.content).is_err());
    let th = chat(&l, LlmRole::Critic, "x").await;
    assert!(th.content.starts_with("<think>") && th.content.contains("</think>"));
    assert_eq!(chat(&l, LlmRole::Critic, "x").await.content, "hola");
    assert!(
        l.chat(req(LlmRole::Critic, "x"), &CancelToken::new())
            .await
            .is_err()
    );
    // Guion agotado: vuelve a la salida válida.
    let v: Value = serde_json::from_str(&chat(&l, LlmRole::Critic, "x").await.content).unwrap();
    assert_eq!(v["score"], 8.5);
    assert_eq!(l.call_count(), 6);
}

#[tokio::test]
async fn with_think_wraps_every_valid_reply() {
    let l = FakeLlm::new().with_think();
    assert!(
        chat(&l, LlmRole::ScriptWriter, "x")
            .await
            .content
            .starts_with("<think>")
    );
}

#[tokio::test]
async fn tts_duration_is_words_over_2_7() {
    let dir = tempfile::tempdir().unwrap();
    let text = "uno dos tres cuatro cinco seis siete ocho nueve diez once doce trece";
    let out = dir.path().join("a.wav");
    let r = FakeTts::new()
        .synthesize(
            SpeechRequest {
                text: text.into(),
                voice: VoiceRef::Builtin("default".into()),
                language: "es".into(),
                out_wav: out.clone(),
            },
            &CancelToken::new(),
        )
        .await
        .unwrap();
    assert!((r.duration_s - 13.0 / 2.7).abs() < 0.01);
    assert!((wav_duration(&out).unwrap() - r.duration_s).abs() < 0.01);
}

#[tokio::test]
async fn capturer_hash_is_stable_and_differs_by_spec() {
    let dir = tempfile::tempdir().unwrap();
    let cap = FakeCapturer::new();
    let go = |html: &str, name: &str| CaptureRequest {
        html: html.into(),
        assets_dir: dir.path().into(),
        width: 32,
        height: 32,
        scale: 1,
        out_png: dir.path().join(name),
        level: CaptureLevel::Dom,
    };
    let t = CancelToken::new();
    let a1 = cap.capture(go("<a>", "1.png"), &t).await.unwrap();
    let a2 = cap.capture(go("<a>", "2.png"), &t).await.unwrap();
    let b = cap.capture(go("<b>", "3.png"), &t).await.unwrap();
    assert_eq!(a1.sha256, a2.sha256);
    assert_ne!(a1.sha256, b.sha256);
}

#[test]
fn fixed_clock_advances_only_on_demand() {
    let c = FixedClock::default();
    let t = c.now();
    assert_eq!(t, c.now());
    c.advance(chrono::Duration::seconds(5));
    assert_eq!((c.now() - t).num_seconds(), 5);
}
