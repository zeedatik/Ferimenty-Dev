//! `MotionCapturer` (contrato v11): una sesión de navegador por escena, fija `t = i / fps` con
//! `window.__setTime(t)` y captura cada fotograma como JPEG. Es un seek determinista: ningún
//! fotograma depende del anterior ni del reloj de la máquina.

use crate::{ChromiumCapturer, cdp, external, io, open_page, sha256_hex};
use async_trait::async_trait;
use ferimenty_domain::{CancelToken, FerimentyError};
use ferimenty_ports::{
    MotionCapturer, MotionPreview, MotionPreviewRequest, MotionRequest, MotionResult, ProgressSink,
};
use serde_json::json;
use std::collections::HashSet;
use std::time::Duration;

/// Tope de fotogramas por clip: 30 s a 30 fps. Evita que un beat anómalo agote disco o tiempo.
pub const MAX_FRAMES: u32 = 900;
const JPEG_QUALITY: u32 = 92;

/// Tiempo máximo de una captura: arranque más medio segundo por fotograma (unas 7 veces lo medido).
fn budget(frames: u32) -> Duration {
    Duration::from_secs(30 + u64::from(frames) / 2)
}

#[async_trait]
impl MotionCapturer for ChromiumCapturer {
    async fn capture_frames(
        &self,
        req: MotionRequest,
        progress: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<MotionResult, FerimentyError> {
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        if req.width == 0 || req.height == 0 || req.fps == 0 || req.frames == 0 {
            return Err(FerimentyError::Internal(format!(
                "movimiento inválido: {}x{} a {} fps, {} fotogramas",
                req.width, req.height, req.fps, req.frames
            )));
        }
        if req.frames > MAX_FRAMES {
            return Err(FerimentyError::Internal(format!(
                "{} fotogramas superan el máximo de {MAX_FRAMES}",
                req.frames
            )));
        }
        tokio::fs::create_dir_all(&req.out_dir).await.map_err(io)?;
        let timeout = budget(req.frames);
        let cdp_err = |e: String| external(format!("CDP: {e}"), true);
        let req_ref = &req;
        self.with_browser(
            &req.html,
            &req.assets_dir,
            (req.width, req.height),
            timeout,
            cancel,
            async move |port, url| {
                let mut ws = open_page(port, &url, (req_ref.width, req_ref.height, 1)).await?;
                let ready = ws
                    .call(
                        "Runtime.evaluate",
                        json!({
                            "expression": "(async()=>{await document.fonts.ready;\
                                if(!window.__anim||typeof window.__setTime!=='function')return false;\
                                return await window.__anim.ready;})()",
                            "awaitPromise": true,
                            "returnByValue": true
                        }),
                    )
                    .await
                    .map_err(cdp_err)?;
                if let Some(ex) = ready.get("exceptionDetails") {
                    return Err(external(
                        format!("el runtime de movimiento falló: {ex}"),
                        false,
                    ));
                }
                if ready["result"]["value"] != json!(true) {
                    return Err(external(
                        "la escena no incluye el runtime de movimiento".to_string(),
                        false,
                    ));
                }
                let (mut seen, mut first) = (HashSet::new(), String::new());
                for i in 0..req_ref.frames {
                    if cancel.is_cancelled() {
                        return Err(FerimentyError::Cancelled);
                    }
                    ws.events.clear();
                    let t = f64::from(i) / f64::from(req_ref.fps);
                    let r = ws
                        .call(
                            "Runtime.evaluate",
                            json!({"expression": format!("window.__setTime({t:.6})"),
                                   "returnByValue": true}),
                        )
                        .await
                        .map_err(cdp_err)?;
                    if let Some(ex) = r.get("exceptionDetails") {
                        return Err(external(format!("__setTime({t}) falló: {ex}"), false));
                    }
                    let shot = ws
                        .call(
                            "Page.captureScreenshot",
                            json!({"format": "jpeg", "quality": JPEG_QUALITY,
                                   "fromSurface": true, "captureBeyondViewport": false}),
                        )
                        .await
                        .map_err(cdp_err)?;
                    let bytes = cdp::base64_decode(
                        shot["data"]
                            .as_str()
                            .ok_or_else(|| external("captureScreenshot sin datos", true))?,
                    )
                    .map_err(|e| external(e, true))?;
                    let sha = sha256_hex(&bytes);
                    if i == 0 {
                        first = sha.clone();
                    }
                    seen.insert(sha);
                    let file = req_ref.out_dir.join(format!("f{:05}.jpg", i + 1));
                    let part = file.with_extension("jpg.part");
                    tokio::fs::write(&part, &bytes).await.map_err(io)?;
                    tokio::fs::rename(&part, &file).await.map_err(io)?;
                    if (i + 1) % 15 == 0 || i + 1 == req_ref.frames {
                        progress.emit(
                            i + 1,
                            req_ref.frames,
                            &format!("fotograma {}/{}", i + 1, req_ref.frames),
                        );
                    }
                }
                let _ = ws.call("Browser.close", json!({})).await;
                Ok(MotionResult {
                    frames: req_ref.frames,
                    width: req_ref.width,
                    height: req_ref.height,
                    distinct_frames: u32::try_from(seen.len()).unwrap_or(u32::MAX),
                    first_sha256: first,
                })
            },
        )
        .await
    }

    async fn preview_motion(
        &self,
        req: MotionPreviewRequest,
    ) -> Result<MotionPreview, FerimentyError> {
        let (w, h) = req.size;
        if w == 0
            || h == 0
            || req.fps == 0
            || !(1..=MAX_FRAMES).contains(&req.frames)
            || !(1..=8).contains(&req.samples.len())
            || req.samples.iter().any(|i| *i >= req.frames)
            || req.contacts.len() > 8
            || req.actors.len() > 16
            || req.actors.iter().any(|a| a.parts.len() > 8)
            || !(1..=768).contains(&req.max_px)
        {
            return Err(external("parámetros de vista previa inválidos", false));
        }
        let scale = (f64::from(req.max_px) / f64::from(w.max(h))).min(1.0);
        let r = &req;
        self.with_browser(
            &req.html,
            &req.assets_dir,
            req.size,
            Duration::from_secs(60),
            &CancelToken::new(),
            async move |port, url| {
                let mut ws = open_page(port, &url, (w, h, 1)).await?;
                render_preview(&mut ws, r, scale).await
            },
        )
        .await
    }

    fn motion_version(&self) -> String {
        format!("{}+motion/1", ferimenty_ports::SceneCapturer::version(self))
    }
}

async fn render_preview(
    ws: &mut cdp::Ws,
    req: &MotionPreviewRequest,
    scale: f64,
) -> Result<MotionPreview, FerimentyError> {
    let err = |e: String| external(format!("CDP: {e}"), true);
    let expr = format!(
        "{}({},{},{},{})",
        include_str!("contacts.js"),
        json!(req.contacts),
        json!(req.actors),
        req.frames,
        req.fps
    );
    let audit = ws
        .call(
            "Runtime.evaluate",
            json!({
                "expression":expr,"awaitPromise":true,"returnByValue":true
            }),
        )
        .await
        .map_err(err)?;
    let mut report = audit["result"]["value"].clone();
    if !report["contacts"].is_array() || !report["actors"].is_array() {
        return Err(external(
            format!("falló la revisión temporal: {}", audit["exceptionDetails"]),
            false,
        ));
    }
    let (w, h) = req.size;
    let mut frames: Vec<Vec<u8>> = Vec::new();
    for (index, i) in req.samples.iter().enumerate() {
        // Dos fracciones pueden caer en el mismo fotograma. Conserva el orden sin volver a codificar.
        if let Some(prev) = req.samples[..index].iter().position(|n| n == i) {
            frames.push(frames[prev].clone());
            continue;
        }
        let t = f64::from(*i) / f64::from(req.fps);
        let seek = ws
            .call(
                "Runtime.evaluate",
                json!({
                    "expression":format!("window.__setTime({t:.6})"),"returnByValue":true
                }),
            )
            .await
            .map_err(err)?;
        if seek.get("exceptionDetails").is_some() {
            return Err(external("falló el avance de la escena", false));
        }
        let shot = ws
            .call(
                "Page.captureScreenshot",
                json!({
                    "format":"jpeg","quality":JPEG_QUALITY,"fromSurface":true,
                    "clip":{"x":0,"y":0,"width":w,"height":h,"scale":scale}
                }),
            )
            .await
            .map_err(err)?;
        let data = shot["data"]
            .as_str()
            .ok_or_else(|| external("captura vacía", true))?;
        frames.push(cdp::base64_decode(data).map_err(err)?);
    }
    let _ = ws.call("Browser.close", json!({})).await;
    report["fps"] = json!(req.fps);
    report["total_frames"] = json!(req.frames);
    report["frame_indices"] = json!(req.samples);
    report["canvas"] = json!(req.size);
    report["review"] = json!("sampled_frames");
    report["visual_review_complete"] = json!(false);
    Ok(MotionPreview { frames, report })
}
