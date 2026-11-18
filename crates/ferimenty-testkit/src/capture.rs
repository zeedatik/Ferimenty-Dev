//! `FakeCapturer`: PNG plano con el hash del html en el pixel (0,0).

use crate::sha256_hex;
use async_trait::async_trait;
use ferimenty_domain::{CancelToken, FerimentyError};
use ferimenty_ports::{CaptureRequest, CaptureResult, SceneCapturer};
use image::{ImageBuffer, ImageFormat, Rgb};
use sha2::{Digest, Sha256};
use std::io::Cursor;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
pub struct FakeCapturer {
    calls: AtomicUsize,
}

impl FakeCapturer {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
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
