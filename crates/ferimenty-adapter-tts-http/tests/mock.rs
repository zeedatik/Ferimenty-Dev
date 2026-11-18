//! Cliente HTTP contra un sidecar simulado (`wiremock`) + suite de conformidad del testkit.

use ferimenty_adapter_tts_http::{HttpTts, HttpTtsConfig};
use ferimenty_domain::{CancelToken, FerimentyError, VoiceRef};
use ferimenty_ports::{SpeechRequest, SpeechSynthesizer};
use ferimenty_testkit::conformance::{block_on, tts};
use ferimenty_testkit::{wav_duration, write_wav};
use std::time::Duration;
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// WAV de tonos de `secs` segundos a 22.05 kHz.
fn tone(secs: f32) -> Vec<u8> {
    let dir = std::env::temp_dir().join(format!("tts-http-tone-{}", std::process::id()));
    let p = dir.join(format!("{secs}.wav"));
    let n = (secs * 22_050.0) as usize;
    let s: Vec<i16> = (0..n)
        .map(|i| ((i as f32 * 0.05).sin() * 8000.0) as i16)
        .collect();
    write_wav(&p, &s, 22_050).unwrap();
    std::fs::read(p).unwrap()
}

async fn sidecar() -> MockServer {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/synthesize"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(tone(2.0), "audio/wav"))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/voices"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            r#"{"voices":[{"id":"ana","nombre":"Ana","idioma":"es-MX","tipo":"builtin"}]}"#,
            "application/json",
        ))
        .mount(&s)
        .await;
    s
}

fn client(s: &MockServer) -> HttpTts {
    HttpTts::new(HttpTtsConfig::new(s.uri())).unwrap()
}

fn req(dir: &std::path::Path, text: &str, voice: VoiceRef) -> SpeechRequest {
    SpeechRequest {
        text: text.into(),
        voice,
        language: "es".into(),
        out_wav: dir.join("audio/b01.wav"),
    }
}

mod conformance {
    use super::*;
    // Cada escenario crea su propio servidor (el macro evalúa la expresión por prueba).
    ferimenty_testkit::tts_suite!(http, {
        let s = Box::leak(Box::new(sidecar().await));
        client(s)
    });
}

#[test]
fn sends_voice_and_text_and_measures_duration() {
    block_on(async {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/synthesize"))
            .and(body_string_contains(r#""text":"Hola \"mundo\"""#))
            .and(body_string_contains(
                r#""voice":{"kind":"sample","path":"voces/mia.wav"}"#,
            ))
            .respond_with(ResponseTemplate::new(200).set_body_raw(tone(1.25), "audio/wav"))
            .expect(1)
            .mount(&s)
            .await;
        let d = std::env::temp_dir().join("tts-http-it1");
        let r = client(&s)
            .synthesize(
                req(
                    &d,
                    "Hola \"mundo\"",
                    VoiceRef::Sample("voces/mia.wav".into()),
                ),
                &CancelToken::new(),
            )
            .await
            .unwrap();
        assert!((r.duration_s - 1.25).abs() < 0.01, "{r:?}");
        assert_eq!(r.sample_rate, 22_050);
        assert!((wav_duration(&d.join("audio/b01.wav")).unwrap() - 1.25).abs() < 0.01);
    });
}

#[test]
fn empty_text_does_not_call_the_sidecar() {
    block_on(async {
        let s = MockServer::start().await; // sin mocks: cualquier llamada daría 404
        let d = std::env::temp_dir().join("tts-http-it2");
        let r = client(&s)
            .synthesize(
                req(&d, "  ", VoiceRef::Builtin("ana".into())),
                &CancelToken::new(),
            )
            .await
            .unwrap();
        assert!((r.duration_s - 1.5).abs() < 0.01);
        assert!(s.received_requests().await.unwrap().is_empty());
    });
}

#[test]
fn http_errors_map_to_external_with_retryable_flag() {
    block_on(async {
        for (code, retry) in [(500u16, true), (503, true), (422, false)] {
            let s = MockServer::start().await;
            Mock::given(method("POST"))
                .respond_with(ResponseTemplate::new(code).set_body_string("nope"))
                .mount(&s)
                .await;
            let d = std::env::temp_dir().join("tts-http-it3");
            let e = client(&s)
                .synthesize(
                    req(&d, "hola", VoiceRef::Builtin("x".into())),
                    &CancelToken::new(),
                )
                .await
                .unwrap_err();
            match e {
                FerimentyError::External {
                    retryable, message, ..
                } => {
                    assert_eq!(retryable, retry, "{code}");
                    assert!(message.contains(&code.to_string()), "{message}");
                }
                o => panic!("{o:?}"),
            }
        }
    });
}

#[test]
fn garbage_body_is_not_a_wav() {
    block_on(async {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string("no soy un wav"))
            .mount(&s)
            .await;
        let d = std::env::temp_dir().join("tts-http-it4");
        let e = client(&s)
            .synthesize(
                req(&d, "hola", VoiceRef::Builtin("x".into())),
                &CancelToken::new(),
            )
            .await
            .unwrap_err();
        assert!(
            matches!(
                e,
                FerimentyError::External {
                    retryable: false,
                    ..
                }
            ),
            "{e:?}"
        );
        assert!(!d.join("audio/b01.wav").exists());
    });
}

#[test]
fn cancel_during_slow_response() {
    block_on(async {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_delay(Duration::from_secs(10))
                    .set_body_raw(tone(1.0), "audio/wav"),
            )
            .mount(&s)
            .await;
        let c = CancelToken::new();
        let c2 = c.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(150)).await;
            c2.cancel();
        });
        let d = std::env::temp_dir().join("tts-http-it5");
        let t = std::time::Instant::now();
        let e = client(&s)
            .synthesize(req(&d, "hola", VoiceRef::Builtin("x".into())), &c)
            .await
            .unwrap_err();
        assert_eq!(e, FerimentyError::Cancelled);
        assert!(t.elapsed() < Duration::from_secs(3));
    });
}

#[test]
fn unreachable_sidecar_is_retryable_external() {
    block_on(async {
        let t = HttpTts::new(HttpTtsConfig::new("http://127.0.0.1:1")).unwrap();
        let d = std::env::temp_dir().join("tts-http-it6");
        let e = t
            .synthesize(
                req(&d, "hola", VoiceRef::Builtin("x".into())),
                &CancelToken::new(),
            )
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
    });
}

/// Criterio N4 (3): cliente contra wiremock (también corre sin `--ignored`; con
/// `FERIMENTY_IT_MEDIA=1` se declara explícitamente).
#[test]
#[ignore = "criterio N4: FERIMENTY_IT_MEDIA=1"]
fn it_media_client_against_wiremock() {
    if std::env::var("FERIMENTY_IT_MEDIA").is_ok_and(|v| v == "1") {
        block_on(async {
            let s = sidecar().await;
            let c = client(&s);
            assert_eq!(c.list_voices().await.unwrap()[0].id, "ana");
            let d = std::env::temp_dir().join("tts-http-it7");
            tts::synthesize_writes_wav_matching_duration(&c).await;
            let r = c
                .synthesize(
                    req(&d, "uno dos tres", VoiceRef::Builtin("ana".into())),
                    &CancelToken::new(),
                )
                .await
                .unwrap();
            assert!(r.duration_s > 0.5);
        });
    }
}
