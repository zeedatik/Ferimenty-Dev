//! `MotionCapturer` (contrato v11): una sesión de navegador por escena, fija `t = i / fps` con
//! `window.__setTime(t)` y captura cada fotograma como JPEG. Es un seek determinista: ningún
//! fotograma depende del anterior ni del reloj de la máquina.

use crate::{ChromiumCapturer, cdp, external, io, open_page, sha256_hex};
use async_trait::async_trait;
use ferimenty_domain::{CancelToken, FerimentyError};
use ferimenty_ports::{
    MotionCapturer, MotionPreview, MotionPreviewRequest, MotionRequest, MotionResult, ProgressSink,
    RawFrames,
};
use serde_json::json;
use std::collections::HashSet;
use std::path::Path;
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
    fn auto_3d(&self) -> bool {
        self.cfg.auto_3d && self.supports_3d()
    }
    fn supports_3d(&self) -> bool {
        self.cfg.engine_3d.as_deref().is_some_and(executable)
    }
    async fn reads_rgb24(&self) -> bool {
        if !self.cfg.rgb24 {
            return false;
        }
        let Ok(bin) = self.engine_3d() else {
            return false;
        };
        // Un fallo pasajero no se guarda: se vuelve a probar en el siguiente ensamblado.
        self.rgb24
            .get_or_try_init(|| probe_rgb24(bin, "rgb24", 1))
            .await
            .copied()
            .unwrap_or(false)
    }
    async fn open_rgb24(&self, req: MotionRequest) -> Result<Box<dyn RawFrames>, FerimentyError> {
        let data = req
            .scene_3d
            .as_deref()
            .ok_or_else(|| engine_error("falta la escena 3D", false))?;
        if req.width == 0
            || req.height == 0
            || req.fps == 0
            || !(1..=MAX_FRAMES).contains(&req.frames)
        {
            return Err(FerimentyError::Internal(format!(
                "movimiento inválido: {}x{} a {} fps, {} fotogramas",
                req.width, req.height, req.fps, req.frames
            )));
        }
        let size = [req.width, req.height, req.fps, req.frames];
        Ok(Box::new(EngineFrames::spawn(
            self.engine_3d()?,
            "rgb24",
            size,
            data,
        )?))
    }
    async fn open_poster_rgb24(
        &self,
        req: &MotionRequest,
    ) -> Result<Option<Box<dyn RawFrames>>, FerimentyError> {
        if !self.cfg.rgb24 || req.frames != 3 {
            return Ok(None);
        }
        let bin = self.engine_3d()?;
        // Old engines either reject poster or emit all three frames. Probe only once.
        let supported = self.poster_rgb24
            .get_or_try_init(|| probe_rgb24(bin, "poster", 3))
            .await
            .copied()
            .unwrap_or(false);
        if !supported {
            return Ok(None);
        }
        let data = req.scene_3d.as_deref().ok_or_else(|| engine_error("falta la escena 3D", false))?;
        let size = [req.width, req.height, req.fps, req.frames];
        Ok(Some(Box::new(EngineFrames::spawn(bin, "poster", size, data)?)))
    }
    async fn sheet_3d(&self, request: &str) -> Result<(Vec<u8>, Vec<String>), FerimentyError> {
        use tokio::io::AsyncWriteExt;
        let bin = self.engine_3d()?;
        let dir = tempfile::tempdir().map_err(io)?;
        let image = dir.path().join("hoja.jpg");
        let mut child = tokio::process::Command::new(bin)
            .arg("sheet")
            .arg(&image)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| engine_error(format!("no se pudo iniciar ({})", e.kind()), false))?;
        if let Some(mut input) = child.stdin.take() {
            // Si el motor sale antes de leer todo, el motivo está en su stderr.
            let _ = input.write_all(request.as_bytes()).await;
        }
        let output = tokio::time::timeout(Duration::from_secs(60), child.wait_with_output())
            .await
            .map_err(|_| engine_error("tiempo agotado en la hoja", true))?
            .map_err(io)?;
        if !output.status.success() {
            return Err(engine_error(engine_message(&output.stderr), false));
        }
        let reply: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap_or_default();
        let warnings = reply["warnings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|w| w.as_str().map(str::to_owned))
            .collect();
        Ok((tokio::fs::read(&image).await.map_err(io)?, warnings))
    }
    async fn check_scene_3d(&self, data: &str) -> Result<(), FerimentyError> {
        let bin = self.engine_3d()?;
        let args = ["check".into()];
        tokio::time::timeout(
            Duration::from_secs(20),
            run_engine(bin, &args, data, &CancelToken::new()),
        )
        .await
        .map_err(|_| engine_error("tiempo agotado al validar", true))?
    }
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
        if let Some(data) = &req.scene_3d {
            let bin = self.engine_3d()?;
            return tokio::time::timeout(timeout, capture_3d(bin, &req, data, progress, cancel))
                .await
                .map_err(|_| external("tiempo agotado en 3D", true))?;
        }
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

    fn engine_3d_version(&self) -> String {
        let Some(path) = self.cfg.engine_3d.as_ref() else {
            return "missing".into();
        };
        let meta = path.metadata().ok();
        let modified = meta.as_ref().and_then(|m| m.modified().ok());
        format!(
            "{}:{:?}:{modified:?}",
            path.display(),
            meta.map(|m| m.len())
        )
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
    let mut art_warnings = Vec::new();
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
        let at = f64::from(*i) / f64::from(req.frames.saturating_sub(1).max(1));
        art_warnings.extend(crate::face_warnings(ws, Some(at)).await);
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
    art_warnings.truncate(8);
    report["art_warnings"] = json!(art_warnings);
    report["fps"] = json!(req.fps);
    report["total_frames"] = json!(req.frames);
    report["frame_indices"] = json!(req.samples);
    report["canvas"] = json!(req.size);
    report["review"] = json!("sampled_frames");
    report["visual_review_complete"] = json!(false);
    Ok(MotionPreview { frames, report })
}

/// Archivo regular con permiso de ejecución.
pub fn executable(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

fn engine_error(message: impl Into<String>, retryable: bool) -> FerimentyError {
    FerimentyError::External {
        service: "ferimenty-3d".into(),
        message: message.into(),
        retryable,
    }
}

/// Mensaje del motor apto para la persona: su campo `error`, sin rutas de este equipo.
fn engine_message(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let line = text
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("");
    let message = serde_json::from_str::<serde_json::Value>(line)
        .ok()
        .and_then(|v| v["error"].as_str().map(str::to_owned))
        .unwrap_or_else(|| line.to_owned());
    // Desde la primera ruta se descarta el resto de la línea: las carpetas pueden llevar espacios.
    let path = message
        .char_indices()
        .find(|&(i, c)| {
            let rest = &message[i..];
            let starts = i == 0 || message[..i].ends_with([' ', '"', '\'', '`', '(', ':', '=']);
            (starts && c == '/' && rest.len() > 1 && !rest.starts_with("/ "))
                || (c.is_ascii_alphabetic() && rest[1..].starts_with(":\\"))
        })
        .map(|(i, _)| i);
    let clean = match path {
        Some(i) => format!("{}<ruta>", &message[..i]),
        None => message,
    };
    clean.chars().take(300).collect()
}

/// El motor en modo `rgb24`: JSON por stdin, fotogramas crudos por stdout.
struct EngineFrames {
    child: tokio::process::Child,
    stdout: tokio::process::ChildStdout,
    stderr: Option<tokio::task::JoinHandle<Vec<u8>>>,
}

impl EngineFrames {
    fn spawn(bin: &Path, mode: &str, size: [u32; 4], data: &str) -> Result<Self, FerimentyError> {
        use std::process::Stdio;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut child = tokio::process::Command::new(bin)
            .args([mode, "-"])
            .args(size.map(|v| v.to_string()))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| engine_error(format!("no se pudo iniciar ({})", e.kind()), false))?;
        let (Some(mut input), Some(stdout), Some(mut stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err(engine_error("sin tuberías", false));
        };
        let data = data.to_owned();
        tokio::spawn(async move {
            let _ = input.write_all(data.as_bytes()).await;
        });
        let stderr = tokio::spawn(async move {
            let mut kept = Vec::new();
            let _ = (&mut stderr).take(8192).read_to_end(&mut kept).await;
            let _ = tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await;
            kept
        });
        Ok(Self {
            child,
            stdout,
            stderr: Some(stderr),
        })
    }
}

#[async_trait]
impl RawFrames for EngineFrames {
    async fn read(&mut self, buf: &mut [u8]) -> Result<usize, FerimentyError> {
        use tokio::io::AsyncReadExt;
        self.stdout.read(buf).await.map_err(io)
    }
    async fn finish(&mut self) -> Result<(), FerimentyError> {
        let status = self.child.wait().await.map_err(io)?;
        if status.success() {
            return Ok(());
        }
        let message = match self.stderr.take() {
            Some(task) => engine_message(&task.await.unwrap_or_default()),
            None => String::new(),
        };
        Err(engine_error(
            if message.is_empty() {
                format!("terminó con {status}")
            } else {
                message
            },
            false,
        ))
    }
    async fn abort(&mut self) {
        let _ = self.child.kill().await;
    }
}

/// Tanto rgb24 con 1 cuadro como poster con 3 deben devolver exactamente 16x16x3 bytes.
async fn probe_rgb24(bin: &Path, mode: &str, frames: u32) -> Result<bool, FerimentyError> {
    const SCENE: &str = r##"{"v":2,"nodes":[{"id":"a","shape":"ball","color":"#ff8800","size":[1,1,1]}],"shots":[{}]}"##;
    let mut engine = EngineFrames::spawn(bin, mode, [16, 16, 1, frames], SCENE)?;
    let work = async {
        use tokio::io::AsyncReadExt;
        let mut out = Vec::new();
        (&mut engine.stdout)
            .take(769)
            .read_to_end(&mut out)
            .await
            .map_err(io)?;
        if out.len() > 768 {
            return Ok(false);
        }
        let status = engine.child.wait().await.map_err(io)?;
        match status.code() {
            Some(code) => Ok(code == 0 && out.len() == 768),
            None => Err(engine_error("la prueba de RGB se interrumpió", true)),
        }
    };
    tokio::time::timeout(Duration::from_secs(20), work)
        .await
        .map_err(|_| engine_error("tiempo agotado al probar RGB", true))?
}

/// Ejecuta el motor con el JSON por stdin, drenando stderr para no bloquearlo.
async fn run_engine(
    bin: &Path,
    args: &[std::ffi::OsString],
    data: &str,
    cancel: &CancelToken,
) -> Result<(), FerimentyError> {
    use std::process::Stdio;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut child = tokio::process::Command::new(bin)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| engine_error(format!("no se pudo iniciar ({})", e.kind()), false))?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| engine_error("sin salida de errores", false))?;
    let collect = tokio::spawn(async move {
        let mut kept = Vec::new();
        let _ = (&mut stderr).take(8192).read_to_end(&mut kept).await;
        let _ = tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await;
        kept
    });
    let mut input = child
        .stdin
        .take()
        .ok_or_else(|| engine_error("sin entrada", false))?;
    // Si el motor sale antes de leer todo, el motivo está en su stderr y no en esta escritura.
    let _ = input.write_all(data.as_bytes()).await;
    drop(input);
    loop {
        if cancel.is_cancelled() {
            let _ = child.kill().await;
            return Err(FerimentyError::Cancelled);
        }
        if let Some(status) = child.try_wait().map_err(io)? {
            if status.success() {
                return Ok(());
            }
            let message = engine_message(&collect.await.unwrap_or_default());
            let message = if message.is_empty() {
                format!("terminó con {status}")
            } else {
                message
            };
            return Err(engine_error(message, false));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn capture_3d(
    bin: &Path,
    req: &MotionRequest,
    data: &str,
    progress: &dyn ProgressSink,
    cancel: &CancelToken,
) -> Result<MotionResult, FerimentyError> {
    // Isolate partial files from interrupted runs and never pass paths from the model.
    let tmp = tempfile::tempdir_in(&req.out_dir).map_err(io)?;
    let mut args: Vec<std::ffi::OsString> = vec!["frames".into(), tmp.path().into()];
    args.extend(
        [req.width, req.height, req.fps, req.frames]
            .iter()
            .map(|v| v.to_string().into()),
    );
    run_engine(bin, &args, data, cancel).await?;
    let mut seen = HashSet::new();
    let mut first_sha256 = String::new();
    for i in 1..=req.frames {
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        let name = format!("f{i:05}.jpg");
        let path = tmp.path().join(&name);
        let hash = sha256_hex(&tokio::fs::read(&path).await.map_err(io)?);
        if i == 1 {
            first_sha256 = hash.clone()
        }
        seen.insert(hash);
        tokio::fs::rename(path, req.out_dir.join(name))
            .await
            .map_err(io)?;
    }
    progress.emit(req.frames, req.frames, "3D");
    Ok(MotionResult {
        frames: req.frames,
        width: req.width,
        height: req.height,
        first_sha256,
        distinct_frames: seen.len() as u32,
    })
}

impl ChromiumCapturer {
    fn engine_3d(&self) -> Result<&Path, FerimentyError> {
        self.cfg
            .engine_3d
            .as_deref()
            .filter(|p| executable(p))
            .ok_or_else(|| FerimentyError::ToolMissing("este equipo no tiene el motor 3D".into()))
    }
}

#[cfg(test)]
mod engine_tests {
    use super::engine_message;

    #[test]
    fn engine_errors_never_carry_local_paths() {
        assert_eq!(
            engine_message(br#"{"ok":false,"error":"v3: dos nombres distintos"}"#),
            "v3: dos nombres distintos"
        );
        for raw in [
            r#"{"ok":false,"error":"open /Users/ana/Mi Carpeta/x.json: no"}"#,
            "thread panicked at /home/ana/src/main.rs:3",
            r#"{"ok":false,"error":"C:\\Users\\ana\\x"}"#,
        ] {
            let clean = engine_message(raw.as_bytes());
            assert!(
                !clean.contains("ana") && clean.contains("<ruta>"),
                "{clean}"
            );
        }
    }
}
