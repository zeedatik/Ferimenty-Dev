//! Salida `rgb24` del motor 3D, con motores falsos (`/bin/sh`).
#![cfg(unix)]

use ferimenty_adapter_capture_chromium::{ChromiumCapturer, ChromiumConfig};
use ferimenty_ports::{MotionCapturer, MotionRequest, RawFrames};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn engine(dir: &Path, body: &str, rgb24: bool) -> ChromiumCapturer {
    let bin = dir.join("ferimenty-3d");
    let log = dir.join("log");
    let text = format!("#!/bin/sh\necho \"$$ $*\" >> '{}'\n{body}\n", log.display());
    std::fs::write(&bin, text).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    ChromiumCapturer::new(ChromiumConfig {
        engine_3d: Some(bin),
        rgb24,
        ..Default::default()
    })
}

fn launches(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

// Un motor nuevo: W*H*3*N ceros.
const NEW: &str = "cat > /dev/null\nhead -c $(($3 * $4 * 3 * $6)) /dev/zero";
// Uno anterior rechaza el subcomando.
const OLD: &str =
    "cat > /dev/null\necho '{\"ok\":false,\"error\":\"consulta --help\"}' >&2\nexit 1";

fn request(dir: &Path) -> MotionRequest {
    MotionRequest {
        scene_3d: Some("{}".into()),
        html: String::new(),
        assets_dir: dir.into(),
        width: 32,
        height: 32,
        fps: 30,
        frames: 4,
        out_dir: dir.join("sin-usar"),
    }
}

async fn drain(stream: &mut dyn RawFrames) -> usize {
    let (mut buf, mut total) = ([0u8; 4096], 0);
    loop {
        match stream.read(&mut buf).await.unwrap() {
            0 => return total,
            n => total += n,
        }
    }
}

#[tokio::test]
async fn rgb24_is_probed_once_and_an_old_engine_stays_on_jpeg() {
    for (body, expected) in [(NEW, true), (OLD, false)] {
        let dir = tempfile::tempdir().unwrap();
        let capturer = engine(dir.path(), body, true);
        assert_eq!(capturer.reads_rgb24().await, expected);
        assert_eq!(capturer.reads_rgb24().await, expected);
        assert_eq!(launches(dir.path()).len(), 1);
    }
}

#[tokio::test]
async fn forcing_jpeg_never_launches_the_engine() {
    let dir = tempfile::tempdir().unwrap();
    assert!(!engine(dir.path(), NEW, false).reads_rgb24().await);
    assert!(launches(dir.path()).is_empty());
}

#[tokio::test]
async fn the_stream_reports_bytes_errors_and_abort_reaps_the_process() {
    let dir = tempfile::tempdir().unwrap();
    let capturer = engine(dir.path(), NEW, true);
    let mut stream = capturer.open_rgb24(request(dir.path())).await.unwrap();
    assert_eq!(drain(stream.as_mut()).await, 32 * 32 * 3 * 4);
    stream.finish().await.unwrap();
    assert!(!dir.path().join("sin-usar").exists());

    let capturer = engine(
        dir.path(),
        "cat > /dev/null\nhead -c 100 /dev/zero\necho '{\"error\":\"se rompió en /Users/ana/x\"}' >&2\nexit 1",
        true,
    );
    let mut stream = capturer.open_rgb24(request(dir.path())).await.unwrap();
    assert_eq!(drain(stream.as_mut()).await, 100);
    let error = stream.finish().await.unwrap_err().to_string();
    assert!(
        error.contains("se rompió en <ruta>") && !error.contains("ana"),
        "{error}"
    );

    let capturer = engine(dir.path(), "exec sleep 30", true);
    let mut stream = capturer.open_rgb24(request(dir.path())).await.unwrap();
    while launches(dir.path()).len() < 3 {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    stream.abort().await;
    let pid = launches(dir.path())[2]
        .split(' ')
        .next()
        .unwrap()
        .to_owned();
    let alive = std::process::Command::new("/bin/kill")
        .args(["-0", &pid])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success();
    assert!(!alive, "el motor {pid} sigue vivo");
}

#[tokio::test]
async fn editor_probes_single_frame_once_and_keeps_legacy_rgb_available() {
    let poster = r#"cat >/dev/null
if [ "$1" = poster ]; then head -c $(($3 * $4 * 3)) /dev/zero
else head -c $(($3 * $4 * 3 * $6)) /dev/zero; fi"#;
    for (body, supported) in [(poster, true), (NEW, false)] {
        let dir = tempfile::tempdir().unwrap();
        let capturer = engine(dir.path(), body, true);
        let mut req = request(dir.path());
        req.frames = 3;
        for _ in 0..2 {
            let stream = capturer.open_poster_rgb24(&req).await.unwrap();
            assert_eq!(stream.is_some(), supported);
            if let Some(mut stream) = stream {
                assert_eq!(drain(stream.as_mut()).await, 32 * 32 * 3);
                stream.finish().await.unwrap();
            }
        }
        assert_eq!(launches(dir.path()).len(), if supported { 3 } else { 1 });
        let mut full = capturer.open_rgb24(req).await.unwrap();
        assert_eq!(drain(full.as_mut()).await, 32 * 32 * 3 * 3);
        full.finish().await.unwrap();
    }
}
