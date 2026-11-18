//! Conformidad (suite del testkit) con `say` real. Requiere macOS: `FERIMENTY_IT_MEDIA=1 cargo test
//! -p ferimenty-adapter-tts-say -- --ignored`. Los escenarios sin voz (vacío, cancelado) corren siempre.

use ferimenty_adapter_tts_say::SayTts;
use ferimenty_domain::{CancelToken, VoiceRef};
use ferimenty_ports::{SpeechRequest, SpeechSynthesizer};
use ferimenty_testkit::conformance::{block_on, tts};
use std::process::Command;

fn enabled() -> bool {
    std::env::var("FERIMENTY_IT_MEDIA").is_ok_and(|v| v == "1")
}

#[test]
fn empty_text_is_silence_of_1_5s() {
    block_on(tts::empty_text_is_silence_of_1_5s(&SayTts::default()));
}

#[test]
fn cancelled_returns_cancelled() {
    block_on(tts::cancelled_returns_cancelled(&SayTts::default()));
}

#[test]
#[ignore = "usa `say`; FERIMENTY_IT_MEDIA=1"]
fn conformance_synthesize_and_voices() {
    if !enabled() {
        return;
    }
    let t = SayTts::default();
    block_on(tts::synthesize_writes_wav_matching_duration(&t));
    block_on(tts::voices_and_version(&t));
}

#[test]
#[ignore = "usa `say` y ffprobe; FERIMENTY_IT_MEDIA=1"]
fn say_wav_is_readable_by_ffprobe_with_measured_duration() {
    if !enabled() {
        return;
    }
    let dir = std::env::temp_dir().join("ferimenty-say-it");
    let out = dir.join("b01.wav");
    let t = SayTts::default();
    let voices = block_on(t.list_voices()).unwrap();
    assert!(
        voices.iter().any(|v| v.idioma.starts_with("es")),
        "sin voces es-*"
    );
    let r = block_on(t.synthesize(
        SpeechRequest {
            text: "El hábito dibuja el camino sin que lo notes.".into(),
            voice: VoiceRef::Builtin("default".into()),
            language: "es".into(),
            out_wav: out.clone(),
        },
        &CancelToken::new(),
    ))
    .unwrap();
    assert!(r.duration_s > 0.5, "{r:?}");
    let o = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration:stream=codec_name,sample_rate,channels",
            "-of",
            "default=nw=1",
        ])
        .arg(&out)
        .output()
        .expect("ffprobe en PATH");
    let txt = String::from_utf8_lossy(&o.stdout);
    println!("ffprobe: {}", txt.replace('\n', " "));
    let dur: f32 = txt
        .lines()
        .find_map(|l| l.strip_prefix("duration="))
        .and_then(|v| v.parse().ok())
        .expect("duration en ffprobe");
    assert!(
        (dur - r.duration_s).abs() < 0.05,
        "ffprobe {dur} vs medida {}",
        r.duration_s
    );
    assert!(
        txt.contains("codec_name=pcm_s16le") && txt.contains("channels=1"),
        "{txt}"
    );
}
