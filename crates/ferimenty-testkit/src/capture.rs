//! `FakeCapturer`: PNG plano con el hash del html en el pixel (0,0).

use crate::sha256_hex;
use async_trait::async_trait;
use ferimenty_domain::{CancelToken, FerimentyError};
use ferimenty_ports::{
    CaptureRequest, CaptureResult, MotionCapturer, MotionRequest, MotionResult, ProgressSink,
    SceneCapturer,
};
use image::{ImageBuffer, ImageFormat, Rgb};
use sha2::{Digest, Sha256};
use std::io::Cursor;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
pub struct FakeCapturer {
    calls: AtomicUsize,
    motion_calls: AtomicUsize,
}

impl FakeCapturer {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
    /// Secuencias de fotogramas capturadas (motor `animated_html`).
    pub fn motion_calls(&self) -> usize {
        self.motion_calls.load(Ordering::SeqCst)
    }
}

/// Fotogramas sintéticos: cabecera JPEG mínima y un cuerpo que depende del fotograma. Solo los
/// consume `FakeAssembler`; no son imágenes decodificables.
#[async_trait]
impl MotionCapturer for FakeCapturer {
    async fn capture_frames(
        &self,
        req: MotionRequest,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<MotionResult, FerimentyError> {
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        if req.frames == 0 {
            return Err(FerimentyError::Internal("0 fotogramas".into()));
        }
        self.motion_calls.fetch_add(1, Ordering::SeqCst);
        std::fs::create_dir_all(&req.out_dir)
            .map_err(|e| FerimentyError::Internal(e.to_string()))?;
        let moving = req.html.contains("__setTime");
        let seed = Sha256::digest(req.html.as_bytes());
        let mut first = String::new();
        for i in 0..req.frames {
            if cancel.is_cancelled() {
                return Err(FerimentyError::Cancelled);
            }
            let step = if moving { i } else { 0 };
            let mut bytes = vec![0xff, 0xd8, seed[0], seed[1]];
            bytes.extend_from_slice(&step.to_be_bytes());
            bytes.extend_from_slice(&[0xff, 0xd9]);
            if i == 0 {
                first = sha256_hex(&bytes);
            }
            std::fs::write(req.out_dir.join(format!("f{:05}.jpg", i + 1)), &bytes)
                .map_err(|e| FerimentyError::Internal(e.to_string()))?;
        }
        progress.emit(req.frames, req.frames, "fotogramas");
        Ok(MotionResult {
            frames: req.frames,
            width: req.width,
            height: req.height,
            distinct_frames: if moving { req.frames } else { 1 },
            first_sha256: first,
        })
    }

    fn motion_version(&self) -> String {
        "fake-motion-1".into()
    }
}

#[async_trait]
impl SceneCapturer for FakeCapturer {
    async fn capture(
        &self,
        req: CaptureRequest,
        cancel: &CancelToken,
    ) -> Result<CaptureResult, FerimentyError> {
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        self.calls.fetch_add(1, Ordering::SeqCst);
        let h = Sha256::digest(req.html.as_bytes());
        let (w, hgt) = (req.width * req.scale.max(1), req.height * req.scale.max(1));
        let mut img = ImageBuffer::from_pixel(w, hgt, Rgb([240, 236, 224]));
        img.put_pixel(0, 0, Rgb([h[0], h[1], h[2]]));
        let mut bytes = Vec::new();
        img.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .map_err(|e| FerimentyError::Internal(e.to_string()))?;
        if let Some(parent) = req.out_png.parent() {
            std::fs::create_dir_all(parent).map_err(|e| FerimentyError::Internal(e.to_string()))?;
        }
        std::fs::write(&req.out_png, &bytes)
            .map_err(|e| FerimentyError::Internal(e.to_string()))?;
        Ok(CaptureResult {
            dom_metrics: serde_json::json!({"fake": true}),
            pixel_metrics: serde_json::json!({"fake": true}),
            issues: Vec::new(),
            sha256: sha256_hex(&bytes),
            width: w,
            height: hgt,
        })
    }

    fn version(&self) -> String {
        "fake-capturer-1".into()
    }
}
