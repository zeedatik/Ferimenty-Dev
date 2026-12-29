use crate::sha256_hex;
use ferimenty_domain::{CancelToken, FerimentyError};
use ferimenty_ports::{
    CaptureLevel, CaptureRequest, MotionCapturer, MotionRequest, ProgressSink, SceneCapturer,
};

fn request(dir: &tempfile::TempDir) -> CaptureRequest {
    CaptureRequest {
        html: "<html><body style=\"margin:0;background:#eee\"><h1>Hola</h1></body></html>".into(),
        assets_dir: dir.path().to_path_buf(),
        width: 270,
        height: 480,
        scale: 1,
        out_png: dir.path().join("png/s01.png"),
        level: CaptureLevel::Dom,
    }
}

pub async fn capture_writes_png_of_requested_size(c: &dyn SceneCapturer) {
    let dir = tempfile::tempdir().unwrap();
    let req = request(&dir);
    let r = c.capture(req.clone(), &CancelToken::new()).await.unwrap();
    assert_eq!((r.width, r.height), (270, 480));
    let bytes = std::fs::read(&req.out_png).expect("PNG escrito");
    assert_eq!(&bytes[1..4], b"PNG");
    assert_eq!(r.sha256, sha256_hex(&bytes));
    let img = image::load_from_memory(&bytes).unwrap();
    assert_eq!((img.width(), img.height()), (270, 480));
    assert!(!c.version().is_empty());
}

pub async fn cancelled_returns_cancelled(c: &dyn SceneCapturer) {
    let dir = tempfile::tempdir().unwrap();
    let t = CancelToken::new();
    t.cancel();
    let e = c.capture(request(&dir), &t).await.unwrap_err();
    assert_eq!(e, FerimentyError::Cancelled);
}

struct NoProgress;

impl ProgressSink for NoProgress {
    fn emit(&self, _: u32, _: u32, _: &str) {}
}

fn motion_request(dir: &tempfile::TempDir, frames: u32) -> MotionRequest {
    MotionRequest {
        scene_3d: None,
        html: "<html><body></body></html>".into(),
        assets_dir: dir.path().to_path_buf(),
        width: 270,
        height: 480,
        fps: 30,
        frames,
        out_dir: dir.path().join("frames"),
    }
}

/// Contrato de `MotionCapturer`: `frames` archivos `f00001.jpg`... en `out_dir`.
pub async fn motion_writes_numbered_frames(c: &dyn MotionCapturer) {
    let dir = tempfile::tempdir().unwrap();
    let req = motion_request(&dir, 3);
    let r = c
        .capture_frames(req.clone(), &NoProgress, &CancelToken::new())
        .await
        .unwrap();
    assert_eq!(r.frames, 3);
    assert!(r.distinct_frames >= 1 && r.distinct_frames <= 3);
    for i in 1..=3 {
        assert!(req.out_dir.join(format!("f{i:05}.jpg")).is_file());
    }
    assert!(!c.motion_version().is_empty());
}

pub async fn motion_cancelled_returns_cancelled(c: &dyn MotionCapturer) {
    let dir = tempfile::tempdir().unwrap();
    let t = CancelToken::new();
    t.cancel();
    let e = c
        .capture_frames(motion_request(&dir, 2), &NoProgress, &t)
        .await
        .unwrap_err();
    assert_eq!(e, FerimentyError::Cancelled);
}
