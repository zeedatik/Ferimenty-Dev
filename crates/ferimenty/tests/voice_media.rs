//! ENT-3 para la subida de muestras de voz con FFmpeg REAL: la decodificación segura acepta lo que
//! debe y rechaza lo hostil o malformado, con el demuxer forzado y sin shell:
//! `FERIMENTY_IT_MEDIA=1 cargo test -p ferimenty --test voice_media -- --ignored`.

use ferimenty_adapter_ffmpeg::{FfmpegAssembler, FfmpegConfig};
use ferimenty_domain::FerimentyError;
use ferimenty_domain::logic::voice_sample::{SampleKind, sniff};
use ferimenty_ports::VideoAssembler;
use std::path::{Path, PathBuf};
use std::process::Command;

fn enabled() -> bool {
    std::env::var("FERIMENTY_IT_MEDIA").is_ok_and(|v| v == "1")
}

fn ffmpeg() -> PathBuf {
    FfmpegAssembler::new(FfmpegConfig::default())
        .unwrap()
        .ffmpeg_path()
        .to_path_buf()
}

/// Genera un archivo con FFmpeg a partir de una fuente sintética (sin voces de nadie).
fn make(dir: &Path, name: &str, secs: f32, input: &[&str], out_args: &[&str]) -> PathBuf {
    let out = dir.join(name);
    let status = Command::new(ffmpeg())
        .args(["-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg(format!("sine=frequency=220:duration={secs}"))
        .args(input)
        .args(out_args)
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success(), "ffmpeg no generó {name}");
    out
}

fn head(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap().into_iter().take(64).collect()
}

async fn normalize(path: &Path) -> Result<ferimenty_domain::VoiceSampleInfo, FerimentyError> {
    let a = FfmpegAssembler::new(FfmpegConfig::default()).unwrap();
    let kind = sniff(&head(path)).map_or("wav", SampleKind::ffmpeg_format);
    let out = path.with_extension("norm.wav");
    a.normalize_voice_sample(path, kind, &out, 3.0, 60.0, 30.0)
        .await
}

fn code(e: FerimentyError) -> String {
    match e {
        FerimentyError::Validation(r) => r.errors[0].code.clone(),
        other => format!("{other:?}"),
    }
}

fn probe(path: &Path) -> (f32, String, String) {
    let o = Command::new(ffmpeg().with_file_name("ffprobe"))
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=sample_rate,channels,codec_name:format=duration",
            "-of",
            "default=nw=1",
        ])
        .arg(path)
        .output()
        .unwrap();
    let t = String::from_utf8_lossy(&o.stdout).to_string();
    let get = |k: &str| {
        t.lines()
            .find_map(|l| l.strip_prefix(&format!("{k}=")))
            .unwrap_or("")
            .to_string()
    };
    (
        get("duration").parse().unwrap_or(0.0),
        format!("{}Hz/{}ch", get("sample_rate"), get("channels")),
        get("codec_name"),
    )
}

#[tokio::test]
#[ignore = "FERIMENTY_IT_MEDIA=1: FFmpeg real"]
async fn accepted_formats_become_mono_24k_wav_trimmed_to_30_s() {
    if !enabled() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let cases = [
        ("a.wav", vec!["-ar", "44100", "-ac", "2"], 5.0, "wav"),
        ("b.mp3", vec!["-c:a", "libmp3lame"], 5.0, "mp3"),
        ("c.ogg", vec!["-c:a", "libvorbis"], 5.0, "ogg"),
        ("d.flac", vec!["-c:a", "flac"], 5.0, "flac"),
        ("e.m4a", vec!["-c:a", "aac"], 5.0, "m4a"),
        // Formato raro: mu-law de 8 kHz en WAV.
        (
            "f.wav",
            vec!["-c:a", "pcm_mulaw", "-ar", "8000"],
            5.0,
            "mulaw",
        ),
        // Más de 30 s: se recorta a 30.
        ("g.wav", vec!["-ar", "48000"], 45.0, "larga"),
    ];
    for (name, args, secs, tag) in cases {
        let f = make(d.path(), name, secs, &[], &args);
        let info = normalize(&f)
            .await
            .unwrap_or_else(|e| panic!("{tag}: {e:?}"));
        let (dur, fmt, codec) = probe(&f.with_extension("norm.wav"));
        assert_eq!(fmt, "24000Hz/1ch", "{tag}");
        assert_eq!(codec, "pcm_s16le", "{tag}");
        let want = secs.min(30.0);
        assert!((dur - want).abs() < 0.3, "{tag}: dur {dur} vs {want}");
        assert!((info.duration_s - want).abs() < 0.3, "{tag}");
        assert!(info.mean_dbfs > -40.0, "{tag}: {}", info.mean_dbfs);
    }
}

#[tokio::test]
#[ignore = "FERIMENTY_IT_MEDIA=1: FFmpeg real"]
async fn out_of_range_silent_video_and_malformed_files_are_rejected() {
    if !enabled() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    // Corta, larga y justo en el borde.
    assert_eq!(
        code(
            normalize(&make(d.path(), "c.wav", 1.5, &[], &[]))
                .await
                .unwrap_err()
        ),
        "sample_too_short"
    );
    assert_eq!(
        code(
            normalize(&make(d.path(), "l.wav", 75.0, &[], &[]))
                .await
                .unwrap_err()
        ),
        "sample_too_long"
    );
    normalize(&make(d.path(), "ok3.wav", 3.2, &[], &[]))
        .await
        .unwrap();
    // Silencio.
    let silent = d.path().join("s.wav");
    assert!(
        Command::new(ffmpeg())
            .args([
                "-nostdin",
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=24000:cl=mono",
                "-t",
                "5"
            ])
            .arg(&silent)
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(code(normalize(&silent).await.unwrap_err()), "sample_silent");
    // Un MP4 con vídeo no es solo audio.
    let video = d.path().join("v.mp4");
    assert!(
        Command::new(ffmpeg())
            .args([
                "-nostdin",
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=64x64:d=4",
                "-f",
                "lavfi",
                "-i",
                "sine=duration=4",
                "-shortest"
            ])
            .arg(&video)
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(
        code(normalize(&video).await.unwrap_err()),
        "sample_not_audio_only"
    );
    // WAV truncado: la cabecera dice 30 s y el archivo trae menos de 1 s.
    let wav = make(d.path(), "t.wav", 30.0, &[], &["-ar", "24000"]);
    let mut bytes = std::fs::read(&wav).unwrap();
    bytes.truncate(44 + 24_000 * 2 / 2);
    let cut = d.path().join("cut.wav");
    std::fs::write(&cut, &bytes).unwrap();
    let e = code(normalize(&cut).await.unwrap_err());
    assert!(
        matches!(e.as_str(), "sample_too_short" | "sample_malformed"),
        "{e}"
    );
    // Solo la cabecera (duración 0) y firma WAV con cuerpo basura.
    let hdr = d.path().join("h.wav");
    std::fs::write(&hdr, &std::fs::read(&wav).unwrap()[..44]).unwrap();
    let e = code(normalize(&hdr).await.unwrap_err());
    assert!(
        matches!(
            e.as_str(),
            "sample_empty" | "sample_too_short" | "sample_malformed"
        ),
        "{e}"
    );
    let junk = d.path().join("j.wav");
    let mut b = b"RIFF\xFF\xFF\xFF\x7FWAVEfmt ".to_vec();
    b.extend((0..4000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8));
    std::fs::write(&junk, b).unwrap();
    assert_eq!(
        code(normalize(&junk).await.unwrap_err()),
        "sample_malformed"
    );
}

#[tokio::test]
#[ignore = "FERIMENTY_IT_MEDIA=1: FFmpeg real"]
async fn disguised_files_never_reach_ffmpeg_and_odd_names_are_just_names() {
    if !enabled() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    // Detección por contenido: ejecutable, script y listas de reproducción renombrados a .wav.
    for (name, body) in [
        (
            "elf.wav",
            b"\x7FELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec(),
        ),
        (
            "sh.wav",
            b"#!/bin/sh\ntouch /tmp/pwned-voice\n\n\n\n".to_vec(),
        ),
        (
            "m3u.wav",
            b"#EXTM3U\n#EXT-X-VERSION:3\nfile:///etc/passwd\n".to_vec(),
        ),
        (
            "concat.wav",
            b"ffconcat version 1.0\nfile '/etc/passwd'\n".to_vec(),
        ),
    ] {
        let p = d.path().join(name);
        std::fs::write(&p, &body).unwrap();
        assert_eq!(sniff(&head(&p)), None, "{name}");
    }
    assert!(!Path::new("/tmp/pwned-voice").exists());
    // Aunque algo pasara por encima del detector, el demuxer forzado a `wav` lo rechaza.
    let p = d.path().join("m3u2.wav");
    std::fs::write(&p, b"#EXTM3U\nfile:///etc/passwd\n").unwrap();
    let a = FfmpegAssembler::new(FfmpegConfig::default()).unwrap();
    let e = a
        .normalize_voice_sample(&p, "wav", &d.path().join("o.wav"), 3.0, 60.0, 30.0)
        .await
        .unwrap_err();
    assert_eq!(code(e), "sample_malformed");
    // Un nombre con comillas, `$()` y punto y coma es un nombre: no hay shell.
    let weird = d.path().join("a b'c$(touch pwned-name);d.wav");
    let src = make(d.path(), "plain.wav", 4.0, &[], &[]);
    std::fs::copy(&src, &weird).unwrap();
    normalize(&weird).await.unwrap();
    assert!(!d.path().join("pwned-name").exists());
}
