//! Suites de `SpeechSynthesizer` y `SubtitleAligner`.

use crate::audio::{wav_info, write_silence_wav};
use ferimenty_domain::{CancelToken, FerimentyError, VoiceRef};
use ferimenty_ports::{SpeechRequest, SpeechSynthesizer, SubtitleAligner};

fn request(dir: &tempfile::TempDir, text: &str) -> SpeechRequest {
    SpeechRequest {
        text: text.into(),
        voice: VoiceRef::Builtin("default".into()),
        language: "es".into(),
        out_wav: dir.path().join("audio/b01.wav"),
    }
}

pub async fn synthesize_writes_wav_matching_duration(t: &dyn SpeechSynthesizer) {
    let dir = tempfile::tempdir().unwrap();
    let req = request(&dir, "uno dos tres cuatro cinco seis siete ocho");
    let r = t
        .synthesize(req.clone(), &CancelToken::new())
        .await
        .unwrap();
    assert!(r.duration_s > 0.5, "{r:?}");
    let (d, rate) = wav_info(&req.out_wav).expect("WAV legible");
    assert!(
        (d - r.duration_s).abs() < 0.1,
        "wav {d} vs result {}",
        r.duration_s
    );
    assert_eq!(rate, r.sample_rate);
}

pub async fn empty_text_is_silence_of_1_5s(t: &dyn SpeechSynthesizer) {
    let dir = tempfile::tempdir().unwrap();
    let req = request(&dir, "");
    let r = t
        .synthesize(req.clone(), &CancelToken::new())
        .await
        .unwrap();
    assert!((r.duration_s - 1.5).abs() < 0.1, "{r:?}");
    assert!((wav_info(&req.out_wav).unwrap().0 - 1.5).abs() < 0.1);
}

pub async fn voices_and_version(t: &dyn SpeechSynthesizer) {
    assert!(!t.list_voices().await.unwrap().is_empty());
    assert!(!t.version().is_empty());
}

pub async fn cancelled_returns_cancelled(t: &dyn SpeechSynthesizer) {
    let dir = tempfile::tempdir().unwrap();
    let c = CancelToken::new();
    c.cancel();
    let e = t
        .synthesize(request(&dir, "hola mundo"), &c)
        .await
        .unwrap_err();
    assert_eq!(e, FerimentyError::Cancelled);
}

pub async fn align_covers_all_words_monotonic(a: &dyn SubtitleAligner) {
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("a.wav");
    write_silence_wav(&wav, 4.0).unwrap();
    let text = "El hábito dibuja el camino sin que lo notes";
    let w = a.align(&wav, text, "es", 4.0).await.unwrap();
    assert_eq!(w.len(), text.split_whitespace().count());
    let mut prev = 0.0f32;
    for (x, expect) in w.iter().zip(text.split_whitespace()) {
        assert_eq!(x.texto, expect);
        assert!(x.inicio_seg >= prev - 1e-3, "inicio no decreciente: {x:?}");
        assert!(x.fin_seg >= x.inicio_seg, "{x:?}");
        prev = x.inicio_seg;
    }
    assert!(w.first().unwrap().inicio_seg >= 0.0);
    assert!(w.last().unwrap().fin_seg <= 4.0 + 0.05);
}

pub async fn align_empty_text_is_empty(a: &dyn SubtitleAligner) {
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("a.wav");
    write_silence_wav(&wav, 1.5).unwrap();
    assert!(a.align(&wav, "", "es", 1.5).await.unwrap().is_empty());
}
