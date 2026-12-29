//! ferimenty-adapter-capture-chromium: puerto `SceneCapturer` con Chromium/Brave headless
//! (docs/14 §6.2, decisión 6; contrato HTML en docs/contratos/NOTAS-N2a.md).
//!
//! **Desviación justificada del plan (CLI -> CDP mínimo).** `--screenshot`/`--dump-dom` por CLI
//! se cuelgan en el Brave 157 de esta Mac aunque `--remote-debugging-port` y el DOM funcionan (el
//! navegador carga la página y nunca emite el PNG; probado con perfiles nuevos, `--virtual-time-budget`,
//! mock keychain, sin GPU y con GPU). Se usa entonces el Protocolo DevTools por WebSocket, pero sin
//! `chromiumoxide` ni otros crates (la tabla 1.1 no los permite y el crate es de mantenimiento
//! irregular): un cliente WebSocket de ~100 líneas sobre `tokio::net::TcpStream`, un único
//! lanzamiento por captura y las mismas garantías de aislamiento del plan.
//!
//! Por captura: lanza el navegador con `--remote-debugging-port=0` y un perfil temporal, lee el
//! puerto de `DevToolsActivePort`, fija el viewport exacto (`Emulation.setDeviceMetricsOverride`),
//! navega a `file://`, espera `load` y `await window.__scene.ready`, lee `window.__scene.metrics()`
//! y `Page.captureScreenshot`. Sin red (`--host-resolver-rules`), un único navegador a la vez por
//! proceso. Al terminar se cierra el grupo Unix o se intenta cerrar el árbol en Windows.

mod cdp;
mod motion;
pub use motion::executable;
mod pixels;
mod sha;

use async_trait::async_trait;
use ferimenty_domain::{CancelToken, FerimentyError, ValidationIssue};
use ferimenty_ports::{CaptureLevel, CaptureRequest, CaptureResult, SceneCapturer};
use serde_json::{Value, json};
use std::env::{self, consts::EXE_SUFFIX};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::Semaphore;
use url::Url;

pub use sha::sha256_hex;

pub const ADAPTER_VERSION: &str = "capture-chromium/1";
#[cfg(target_os = "macos")]
const BRAVE: &str = "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser";
#[cfg(target_os = "macos")]
const CHROME: &str = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
#[cfg(target_os = "macos")]
const CHROMIUM: &str = "/Applications/Chromium.app/Contents/MacOS/Chromium";

#[derive(Clone, Debug)]
pub struct ChromiumConfig {
    /// Binario explícito; si es `None` se busca (ver [`resolve_binary`]).
    pub binary: Option<PathBuf>,
    /// Tope total por captura (arranque del navegador incluido).
    pub timeout: Duration,
    /// Banderas extra (p.ej. `--no-sandbox` en contenedores).
    pub extra_args: Vec<String>,
    /// Ejecutable `ferimenty-3d` ya resuelto por la composición. `None` = sin 3D.
    pub engine_3d: Option<PathBuf>,
    /// Permite pedir RGB por tubería al motor 3D; `false` fuerza JPEG.
    pub rgb24: bool,
    /// Diseño 3D automático con el modelo local (apagado por omisión).
    pub auto_3d: bool,
}

impl Default for ChromiumConfig {
    fn default() -> Self {
        Self {
            binary: None,
            timeout: Duration::from_secs(30),
            extra_args: Vec::new(),
            engine_3d: None,
            rgb24: true,
            auto_3d: false,
        }
    }
}

/// Orden: `config` -> `FERIMENTY_CHROMIUM` -> `tools/browsers/chrome-headless-shell/**` (se busca
/// en el directorio actual y sus ancestros) -> instalaciones conocidas -> `PATH`.
pub fn resolve_binary(config: Option<&Path>) -> Result<PathBuf, FerimentyError> {
    if let Some(p) = config {
        return if p.is_file() {
            Ok(p.to_path_buf())
        } else {
            Err(FerimentyError::ToolMissing(format!(
                "navegador configurado no existe: {}",
                p.display()
            )))
        };
    }
    if let Some(p) = env::var_os("FERIMENTY_CHROMIUM").map(PathBuf::from)
        && p.is_file()
    {
        return Ok(p);
    }
    if let Ok(cwd) = std::env::current_dir() {
        for dir in cwd.ancestors() {
            if let Some(p) = find_shell(&dir.join("tools/browsers/chrome-headless-shell"), 0) {
                return Ok(p);
            }
        }
    }
    installed_browser().or_else(browser_in_path).ok_or_else(|| {
        FerimentyError::ToolMissing(
            "no hay Chromium, Chrome, Edge ni Brave (define FERIMENTY_CHROMIUM o instala chrome-headless-shell)".into(),
        )
    })
}

#[cfg(target_os = "macos")]
fn installed_browser() -> Option<PathBuf> {
    [BRAVE, CHROME, CHROMIUM]
        .into_iter()
        .map(PathBuf::from)
        .find(|path| path.is_file())
}

#[cfg(windows)]
fn installed_browser() -> Option<PathBuf> {
    [
        r"BraveSoftware\Brave-Browser\Application\brave.exe",
        r"Google\Chrome\Application\chrome.exe",
        r"Microsoft\Edge\Application\msedge.exe",
        r"Chromium\Application\chrome.exe",
    ]
    .into_iter()
    .find_map(|browser| {
        ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
            .into_iter()
            .filter_map(env::var_os)
            .map(|root| PathBuf::from(root).join(browser))
            .find(|path| path.is_file())
    })
}

#[cfg(not(any(target_os = "macos", windows)))]
fn installed_browser() -> Option<PathBuf> {
    None
}

fn browser_in_path() -> Option<PathBuf> {
    #[cfg(windows)]
    let names = [
        "chrome-headless-shell",
        "brave",
        "chrome",
        "msedge",
        "chromium",
    ];
    #[cfg(not(windows))]
    let names = [
        "chrome-headless-shell",
        "brave-browser",
        "google-chrome",
        "chromium",
        "chromium-browser",
        "microsoft-edge",
    ];
    let path = env::var_os("PATH")?;
    env::split_paths(&path).find_map(|dir| {
        names
            .iter()
            .map(|name| dir.join(format!("{name}{EXE_SUFFIX}")))
            .find(|path| path.is_file())
    })
}

fn find_shell(dir: &Path, depth: u32) -> Option<PathBuf> {
    if depth > 5 {
        return None;
    }
    let shell = format!("chrome-headless-shell{EXE_SUFFIX}");
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_shell(&p, depth + 1) {
                return Some(f);
            }
        } else if p.file_name().is_some_and(|n| n == shell.as_str()) {
            return Some(p);
        }
    }
    None
}

pub struct ChromiumCapturer {
    cfg: ChromiumConfig,
    version: OnceLock<String>,
    /// Resultado de probar `rgb24` en el motor (una vez por proceso).
    rgb24: tokio::sync::OnceCell<bool>,
    poster_rgb24: tokio::sync::OnceCell<bool>,
}

impl Default for ChromiumCapturer {
    fn default() -> Self {
        Self::new(ChromiumConfig::default())
    }
}

/// Un solo navegador a la vez en todo el proceso (Mac de 8 GB, docs/14 §8).
fn gate() -> &'static Semaphore {
    static G: OnceLock<Semaphore> = OnceLock::new();
    G.get_or_init(|| Semaphore::new(1))
}

fn external(message: impl Into<String>, retryable: bool) -> FerimentyError {
    FerimentyError::External {
        service: "chromium".into(),
        message: message.into(),
        retryable,
    }
}

fn io(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(e.to_string())
}

impl ChromiumCapturer {
    pub fn new(cfg: ChromiumConfig) -> Self {
        Self {
            cfg,
            version: OnceLock::new(),
            rgb24: Default::default(),
            poster_rgb24: Default::default(),
        }
    }

    /// Lanza el navegador (un solo proceso a la vez), escribe la página, ejecuta `f(puerto, url)` con
    /// un tope de tiempo y cancelación, y cierra el árbol de procesos.
    pub(crate) async fn with_browser<T>(
        &self,
        html: &str,
        _assets_dir: &Path,
        (w, h): (u32, u32),
        timeout: Duration,
        cancel: &CancelToken,
        f: impl AsyncFnOnce(u16, String) -> Result<T, FerimentyError>,
    ) -> Result<T, FerimentyError> {
        let bin = resolve_binary(self.cfg.binary.as_deref())?;
        let _permit = gate()
            .acquire()
            .await
            .map_err(|e| external(e.to_string(), false))?;
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        let work = tempfile::Builder::new()
            .prefix("ferimenty-capture-")
            .tempdir()
            .map_err(io)?;
        let page = work.path().join("scene.html");
        std::fs::write(&page, html).map_err(io)?;
        let url = file_url(&page, false)?;
        let profile = work.path().join("profile");

        let mut command = Command::new(&bin);
        command
            .args(self.args(&profile, w, h))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        #[cfg(unix)]
        command.process_group(0);
        let mut child = command
            .spawn()
            .map_err(|e| FerimentyError::ToolMissing(format!("{}: {e}", bin.display())))?;
        let pid = child.id();
        let watch = async {
            let started = tokio::time::Instant::now();
            loop {
                tokio::time::sleep(Duration::from_millis(40)).await;
                if cancel.is_cancelled() {
                    return FerimentyError::Cancelled;
                }
                if started.elapsed() > timeout {
                    return external(format!("tiempo agotado ({} s)", timeout.as_secs()), true);
                }
            }
        };
        let work_fut = async {
            let port = wait_port(&profile).await?;
            f(port, url.to_string()).await
        };
        let outcome = tokio::select! {
            r = work_fut => r,
            e = watch => Err(e),
        };
        // En Unix el grupo puede seguir vivo cuando el proceso raíz ya terminó.
        // Windows no debe invocar taskkill con el PID de un proceso ya retirado.
        #[cfg(windows)]
        let pid = if matches!(child.try_wait(), Ok(None)) {
            pid
        } else {
            None
        };
        kill_browser_tree(pid).await;
        let _ = child.kill().await;
        let _ = child.wait().await;
        outcome
    }

    fn args(&self, profile: &Path, w: u32, h: u32) -> Vec<String> {
        let mut a: Vec<String> = [
            "--headless=new",
            "--hide-scrollbars",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-extensions",
            "--disable-background-networking",
            "--disable-component-update",
            "--disable-sync",
            "--disable-default-apps",
            "--mute-audio",
            "--use-mock-keychain",
            "--password-store=basic",
            "--disable-lcd-text",
            "--font-render-hinting=none",
            "--remote-debugging-port=0",
            "--host-resolver-rules=MAP * ~NOTFOUND",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        a.push(format!("--user-data-dir={}", profile.display()));
        a.push(format!("--window-size={w},{h}"));
        a.extend(self.cfg.extra_args.iter().cloned());
        a.push("about:blank".into());
        a
    }
}

/// Mata el grupo de procesos (el navegador lanza GPU/renderer como hijos).
#[cfg(unix)]
async fn kill_browser_tree(pgid: Option<u32>) {
    if let Some(pg) = pgid {
        let _ = Command::new("/bin/kill")
            .args(["-KILL", "--", &format!("-{pg}")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await;
    }
}

/// Intenta cerrar el árbol de Chromium antes de matar el proceso raíz. La espera
/// de taskkill está acotada y el proceso raíz tiene kill_on_drop como respaldo.
#[cfg(windows)]
async fn kill_browser_tree(pid: Option<u32>) {
    if let (Some(pid), Some(root)) = (pid, env::var_os("SystemRoot")) {
        let taskkill = PathBuf::from(root).join(r"System32\taskkill.exe");
        let _ = tokio::time::timeout(
            Duration::from_secs(2),
            Command::new(taskkill)
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .status(),
        )
        .await;
    }
}

#[cfg(not(any(unix, windows)))]
async fn kill_browser_tree(_: Option<u32>) {}

/// Puerto de depuración que el navegador escribe en `<perfil>/DevToolsActivePort`.
async fn wait_port(profile: &Path) -> Result<u16, FerimentyError> {
    let file = profile.join("DevToolsActivePort");
    loop {
        if let Ok(t) = tokio::fs::read_to_string(&file).await
            && let Some(p) = t.lines().next().and_then(|l| l.trim().parse::<u16>().ok())
        {
            return Ok(p);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Conecta con la página del navegador y la deja cargada con el viewport pedido.
async fn open_page(
    port: u16,
    url: &str,
    (width, height, scale): (u32, u32, u32),
) -> Result<cdp::Ws, FerimentyError> {
    let cdp = |e: String| external(format!("CDP: {e}"), true);
    let mut targets: Value = Value::Null;
    for _ in 0..100 {
        if let Ok(body) = cdp::http_get(port, "/json").await
            && let Ok(v) = serde_json::from_str::<Value>(&body)
            && v.as_array()
                .is_some_and(|a| a.iter().any(|t| t["type"] == "page"))
        {
            targets = v;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let ws_url = targets
        .as_array()
        .and_then(|a| a.iter().find(|t| t["type"] == "page"))
        .and_then(|t| t["webSocketDebuggerUrl"].as_str())
        .ok_or_else(|| external("el navegador no expuso ninguna página", true))?;
    let path = ws_url
        .find("/devtools/")
        .map(|i| &ws_url[i..])
        .ok_or_else(|| external("URL WebSocket inesperada", false))?;
    let mut ws = cdp::Ws::connect(port, path).await.map_err(cdp)?;
    ws.call("Page.enable", json!({})).await.map_err(cdp)?;
    ws.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width": width, "height": height,
               "deviceScaleFactor": scale, "mobile": false}),
    )
    .await
    .map_err(cdp)?;
    ws.call("Page.navigate", json!({"url": url}))
        .await
        .map_err(cdp)?;
    ws.wait_event("Page.loadEventFired").await.map_err(cdp)?;
    Ok(ws)
}

/// Sesión CDP completa: navegar, esperar `ready`, métricas y PNG.
async fn session(
    port: u16,
    url: &str,
    req: &CaptureRequest,
) -> Result<(Vec<u8>, Option<Value>, Vec<Value>), FerimentyError> {
    let cdp = |e: String| external(format!("CDP: {e}"), true);
    let mut ws = open_page(port, url, (req.width, req.height, req.scale)).await?;
    let probe = "(async()=>{await document.fonts.ready;const s=window.__scene;\
                 if(!s)return null;await s.ready;return JSON.stringify(s.metrics());})()";
    let r = ws
        .call(
            "Runtime.evaluate",
            json!({"expression": probe, "awaitPromise": true, "returnByValue": true}),
        )
        .await
        .map_err(cdp)?;
    if let Some(ex) = r.get("exceptionDetails") {
        return Err(external(format!("la escena falló al medir: {ex}"), false));
    }
    let metrics = r["result"]["value"]
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    let art_warnings = face_warnings(&mut ws, None).await;
    let shot = ws
        .call(
            "Page.captureScreenshot",
            json!({"format": "png", "fromSurface": true, "captureBeyondViewport": false}),
        )
        .await
        .map_err(cdp)?;
    let b64 = shot["data"]
        .as_str()
        .ok_or_else(|| external("captureScreenshot sin datos", true))?;
    let png = cdp::base64_decode(b64).map_err(|e| external(e, true))?;
    let _ = ws.call("Browser.close", json!({})).await;
    Ok((png, metrics, art_warnings))
}

/// Avisos de caras tapadas (`occlusion.js`). Es una ayuda: si la medición falla, no hay aviso ni error.
pub(crate) async fn face_warnings(ws: &mut cdp::Ws, t: Option<f64>) -> Vec<Value> {
    let t = t.map_or_else(|| "null".into(), |t| format!("{t:.6}"));
    let expression = format!("{}({t})", include_str!("occlusion.js").trim_end());
    ws.call(
        "Runtime.evaluate",
        json!({"expression": expression, "returnByValue": true}),
    )
    .await
    .ok()
    .and_then(|r| r["result"]["value"].as_array().cloned())
    .unwrap_or_default()
}

fn file_url(path: &Path, directory: bool) -> Result<Url, FerimentyError> {
    let absolute = std::path::absolute(path).map_err(io)?;
    let url = if directory {
        Url::from_directory_path(&absolute)
    } else {
        Url::from_file_path(&absolute)
    };
    url.map_err(|()| {
        FerimentyError::Internal(format!("ruta sin URL file válida: {}", path.display()))
    })
}

fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 24 || &b[1..4] != b"PNG" {
        return None;
    }
    Some((
        u32::from_be_bytes(b[16..20].try_into().ok()?),
        u32::from_be_bytes(b[20..24].try_into().ok()?),
    ))
}

/// Incidencias que el compilador no puede ver sin render: desborde horizontal y salida del lienzo.
fn dom_issues(metrics: &Value, w: u32, h: u32) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let num = |m: &Value, k: &str| m.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    for m in metrics.as_array().into_iter().flatten() {
        let id = m.get("id").and_then(Value::as_str).unwrap_or("?");
        let actor = m["kind"] == "actor";
        if !actor && num(m, "sw") > num(m, "cw") + 1.0 {
            out.push(ValidationIssue {
                code: "text_overflow".into(),
                path: format!("/{id}"),
                message: format!(
                    "el texto de `{id}` desborda su caja ({} > {} px)",
                    num(m, "sw"),
                    num(m, "cw")
                ),
                hint: Some("acorta el texto o usa una plantilla con más ancho".into()),
                fix: None,
            });
        }
        if num(m, "x") < -1.0
            || num(m, "y") < -1.0
            || num(m, "x") + num(m, "w") > w as f64 + 1.0
            || (!(actor && m["cropBottom"] == true) && num(m, "y") + num(m, "h") > h as f64 + 1.0)
        {
            out.push(ValidationIssue {
                code: "clipped_edges".into(),
                path: if actor {
                    format!("/cast/{}", id.rsplit('-').next().unwrap_or("?"))
                } else {
                    format!("/{id}")
                },
                message: format!("`{id}` se sale del lienzo {w}x{h}"),
                hint: Some("mantén el elemento dentro del lienzo".into()),
                fix: None,
            });
        }
    }
    out
}

#[async_trait]
impl SceneCapturer for ChromiumCapturer {
    async fn capture(
        &self,
        req: CaptureRequest,
        cancel: &CancelToken,
    ) -> Result<CaptureResult, FerimentyError> {
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        if req.width == 0 || req.height == 0 || !(1..=2).contains(&req.scale) {
            return Err(FerimentyError::Internal(format!(
                "tamaño/escala inválidos: {}x{} @{}",
                req.width, req.height, req.scale
            )));
        }
        let (w, h, s) = (req.width, req.height, req.scale);
        let (bytes, metrics, art_warnings) = self
            .with_browser(
                &req.html,
                &req.assets_dir,
                (req.width, req.height),
                self.cfg.timeout,
                cancel,
                async |port, url| session(port, &url, &req).await,
            )
            .await?;
        let (pw, ph) = png_size(&bytes).ok_or_else(|| external("PNG ilegible", true))?;
        if (pw, ph) != (w * s, h * s) {
            return Err(external(
                format!("PNG de {pw}x{ph}, se esperaba {}x{}", w * s, h * s),
                false,
            ));
        }

        let mut dom_metrics = json!({});
        let mut issues = Vec::new();
        if let Some(m) = metrics {
            issues.extend(dom_issues(&m, w, h));
            dom_metrics = json!({"ready": true, "elements": m});
        }
        if !art_warnings.is_empty() {
            // Van aparte de `issues`: son avisos y nunca invalidan la captura.
            dom_metrics["art_warnings"] = json!(art_warnings);
        }

        let mut pixel_metrics = json!({});
        if req.level == CaptureLevel::DomAndPixels {
            let (m, mut iss) = pixels::analyze(&bytes)
                .map_err(|e| FerimentyError::Internal(format!("PNG: {e}")))?;
            pixel_metrics = m;
            issues.append(&mut iss);
        }

        // Escritura atómica del resultado.
        if let Some(parent) = req.out_png.parent() {
            std::fs::create_dir_all(parent).map_err(io)?;
        }
        let part = req.out_png.with_extension("png.part");
        std::fs::write(&part, &bytes).map_err(io)?;
        std::fs::rename(&part, &req.out_png).map_err(io)?;

        Ok(CaptureResult {
            dom_metrics,
            pixel_metrics,
            issues,
            sha256: sha256_hex(&bytes),
            width: pw,
            height: ph,
        })
    }

    fn version(&self) -> String {
        self.version
            .get_or_init(|| {
                let browser = resolve_binary(self.cfg.binary.as_deref())
                    .ok()
                    .and_then(|b| {
                        std::process::Command::new(b)
                            .arg("--version")
                            .output()
                            .ok()
                            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                    })
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "sin-navegador".into());
                format!("{ADAPTER_VERSION} ({browser})")
            })
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_urls_encode_paths_and_keep_directory_trailing_slash() {
        let dir = tempfile::tempdir().unwrap();
        let assets = dir.path().join("escenas & héroes #1");
        std::fs::create_dir(&assets).unwrap();
        let page = assets.join("escena #1.html");
        let url = file_url(&page, false).unwrap();
        assert_eq!(url.scheme(), "file");
        assert!(url.as_str().ends_with("/escena%20%231.html"));
        assert_eq!(url.to_file_path().unwrap(), page);
        let dir = file_url(&assets, true).unwrap();
        assert!(dir.as_str().ends_with("escenas%20&%20h%C3%A9roes%20%231/"));
    }

    #[test]
    fn overflow_metrics_become_issues() {
        let m = json!([{"id":"t","sw":10,"cw":5,"x":0,"y":0,"w":4,"h":4}]);
        let iss = dom_issues(&m, 100, 100);
        assert_eq!(iss.len(), 1);
        assert_eq!(iss[0].code, "text_overflow");
    }

    #[test]
    fn intentional_bottom_crop_does_not_hide_a_clipped_hand() {
        let mut elements = json!([{"id":"s01-actor-0","kind":"actor","x":10,"y":5,"w":85,"h":135,"cropBottom":true}]);
        assert!(dom_issues(&elements, 100, 100).is_empty());
        elements[0]["w"] = json!(99);
        let issues = dom_issues(&elements, 100, 100);
        assert_eq!(issues[0].path, "/cast/0");
        assert_eq!(issues[0].code, "clipped_edges");
        elements[0]["w"] = json!(85);
        elements[0]["cropBottom"] = json!(false);
        assert_eq!(dom_issues(&elements, 100, 100).len(), 1);
    }

    #[test]
    fn missing_binary_is_tool_missing() {
        let e = resolve_binary(Some(Path::new("/no/existe/chrome"))).unwrap_err();
        assert!(matches!(e, FerimentyError::ToolMissing(_)));
    }
}
