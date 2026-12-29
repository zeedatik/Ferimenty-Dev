//! Primer arranque (docs/contratos/PRIMER-ARRANQUE.md): estado persistido en `<data_dir>/arranque.json`,
//! descarga opcional del modelo local con la API de Ollama y conexión de la IA de pago.
//!
//! Vive en la raíz de composición porque combina varios adaptadores (Ollama, hardware, `connect`) que el
//! adaptador HTTP no puede conocer; este implementa el puerto `FirstRun`.

use crate::connect::{self, Client, Entry, Outcome};
use async_trait::async_trait;
use ferimenty_adapter_llm_ollama as ollama;
use ferimenty_domain::{CancelToken, FerimentyError, ValidationIssue, ValidationReport};
use ferimenty_ports::FirstRun;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Versión vigente de los documentos legales (Acuerdo de usuario, Términos y Aviso de privacidad).
/// Es la única fuente: la aceptación guardada solo vale si coincide con ella.
pub const DOCUMENTS_VERSION: &str = "2026-12-10";

const GIB: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelPhase {
    Pending,
    Skipped,
    Installing,
    Ready,
    Error,
}

impl ModelPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pendiente",
            Self::Skipped => "omitido",
            Self::Installing => "instalando",
            Self::Ready => "listo",
            Self::Error => "error",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "pendiente" => Self::Pending,
            "omitido" => Self::Skipped,
            "instalando" => Self::Installing,
            "listo" => Self::Ready,
            "error" => Self::Error,
            _ => return None,
        })
    }
}

/// Modelo de visión de Ollama que usa la revisión visual local (`LocalVision`).
const VISION_MODEL: &str = "qwen3-vl:2b";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalModel {
    pub phase: ModelPhase,
    pub model: Option<String>,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub message: String,
}

impl Default for LocalModel {
    fn default() -> Self {
        Self {
            phase: ModelPhase::Pending,
            model: None,
            bytes_done: 0,
            bytes_total: 0,
            message: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArranqueState {
    pub terms_version: Option<String>,
    pub terms_accepted_at: Option<String>,
    pub model: LocalModel,
    /// Revisión visual local (opcional): no entra en `complete`.
    pub vision: LocalModel,
    /// Difusión local de fondos (opcional): no entra en `complete`.
    pub diffusion: LocalModel,
    pub english_ui: bool,
}

impl ArranqueState {
    /// Los términos cuentan solo si se aceptó la versión vigente de los documentos.
    pub fn terms_accepted(&self) -> bool {
        self.terms_version.as_deref() == Some(DOCUMENTS_VERSION)
    }

    /// `terminos.aceptados && voz.estado == "listo" && modelo_local.estado in {"listo","omitido"}`.
    pub fn complete(&self, voice_state: &str) -> bool {
        self.terms_accepted()
            && voice_state == "listo"
            && matches!(self.model.phase, ModelPhase::Ready | ModelPhase::Skipped)
    }

    /// Acepta los documentos si `version` es la vigente.
    pub fn accept(&mut self, version: &str, at: String) -> Result<(), FerimentyError> {
        if version != DOCUMENTS_VERSION {
            return Err(invalid(
                "/version",
                format!("la versión de los documentos es {DOCUMENTS_VERSION}; recibí {version:?}"),
            ));
        }
        self.terms_version = Some(version.to_owned());
        self.terms_accepted_at = Some(at);
        Ok(())
    }

    fn to_json(&self) -> Value {
        json!({
            "idioma_ui": if self.english_ui { "en" } else { "es" },
            "terminos": {"version": self.terms_version, "aceptados_en": self.terms_accepted_at},
            "modelo_local": {
                "estado": self.model.phase.as_str(),
                "modelo": self.model.model,
                "mensaje": self.model.message,
            },
            "vision_local": {
                "estado": self.vision.phase.as_str(),
                "modelo": self.vision.model,
                "mensaje": self.vision.message,
            },
            "difusion_local": {
                "estado": self.diffusion.phase.as_str(),
                "mensaje": self.diffusion.message,
            },
        })
    }

    fn from_json(v: &Value) -> Self {
        let text = |p: &Value| p.as_str().map(str::to_owned);
        let slot = |v: &Value| {
            let mut model = LocalModel {
                phase: v["estado"]
                    .as_str()
                    .and_then(ModelPhase::parse)
                    .unwrap_or(ModelPhase::Pending),
                model: text(&v["modelo"]),
                message: text(&v["mensaje"]).unwrap_or_default(),
                ..LocalModel::default()
            };
            // Una descarga no sobrevive al proceso: si quedó «instalando», se vuelve a ofrecer.
            if model.phase == ModelPhase::Installing {
                model.phase = ModelPhase::Pending;
                model.message = "La descarga se interrumpió; puedes reintentarla.".into();
            }
            model
        };
        Self {
            english_ui: v["idioma_ui"].as_str() == Some("en"),
            terms_version: text(&v["terminos"]["version"]),
            terms_accepted_at: text(&v["terminos"]["aceptados_en"]),
            model: slot(&v["modelo_local"]),
            vision: slot(&v["vision_local"]),
            diffusion: slot(&v["difusion_local"]),
        }
    }

    /// Archivo ausente o corrupto = primer arranque limpio.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .filter(Value::is_object)
            .map(|v| Self::from_json(&v))
            .unwrap_or_default()
    }

    /// Escritura atómica (archivo temporal + renombrado), permisos 0600 en Unix.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        use std::io::Write;
        let tmp = path.with_extension("json.tmp");
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts.open(&tmp)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        let text = serde_json::to_string_pretty(&self.to_json()).map_err(std::io::Error::other)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    }
}

fn invalid(path: &str, message: String) -> FerimentyError {
    FerimentyError::Validation(ValidationReport {
        ok: false,
        errors: vec![ValidationIssue {
            code: "arranque".into(),
            path: path.into(),
            message,
            hint: None,
            fix: None,
        }],
        warnings: Vec::new(),
        metrics: Value::Null,
        auto_fixes: Vec::new(),
    })
}

/// Tamaño aproximado de los modelos que recomienda `ferimenty-hw` (Ollama, cuantización por defecto).
pub fn approx_model_bytes(model: &str) -> u64 {
    let tenths_gib: u64 = match model {
        "qwen3:32b" => 200,
        "qwen3:14b" => 93,
        "qwen3:8b" => 52,
        "qwen3:4b" => 26,
        "qwen2.5:3b" => 19,
        "qwen2.5:1.5b" => 10,
        "qwen3-vl:2b" => 20,
        _ => 80,
    };
    tenths_gib * GIB / 10
}

/// Espacio que se exige libre: el modelo más un 15 % de margen.
pub fn required_bytes(model: &str) -> u64 {
    approx_model_bytes(model) / 100 * 115
}

fn gib_text(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / GIB as f64)
}

/// Bytes libres según la salida de `df -Pk`.
pub fn parse_df(output: &str) -> Option<u64> {
    let line = output.lines().nth(1)?;
    let kib: u64 = line.split_whitespace().nth(3)?.parse().ok()?;
    kib.checked_mul(1024)
}

/// Lo que el servicio necesita del entorno; se sustituye en las pruebas.
#[async_trait]
pub trait Host: Send + Sync {
    async fn recommended_model(&self) -> Option<String>;
    async fn free_bytes(&self, dir: &Path) -> Option<u64>;
    fn ollama_url(&self) -> String;
    fn ollama_installed(&self) -> bool;
    /// Intenta abrir Ollama (la app o el servicio). `true` si se lanzó.
    async fn start_ollama(&self) -> bool;
    fn home(&self) -> Option<PathBuf>;
    fn mcp_entry(&self) -> Result<Entry, String>;
    /// Abre `url` en el navegador del sistema. El llamador ya validó que sea del origen de la cuenta; aquí solo se
    /// admite http(s). macOS: `open <url>`; en otros sistemas devuelve `false`.
    async fn open_url(&self, _url: &str) -> bool {
        false
    }
    /// ¿Puede este equipo ejecutar la difusión local? (Mac con Apple Silicon).
    fn diffusion_supported(&self) -> bool {
        false
    }
    /// ¿Ya está instalada la difusión local (por el asistente o a mano)?
    fn diffusion_ready(&self) -> bool {
        false
    }
    /// Lo que se descarga en total, para el espacio libre y la barra.
    fn diffusion_bytes(&self) -> u64 {
        0
    }
    async fn install_diffusion(
        &self,
        _progress: &dyn ferimenty_adapter_tts_http::installer::Progress,
        _cancel: &AtomicBool,
    ) -> Result<(), FerimentyError> {
        Err(FerimentyError::NotFound("difusión local".into()))
    }
}

pub struct RealHost {
    pub profile: String,
    pub data_dir: PathBuf,
}

#[async_trait]
impl Host for RealHost {
    async fn recommended_model(&self) -> Option<String> {
        use ferimenty_ports::LocalEnvironment;
        let report = crate::environment::HostEnvironment.hardware().await.ok()?;
        report["recomendacion"]["modelo"]
            .as_str()
            .map(str::to_owned)
    }

    async fn free_bytes(&self, dir: &Path) -> Option<u64> {
        let dir = dir.to_owned();
        tokio::task::spawn_blocking(move || {
            #[cfg(unix)]
            {
                let out = std::process::Command::new("df")
                    .arg("-Pk")
                    .arg(&dir)
                    .output()
                    .ok()?;
                parse_df(&String::from_utf8_lossy(&out.stdout))
            }
            #[cfg(windows)]
            {
                let drive = dir.to_string_lossy().chars().next()?;
                let out = std::process::Command::new("powershell")
                    .args([
                        "-NoProfile",
                        "-Command",
                        &format!("(Get-PSDrive -Name {drive}).Free"),
                    ])
                    .output()
                    .ok()?;
                String::from_utf8_lossy(&out.stdout).trim().parse().ok()
            }
            #[cfg(not(any(unix, windows)))]
            {
                let _ = dir;
                None
            }
        })
        .await
        .ok()
        .flatten()
    }

    fn ollama_url(&self) -> String {
        match std::env::var("OLLAMA_HOST") {
            Ok(h) if !h.trim().is_empty() => {
                let h = h.trim();
                let url = if h.contains("://") {
                    h.to_owned()
                } else {
                    format!("http://{h}")
                };
                // Solo loopback: la descarga no sale de este equipo.
                let loopback = url
                    .split("://")
                    .nth(1)
                    .map(|r| r.split(['/', ':']).next().unwrap_or(""))
                    .is_some_and(|host| {
                        host == "localhost" || host == "127.0.0.1" || host == "[::1]"
                    });
                if loopback
                    && url
                        .rsplit(':')
                        .next()
                        .is_some_and(|p| p.parse::<u16>().is_ok())
                {
                    url.trim_end_matches('/').to_owned()
                } else if loopback {
                    format!("{}:11434", url.trim_end_matches('/'))
                } else {
                    "http://127.0.0.1:11434".into()
                }
            }
            _ => "http://127.0.0.1:11434".into(),
        }
    }

    fn ollama_installed(&self) -> bool {
        if Path::new("/Applications/Ollama.app").exists() {
            return true;
        }
        let exe = if cfg!(windows) {
            "ollama.exe"
        } else {
            "ollama"
        };
        std::env::var_os("PATH")
            .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(exe).is_file()))
            || (cfg!(windows)
                && std::env::var_os("LOCALAPPDATA")
                    .is_some_and(|d| Path::new(&d).join("Programs/Ollama/ollama.exe").is_file()))
    }

    async fn start_ollama(&self) -> bool {
        if cfg!(target_os = "macos") && Path::new("/Applications/Ollama.app").exists() {
            return tokio::process::Command::new("open")
                .args(["-ga", "Ollama"])
                .status()
                .await
                .is_ok_and(|s| s.success());
        }
        false
    }

    async fn open_url(&self, url: &str) -> bool {
        if !(url.starts_with("https://") || url.starts_with("http://"))
            || url.bytes().any(|b| b <= b' ')
        {
            return false;
        }
        if cfg!(target_os = "macos") {
            return tokio::process::Command::new("open")
                .arg(url)
                .status()
                .await
                .is_ok_and(|s| s.success());
        }
        false
    }

    fn diffusion_supported(&self) -> bool {
        ferimenty_adapter_tts_http::diffusion::supported()
    }

    fn diffusion_ready(&self) -> bool {
        ferimenty_adapter_mcp::local_diffusion_ready()
    }

    fn diffusion_bytes(&self) -> u64 {
        ferimenty_adapter_tts_http::diffusion::total_bytes()
    }

    async fn install_diffusion(
        &self,
        progress: &dyn ferimenty_adapter_tts_http::installer::Progress,
        cancel: &AtomicBool,
    ) -> Result<(), FerimentyError> {
        let base = ferimenty_adapter_mcp::diffusion_home().ok_or_else(|| {
            FerimentyError::ToolMissing(
                "La difusión local requiere un Mac con Apple Silicon".into(),
            )
        })?;
        ferimenty_adapter_tts_http::diffusion::install(&base, progress, cancel).await
    }

    fn home(&self) -> Option<PathBuf> {
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
    }

    fn mcp_entry(&self) -> Result<Entry, String> {
        let command = std::env::current_exe()
            .map_err(|e| format!("no encuentro el programa: {e}"))?
            .to_string_lossy()
            .into_owned();
        let profile = std::fs::canonicalize(&self.profile).map_or_else(
            |_| self.profile.clone(),
            |p| p.to_string_lossy().into_owned(),
        );
        let dir = std::path::absolute(&self.data_dir).unwrap_or_else(|_| self.data_dir.clone());
        Ok(Entry {
            command,
            args: vec![
                "mcp-stdio".into(),
                "--profile".into(),
                profile,
                "--data-dir".into(),
                dir.to_string_lossy().into_owned(),
            ],
        })
    }
}

/// Avance de la instalación de la difusión local, compartido con el estado del asistente.
struct DiffusionProgress(Arc<Mutex<Inner>>);

impl ferimenty_adapter_tts_http::installer::Progress for DiffusionProgress {
    fn add(&self, bytes: u64) {
        let mut g = self.0.lock().unwrap();
        let d = &mut g.state.diffusion;
        d.bytes_done = (d.bytes_done + bytes).min(d.bytes_total);
    }
    fn set_file(&self, _name: &str) {}
    fn set_phase(&self, phase: &str) {
        self.0.lock().unwrap().state.diffusion.message = phase.to_owned();
    }
}

struct Inner {
    state: ArranqueState,
    cancel: Option<CancelToken>,
    vision_cancel: Option<CancelToken>,
    diffusion_cancel: Option<Arc<AtomicBool>>,
}

#[derive(Clone)]
pub struct FirstRunService {
    path: PathBuf,
    data_dir: PathBuf,
    host: Arc<dyn Host>,
    inner: Arc<Mutex<Inner>>,
}

fn now_rfc3339() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    chrono::DateTime::from_timestamp(secs, 0)
        .map(|d| d.to_rfc3339())
        .unwrap_or_default()
}

impl FirstRunService {
    pub fn new(data_dir: &Path, host: Arc<dyn Host>) -> Self {
        let path = data_dir.join("arranque.json");
        Self {
            path,
            data_dir: data_dir.to_owned(),
            host,
            inner: Arc::new(Mutex::new(Inner {
                state: ArranqueState::default(),
                cancel: None,
                vision_cancel: None,
                diffusion_cancel: None,
            })),
        }
        .loaded()
    }

    fn loaded(self) -> Self {
        let state = ArranqueState::load(&self.path);
        self.inner.lock().unwrap().state = state;
        self
    }

    fn persist(&self, state: &ArranqueState) {
        if let Err(e) = state.save(&self.path) {
            eprintln!("arranque: no pude guardar {}: {e}", self.path.display());
        }
    }

    /// Cambia el estado y lo guarda; nunca se retiene el candado durante una espera.
    fn update(&self, f: impl FnOnce(&mut ArranqueState)) {
        let mut g = self.inner.lock().unwrap();
        f(&mut g.state);
        self.persist(&g.state);
    }

    fn snapshot(&self) -> ArranqueState {
        self.inner.lock().unwrap().state.clone()
    }

    /// Deja Ollama abierto y devuelve su URL, o explica qué falta.
    async fn ensure_ollama(&self) -> Result<String, FerimentyError> {
        let url = self.host.ollama_url();
        if !ollama::is_running(&url).await {
            if !self.host.ollama_installed() {
                return Err(FerimentyError::ToolMissing(
                    "Ollama no está instalado: descárgalo de https://ollama.com/download".into(),
                ));
            }
            let mut up = false;
            if self.host.start_ollama().await {
                for _ in 0..30 {
                    if ollama::is_running(&url).await {
                        up = true;
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
            }
            if !up {
                return Err(FerimentyError::ToolMissing(
                    "Ollama está instalado pero no está abierto: ábrelo y vuelve a intentarlo"
                        .into(),
                ));
            }
        }
        Ok(url)
    }

    async fn ollama_state(&self, installing: bool) -> &'static str {
        if installing || ollama::is_running(&self.host.ollama_url()).await {
            "corriendo"
        } else if self.host.ollama_installed() {
            "instalado"
        } else {
            "no_instalado"
        }
    }
}

#[async_trait]
impl FirstRun for FirstRunService {
    fn ui_language(&self) -> &'static str {
        if self.inner.lock().unwrap().state.english_ui {
            "en"
        } else {
            "es"
        }
    }

    fn set_ui_language(&self, language: &str) -> Result<(), FerimentyError> {
        if !matches!(language, "es" | "en") {
            return Err(invalid("/idioma", "elige es o en".into()));
        }
        let mut inner = self.inner.lock().unwrap();
        let mut next = inner.state.clone();
        next.english_ui = language == "en";
        next.save(&self.path)
            .map_err(|e| FerimentyError::Internal(format!("idioma: {e}")))?;
        inner.state = next;
        Ok(())
    }

    async fn status(&self, voice_state: &str) -> Value {
        let s = self.snapshot();
        let installing = s.model.phase == ModelPhase::Installing;
        let model = match &s.model.model {
            Some(m) => Some(m.clone()),
            None => self.host.recommended_model().await,
        };
        json!({
            "version_documentos": DOCUMENTS_VERSION,
            "terminos": {
                "aceptados": s.terms_accepted(),
                "version": s.terms_version,
                "aceptados_en": s.terms_accepted_at,
            },
            "modelo_local": {
                "estado": s.model.phase.as_str(),
                "modelo": model,
                "bytes_hechos": s.model.bytes_done,
                "bytes_total": s.model.bytes_total,
                "ollama": self.ollama_state(installing).await,
                "mensaje": s.model.message,
            },
            "vision_local": {
                "estado": s.vision.phase.as_str(),
                "modelo": VISION_MODEL,
                "bytes_hechos": s.vision.bytes_done,
                "bytes_total": s.vision.bytes_total,
                "mensaje": s.vision.message,
            },
            "difusion_local": {
                "disponible": self.host.diffusion_supported(),
                "estado": if self.host.diffusion_ready() { "listo" } else { s.diffusion.phase.as_str() },
                "bytes_hechos": s.diffusion.bytes_done,
                "bytes_total": self.host.diffusion_bytes(),
                "mensaje": s.diffusion.message,
            },
            "espacio_libre_bytes": self.host.free_bytes(&self.data_dir).await,
            "completo": s.complete(voice_state),
        })
    }

    async fn accept_terms(&self, version: &str) -> Result<(), FerimentyError> {
        let mut result = Ok(());
        self.update(|s| result = s.accept(version, now_rfc3339()));
        result
    }

    async fn install_local_model(&self) -> Result<(), FerimentyError> {
        let current = self.snapshot();
        if !current.terms_accepted() {
            return Err(invalid(
                "/terminos",
                "acepta los documentos antes de descargar nada".into(),
            ));
        }
        match current.model.phase {
            ModelPhase::Installing | ModelPhase::Ready => return Ok(()),
            _ => {}
        }
        let model = self.host.recommended_model().await.ok_or_else(|| {
            invalid(
                "/modelo_local",
                "no pude recomendar un modelo para este equipo (poca memoria disponible)".into(),
            )
        })?;
        // Espacio primero: no se arranca nada que no quepa.
        let need = required_bytes(&model);
        if let Some(free) = self.host.free_bytes(&self.data_dir).await
            && free < need
        {
            return Err(invalid(
                "/espacio_libre_bytes",
                format!(
                    "no hay espacio suficiente para {model}: hacen falta {} y hay {}; faltan {}",
                    gib_text(need),
                    gib_text(free),
                    gib_text(need - free)
                ),
            ));
        }
        let url = self.ensure_ollama().await?;
        let cancel = CancelToken::new();
        {
            let mut g = self.inner.lock().unwrap();
            if g.state.model.phase == ModelPhase::Installing {
                return Ok(());
            }
            g.cancel = Some(cancel.clone());
            g.state.model = LocalModel {
                phase: ModelPhase::Installing,
                model: Some(model.clone()),
                bytes_done: 0,
                bytes_total: 0,
                message: "Descargando el modelo".into(),
            };
        }
        let me = self.clone();
        tokio::spawn(async move {
            let progress = me.inner.clone();
            let result = ollama::pull_model(&url, &model, &cancel, |u| {
                let mut g = progress.lock().unwrap();
                g.state.model.bytes_done = u.bytes_done;
                g.state.model.bytes_total = u.bytes_total;
                g.state.model.message = u.status;
            })
            .await;
            me.inner.lock().unwrap().cancel = None;
            me.update(|s| match result {
                Ok(()) => {
                    s.model.phase = ModelPhase::Ready;
                    s.model.message = String::new();
                    s.model.bytes_done = s.model.bytes_total;
                }
                Err(FerimentyError::Cancelled) => {
                    s.model = LocalModel {
                        message: "Descarga cancelada; puedes reintentarla.".into(),
                        ..LocalModel::default()
                    };
                }
                Err(e) => {
                    s.model.phase = ModelPhase::Error;
                    s.model.message = e.to_string();
                }
            });
        });
        Ok(())
    }

    async fn cancel_local_model(&self) {
        if let Some(c) = &self.inner.lock().unwrap().cancel {
            c.cancel();
        }
    }

    async fn skip_local_model(&self) -> Result<(), FerimentyError> {
        let phase = self.snapshot().model.phase;
        match phase {
            ModelPhase::Installing => Err(FerimentyError::ResourceBusy(
                "hay una descarga en curso; cancélala antes de omitir".into(),
            )),
            ModelPhase::Ready => Ok(()),
            _ => {
                self.update(|s| {
                    s.model = LocalModel {
                        phase: ModelPhase::Skipped,
                        ..LocalModel::default()
                    }
                });
                Ok(())
            }
        }
    }

    async fn install_vision_model(&self) -> Result<(), FerimentyError> {
        let current = self.snapshot();
        if !current.terms_accepted() {
            return Err(invalid(
                "/terminos",
                "acepta los documentos antes de descargar nada".into(),
            ));
        }
        match current.vision.phase {
            ModelPhase::Installing | ModelPhase::Ready => return Ok(()),
            _ => {}
        }
        let need = required_bytes(VISION_MODEL);
        if let Some(free) = self.host.free_bytes(&self.data_dir).await
            && free < need
        {
            return Err(invalid(
                "/espacio_libre_bytes",
                format!(
                    "no hay espacio suficiente para {VISION_MODEL}: hacen falta {} y hay {}; faltan {}",
                    gib_text(need),
                    gib_text(free),
                    gib_text(need - free)
                ),
            ));
        }
        let url = self.ensure_ollama().await?;
        let cancel = CancelToken::new();
        {
            let mut g = self.inner.lock().unwrap();
            if g.state.vision.phase == ModelPhase::Installing {
                return Ok(());
            }
            g.vision_cancel = Some(cancel.clone());
            g.state.vision = LocalModel {
                phase: ModelPhase::Installing,
                model: Some(VISION_MODEL.into()),
                bytes_done: 0,
                bytes_total: 0,
                message: "Descargando el modelo de visión".into(),
            };
        }
        let me = self.clone();
        tokio::spawn(async move {
            let progress = me.inner.clone();
            let result = ollama::pull_model(&url, VISION_MODEL, &cancel, |u| {
                let mut g = progress.lock().unwrap();
                g.state.vision.bytes_done = u.bytes_done;
                g.state.vision.bytes_total = u.bytes_total;
                g.state.vision.message = u.status;
            })
            .await;
            me.inner.lock().unwrap().vision_cancel = None;
            me.update(|s| match result {
                Ok(()) => {
                    s.vision.phase = ModelPhase::Ready;
                    s.vision.message = String::new();
                    s.vision.bytes_done = s.vision.bytes_total;
                }
                Err(FerimentyError::Cancelled) => {
                    s.vision = LocalModel {
                        message: "Descarga cancelada; puedes reintentarla.".into(),
                        ..LocalModel::default()
                    };
                }
                Err(e) => {
                    s.vision.phase = ModelPhase::Error;
                    s.vision.message = e.to_string();
                }
            });
        });
        Ok(())
    }

    async fn cancel_vision_model(&self) {
        if let Some(c) = &self.inner.lock().unwrap().vision_cancel {
            c.cancel();
        }
    }

    async fn skip_vision_model(&self) -> Result<(), FerimentyError> {
        match self.snapshot().vision.phase {
            ModelPhase::Installing => Err(FerimentyError::ResourceBusy(
                "hay una descarga en curso; cancélala antes de omitir".into(),
            )),
            ModelPhase::Ready => Ok(()),
            _ => {
                self.update(|s| {
                    s.vision = LocalModel {
                        phase: ModelPhase::Skipped,
                        ..LocalModel::default()
                    }
                });
                Ok(())
            }
        }
    }

    async fn install_diffusion(&self) -> Result<(), FerimentyError> {
        let current = self.snapshot();
        if !current.terms_accepted() {
            return Err(invalid(
                "/terminos",
                "acepta los documentos antes de descargar nada".into(),
            ));
        }
        if !self.host.diffusion_supported() {
            return Err(FerimentyError::ToolMissing(
                "La difusión local requiere un Mac con Apple Silicon".into(),
            ));
        }
        if self.host.diffusion_ready() || current.diffusion.phase == ModelPhase::Installing {
            return Ok(());
        }
        let total = self.host.diffusion_bytes();
        let need = total / 100 * 115;
        if let Some(free) = self.host.free_bytes(&self.data_dir).await
            && free < need
        {
            return Err(invalid(
                "/espacio_libre_bytes",
                format!(
                    "no hay espacio suficiente para la difusión local: hacen falta {} y hay {}; faltan {}",
                    gib_text(need),
                    gib_text(free),
                    gib_text(need - free)
                ),
            ));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut g = self.inner.lock().unwrap();
            if g.state.diffusion.phase == ModelPhase::Installing {
                return Ok(());
            }
            g.diffusion_cancel = Some(cancel.clone());
            g.state.diffusion = LocalModel {
                phase: ModelPhase::Installing,
                model: None,
                bytes_done: 0,
                bytes_total: total,
                message: "Preparando la descarga".into(),
            };
        }
        let me = self.clone();
        tokio::spawn(async move {
            let progress = DiffusionProgress(me.inner.clone());
            let result = me.host.install_diffusion(&progress, &cancel).await;
            me.inner.lock().unwrap().diffusion_cancel = None;
            me.update(|s| match result {
                Ok(()) => {
                    s.diffusion.phase = ModelPhase::Ready;
                    s.diffusion.message = String::new();
                    s.diffusion.bytes_done = s.diffusion.bytes_total;
                }
                Err(FerimentyError::Cancelled) => {
                    s.diffusion = LocalModel {
                        message: "Descarga cancelada; puedes reintentarla.".into(),
                        ..LocalModel::default()
                    };
                }
                Err(e) => {
                    s.diffusion.phase = ModelPhase::Error;
                    s.diffusion.message = e.to_string();
                }
            });
        });
        Ok(())
    }

    async fn cancel_diffusion(&self) {
        if let Some(c) = &self.inner.lock().unwrap().diffusion_cancel {
            c.store(true, Ordering::SeqCst);
        }
    }

    async fn skip_diffusion(&self) -> Result<(), FerimentyError> {
        match self.snapshot().diffusion.phase {
            ModelPhase::Installing => Err(FerimentyError::ResourceBusy(
                "hay una descarga en curso; cancélala antes de omitir".into(),
            )),
            ModelPhase::Ready => Ok(()),
            _ => {
                self.update(|s| {
                    s.diffusion = LocalModel {
                        phase: ModelPhase::Skipped,
                        ..LocalModel::default()
                    }
                });
                Ok(())
            }
        }
    }

    async fn local_model_choice(&self) -> Value {
        load_local_choice(&self.data_dir).map_or(Value::Null, |c| c.to_json())
    }

    async fn set_local_model_choice(
        &self,
        adapter: &str,
        base_url: &str,
        model: &str,
    ) -> Result<(), FerimentyError> {
        let bad = |path: &str, msg: &str| {
            FerimentyError::Validation(ValidationReport {
                ok: false,
                errors: vec![ValidationIssue {
                    code: "local_model_rejected".into(),
                    path: path.into(),
                    message: msg.into(),
                    hint: None,
                    fix: None,
                }],
                ..Default::default()
            })
        };
        if !["ollama", "openai"].contains(&adapter) {
            return Err(bad(
                "/adapter",
                "el tipo de servidor debe ser ollama u openai",
            ));
        }
        let base_url = base_url.trim().trim_end_matches('/').to_owned();
        if !ferimenty_config::is_secure_url(&base_url) {
            return Err(bad(
                "/base_url",
                "la dirección debe ser https:// o apuntar a esta misma máquina (http://127.0.0.1…)",
            ));
        }
        let model = model.trim();
        if model.is_empty() || model.chars().count() > 200 || model.chars().any(char::is_control) {
            return Err(bad("/model", "el nombre del modelo no es válido"));
        }
        // Se comprueba que el servidor responde y que de verdad tiene ese modelo.
        let available = ferimenty_adapter_llm_openai::list_models(&base_url, None)
            .await
            .map_err(|_| {
                bad(
                    "/base_url",
                    "no se pudo conectar con ese servidor de modelos",
                )
            })?;
        if !available.iter().any(|m| m == model) {
            return Err(bad(
                "/model",
                "ese servidor no tiene un modelo con ese nombre",
            ));
        }
        let choice = LocalModelChoice {
            adapter: adapter.into(),
            base_url,
            model: model.into(),
        };
        let text = serde_json::to_string_pretty(&choice.to_json())
            .map_err(|e| FerimentyError::Internal(format!("modelo local: {e}")))?;
        std::fs::write(self.data_dir.join(LOCAL_MODEL_FILE), text)
            .map_err(|e| FerimentyError::Internal(format!("guardar el modelo local: {e}")))
    }

    async fn clear_local_model_choice(&self) -> Result<(), FerimentyError> {
        match std::fs::remove_file(self.data_dir.join(LOCAL_MODEL_FILE)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(FerimentyError::Internal(format!(
                "quitar el modelo local: {e}"
            ))),
        }
    }

    async fn connect_ai(&self, client: &str, replace: bool) -> Result<Value, FerimentyError> {
        let host = self.host.clone();
        let client = client.to_owned();
        tokio::task::spawn_blocking(move || connect_clients(host.as_ref(), &client, replace))
            .await
            .map_err(|_| FerimentyError::Internal("conectar la IA".into()))?
    }
}

/// Archivo (en la carpeta de datos) con el modelo local que eligió la persona.
pub const LOCAL_MODEL_FILE: &str = "modelo-local.json";

/// Modelo local elegido entre los que ya hay en el equipo: `adapter` es `ollama` u `openai` (LM Studio,
/// llama.cpp, Jan y cualquier servidor con la API de OpenAI).
#[derive(Clone, PartialEq, Debug)]
pub struct LocalModelChoice {
    pub adapter: String,
    pub base_url: String,
    pub model: String,
}

impl LocalModelChoice {
    fn to_json(&self) -> Value {
        json!({"adapter": self.adapter, "base_url": self.base_url, "model": self.model})
    }

    fn from_json(v: &Value) -> Option<Self> {
        let field = |k: &str| v.get(k)?.as_str().map(str::to_owned);
        Some(Self {
            adapter: field("adapter")?,
            base_url: field("base_url")?,
            model: field("model")?,
        })
    }
}

pub fn load_local_choice(data_dir: &Path) -> Option<LocalModelChoice> {
    let text = std::fs::read_to_string(data_dir.join(LOCAL_MODEL_FILE)).ok()?;
    LocalModelChoice::from_json(&serde_json::from_str::<Value>(&text).ok()?)
}

/// Aplica la elección al perfil: el mismo modelo hace de escritor, planificador y director de escenas.
pub fn apply_local_choice(cfg: &mut ferimenty_config::Config, choice: &LocalModelChoice) {
    cfg.llm.adapter = choice.adapter.clone();
    cfg.llm.base_url = Some(choice.base_url.clone());
    cfg.llm.writer_model = Some(choice.model.clone());
    cfg.llm.planner_model = Some(choice.model.clone());
    cfg.llm.scene_model = Some(choice.model.clone());
    cfg.llm.illustration_model = None;
    cfg.llm.thinking_model = None;
}

fn connect_clients(host: &dyn Host, client: &str, replace: bool) -> Result<Value, FerimentyError> {
    let home = host
        .home()
        .ok_or_else(|| FerimentyError::Internal("sin carpeta de usuario".into()))?;
    let entry = host
        .mcp_entry()
        .map_err(|e| FerimentyError::Internal(format!("conectar la IA: {e}")))?;
    // «estado»: qué clientes hay y si ya están conectados, sin tocar ninguna configuración (pantalla Configuración).
    if client == "estado" {
        let items: Vec<Value> = connect::ALL
            .into_iter()
            .map(|k| {
                let installed = connect::detected(k, &home);
                let state = if !installed {
                    "no_instalado"
                } else {
                    match connect::apply_client(k, &entry, &home, false, true) {
                        Ok(Outcome::Unchanged) => "conectado",
                        Ok(Outcome::Added) | Ok(Outcome::Updated) => "sin_conectar",
                        Ok(Outcome::Different) => "distinto",
                        Ok(Outcome::Manual) => "manual",
                        Err(_) => "error",
                    }
                };
                json!({"id": k.id(), "cliente": k.label(), "instalado": installed, "estado": state})
            })
            .collect();
        return Ok(json!({ "clientes": items }));
    }
    let chosen: Vec<Client> = match connect::ALL.into_iter().find(|k| k.id() == client) {
        Some(k) => vec![k],
        None => connect::ALL
            .into_iter()
            .filter(|k| connect::detected(*k, &home))
            .collect(),
    };
    let mut results = Vec::new();
    let mut restart = Vec::new();
    for k in chosen {
        let (resultado, mensaje) = match connect::apply_client(k, &entry, &home, replace, false) {
            Ok(Outcome::Added) => ("registrado", "Quedó registrado.".to_owned()),
            Ok(Outcome::Updated) => ("actualizado", "Quedó actualizado.".to_owned()),
            Ok(Outcome::Unchanged) => ("ya_estaba", "Ya estaba configurado.".to_owned()),
            Ok(Outcome::Different) => (
                "distinto",
                "Ya hay un `ferimenty` distinto; no lo cambié.".to_owned(),
            ),
            Ok(Outcome::Manual) => (
                "manual",
                "No lo cambié porque no puedo editarlo sin riesgo.".to_owned(),
            ),
            Err(e) => ("error", e),
        };
        if matches!(resultado, "registrado" | "actualizado") {
            restart.push(k.label());
        }
        let mut result = json!({"cliente": k.label(), "resultado": resultado, "mensaje": mensaje});
        if resultado == "manual" {
            let (file, block) = connect::manual_block(k, &entry, &home);
            result["archivo"] = json!(file);
            result["bloque"] = json!(block);
        }
        results.push(result);
    }
    Ok(json!({"resultados": results, "reiniciar": restart}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn accepted() -> ArranqueState {
        let mut s = ArranqueState::default();
        s.accept(DOCUMENTS_VERSION, "2026-12-10T10:00:00+00:00".into())
            .unwrap();
        s
    }

    #[test]
    fn only_the_current_documents_version_is_accepted() {
        let mut s = ArranqueState::default();
        assert!(!s.terms_accepted());
        let e = s.accept("2020-01-01", "x".into()).unwrap_err();
        assert!(matches!(e, FerimentyError::Validation(_)));
        assert!(!s.terms_accepted() && s.terms_version.is_none());
        s.accept(DOCUMENTS_VERSION, "2026-12-10T10:00:00+00:00".into())
            .unwrap();
        assert!(s.terms_accepted());
        // Si cambian los documentos, una aceptación vieja deja de valer.
        s.terms_version = Some("2026-01-01".into());
        assert!(!s.terms_accepted());
    }

    #[test]
    fn complete_follows_the_contract_in_every_combination() {
        use ModelPhase::*;
        for terms in [false, true] {
            for voice in ["no_instalado", "instalando", "error", "listo"] {
                for phase in [Pending, Skipped, Installing, Ready, Error] {
                    let mut s = if terms {
                        accepted()
                    } else {
                        ArranqueState::default()
                    };
                    s.model.phase = phase;
                    let expected = terms && voice == "listo" && matches!(phase, Skipped | Ready);
                    assert_eq!(s.complete(voice), expected, "{terms} {voice} {phase:?}");
                }
            }
        }
    }

    #[test]
    fn state_round_trips_atomically_with_private_permissions() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("arranque.json");
        let mut s = accepted();
        s.model = LocalModel {
            phase: ModelPhase::Ready,
            model: Some("qwen3:4b".into()),
            ..LocalModel::default()
        };
        s.vision = LocalModel {
            phase: ModelPhase::Ready,
            model: Some("qwen3-vl:2b".into()),
            ..LocalModel::default()
        };
        s.save(&p).unwrap();
        assert_eq!(ArranqueState::load(&p), s);
        // La visión es opcional: no cambia `completo`.
        s.vision.phase = ModelPhase::Pending;
        assert!(s.complete("listo"));
        assert!(!d.path().join("arranque.json.tmp").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        // Regrabar sobre un archivo existente también deja 0600.
        s.save(&p).unwrap();
    }

    #[test]
    fn missing_corrupt_or_odd_files_mean_a_clean_start() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("arranque.json");
        assert_eq!(ArranqueState::load(&p), ArranqueState::default());
        for bad in [
            "",
            "{",
            "[]",
            "\"x\"",
            "{\"modelo_local\":{\"estado\":\"raro\"}}",
        ] {
            std::fs::write(&p, bad).unwrap();
            assert_eq!(ArranqueState::load(&p), ArranqueState::default(), "{bad:?}");
        }
        // «instalando» no sobrevive a un reinicio.
        std::fs::write(
            &p,
            r#"{"modelo_local":{"estado":"instalando","modelo":"m"}}"#,
        )
        .unwrap();
        let s = ArranqueState::load(&p);
        assert_eq!(s.model.phase, ModelPhase::Pending);
        assert!(!s.model.message.is_empty());
    }

    #[test]
    fn df_output_and_space_math() {
        let out = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk3s5 488245288 300000000 150000000 67% /System/Volumes/Data\n";
        assert_eq!(parse_df(out), Some(150_000_000 * 1024));
        assert_eq!(parse_df("solo una línea"), None);
        assert!(required_bytes("qwen3:4b") > approx_model_bytes("qwen3:4b"));
        assert!(required_bytes("desconocido") > 8 * GIB);
    }

    #[derive(Clone, Copy)]
    enum Diffusion {
        Succeeds,
        Fails,
        WaitsForCancel,
    }

    struct FakeHost {
        url: String,
        free: Option<u64>,
        installed: bool,
        home: PathBuf,
        /// `None`: el equipo no admite la difusión local.
        diffusion: Option<Diffusion>,
    }

    #[async_trait]
    impl Host for FakeHost {
        async fn recommended_model(&self) -> Option<String> {
            Some("qwen3:4b".into())
        }
        async fn free_bytes(&self, _: &Path) -> Option<u64> {
            self.free
        }
        fn ollama_url(&self) -> String {
            self.url.clone()
        }
        fn ollama_installed(&self) -> bool {
            self.installed
        }
        async fn start_ollama(&self) -> bool {
            false
        }
        fn home(&self) -> Option<PathBuf> {
            Some(self.home.clone())
        }
        fn mcp_entry(&self) -> Result<Entry, String> {
            Ok(Entry {
                command: "/bin/ferimenty".into(),
                args: vec!["mcp-stdio".into()],
            })
        }
        fn diffusion_supported(&self) -> bool {
            self.diffusion.is_some()
        }
        fn diffusion_bytes(&self) -> u64 {
            4 * GIB
        }
        async fn install_diffusion(
            &self,
            progress: &dyn ferimenty_adapter_tts_http::installer::Progress,
            cancel: &AtomicBool,
        ) -> Result<(), FerimentyError> {
            progress.set_phase("Descargando Stable Diffusion 1.5");
            progress.add(GIB);
            match self.diffusion {
                Some(Diffusion::Succeeds) => Ok(()),
                Some(Diffusion::Fails) => Err(FerimentyError::Internal("sin red".into())),
                Some(Diffusion::WaitsForCancel) => {
                    for _ in 0..100 {
                        if cancel.load(Ordering::SeqCst) {
                            return Err(FerimentyError::Cancelled);
                        }
                        tokio::time::sleep(Duration::from_millis(20)).await;
                    }
                    Ok(())
                }
                None => Err(FerimentyError::NotFound("difusión local".into())),
            }
        }
    }

    fn service(dir: &Path, url: &str, free: Option<u64>, installed: bool) -> FirstRunService {
        FirstRunService::new(
            dir,
            Arc::new(FakeHost {
                url: url.into(),
                free,
                installed,
                home: dir.join("home"),
                diffusion: None,
            }),
        )
    }

    fn diffusion_service(
        dir: &Path,
        free: Option<u64>,
        mode: Option<Diffusion>,
    ) -> FirstRunService {
        FirstRunService::new(
            dir,
            Arc::new(FakeHost {
                url: DEAD.into(),
                free,
                installed: false,
                home: dir.join("home"),
                diffusion: mode,
            }),
        )
    }

    async fn wait_diffusion(s: &FirstRunService, phase: ModelPhase) -> ArranqueState {
        for _ in 0..100 {
            let st = s.snapshot();
            if st.diffusion.phase == phase {
                return st;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("la difusión no llegó a {phase:?}: {:?}", s.snapshot());
    }

    #[tokio::test]
    async fn diffusion_requires_terms_a_supported_mac_and_space() {
        let d = tempfile::tempdir().unwrap();
        let s = diffusion_service(d.path(), Some(100 * GIB), Some(Diffusion::Succeeds));
        assert!(s.install_diffusion().await.is_err(), "sin términos");
        let unsupported = diffusion_service(d.path(), Some(100 * GIB), None);
        unsupported.accept_terms(DOCUMENTS_VERSION).await.unwrap();
        let e = unsupported.install_diffusion().await.unwrap_err();
        assert!(matches!(e, FerimentyError::ToolMissing(_)), "{e}");
        assert_eq!(
            unsupported.status("listo").await["difusion_local"]["disponible"],
            false
        );
        let tight = diffusion_service(d.path(), Some(GIB), Some(Diffusion::Succeeds));
        let msg = tight.install_diffusion().await.unwrap_err().to_string();
        assert!(msg.contains("faltan"), "{msg}");
        assert_eq!(tight.snapshot().diffusion.phase, ModelPhase::Pending);
    }

    #[tokio::test]
    async fn diffusion_installs_reports_progress_and_never_blocks_completion() {
        let d = tempfile::tempdir().unwrap();
        let s = diffusion_service(d.path(), Some(100 * GIB), Some(Diffusion::Succeeds));
        s.accept_terms(DOCUMENTS_VERSION).await.unwrap();
        s.skip_local_model().await.unwrap();
        // Sin instalar la difusión, el asistente se puede completar.
        assert_eq!(s.status("listo").await["completo"], true);
        s.install_diffusion().await.unwrap();
        let done = wait_diffusion(&s, ModelPhase::Ready).await;
        assert_eq!(done.diffusion.bytes_done, done.diffusion.bytes_total);
        let status = s.status("listo").await;
        assert_eq!(status["difusion_local"]["estado"], "listo");
        assert_eq!(status["difusion_local"]["disponible"], true);
        assert_eq!(status["difusion_local"]["bytes_total"], 4 * GIB);
        // El estado persiste en arranque.json.
        let again = diffusion_service(d.path(), Some(100 * GIB), Some(Diffusion::Succeeds));
        assert_eq!(again.snapshot().diffusion.phase, ModelPhase::Ready);
    }

    #[tokio::test]
    async fn diffusion_failure_and_cancel_leave_it_retryable() {
        let d = tempfile::tempdir().unwrap();
        let s = diffusion_service(d.path(), Some(100 * GIB), Some(Diffusion::Fails));
        s.accept_terms(DOCUMENTS_VERSION).await.unwrap();
        s.install_diffusion().await.unwrap();
        let failed = wait_diffusion(&s, ModelPhase::Error).await;
        assert!(failed.diffusion.message.contains("sin red"));
        assert!(s.install_diffusion().await.is_ok(), "se puede reintentar");

        let c = tempfile::tempdir().unwrap();
        let s = diffusion_service(c.path(), Some(100 * GIB), Some(Diffusion::WaitsForCancel));
        s.accept_terms(DOCUMENTS_VERSION).await.unwrap();
        s.install_diffusion().await.unwrap();
        assert!(s.skip_diffusion().await.is_err(), "no se omite en curso");
        s.cancel_diffusion().await;
        let st = wait_diffusion(&s, ModelPhase::Pending).await;
        assert!(st.diffusion.message.contains("cancelada"));
        s.skip_diffusion().await.unwrap();
        assert_eq!(s.snapshot().diffusion.phase, ModelPhase::Skipped);
    }

    const DEAD: &str = "http://127.0.0.1:9";

    async fn wait_phase(s: &FirstRunService, phase: ModelPhase) -> ArranqueState {
        for _ in 0..100 {
            let st = s.snapshot();
            if st.model.phase == phase {
                return st;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("no llegó a {phase:?}: {:?}", s.snapshot());
    }

    #[tokio::test]
    async fn install_requires_terms_space_and_ollama() {
        let d = tempfile::tempdir().unwrap();
        let s = service(d.path(), DEAD, Some(100 * GIB), true);
        assert!(s.install_local_model().await.is_err(), "sin términos");
        s.accept_terms(DOCUMENTS_VERSION).await.unwrap();
        // Instalado pero cerrado.
        let e = s.install_local_model().await.unwrap_err();
        assert!(matches!(e, FerimentyError::ToolMissing(_)), "{e}");
        // No instalado.
        let s2 = service(d.path(), DEAD, Some(100 * GIB), false);
        assert!(
            s2.install_local_model()
                .await
                .unwrap_err()
                .to_string()
                .contains("ollama.com")
        );
        // Sin espacio: dice cuánto falta y no arranca.
        let s3 = service(d.path(), DEAD, Some(GIB), true);
        let msg = s3.install_local_model().await.unwrap_err().to_string();
        assert!(msg.contains("faltan"), "{msg}");
        assert_eq!(s3.snapshot().model.phase, ModelPhase::Pending);
    }

    #[tokio::test]
    async fn install_streams_progress_from_ollama_and_persists_ready() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/version"))
            .respond_with(ResponseTemplate::new(200).set_body_string("{}"))
            .mount(&server)
            .await;
        let body = "{\"status\":\"pulling a\",\"digest\":\"sha256:a\",\"total\":100,\"completed\":100}\n{\"status\":\"success\"}\n";
        Mock::given(method("POST"))
            .and(path("/api/pull"))
            .respond_with(ResponseTemplate::new(200).set_body_string(body))
            .mount(&server)
            .await;
        let d = tempfile::tempdir().unwrap();
        let s = service(d.path(), &server.uri(), Some(100 * GIB), true);
        s.accept_terms(DOCUMENTS_VERSION).await.unwrap();
        s.install_local_model().await.unwrap();
        let st = wait_phase(&s, ModelPhase::Ready).await;
        assert_eq!((st.model.bytes_done, st.model.bytes_total), (100, 100));
        assert_eq!(st.model.model.as_deref(), Some("qwen3:4b"));
        // Quedó guardado y el JSON del contrato lo refleja.
        assert_eq!(
            ArranqueState::load(&d.path().join("arranque.json"))
                .model
                .phase,
            ModelPhase::Ready
        );
        let v = s.status("listo").await;
        assert_eq!(v["completo"], true);
        assert_eq!(v["modelo_local"]["ollama"], "corriendo");
        assert_eq!(v["version_documentos"], DOCUMENTS_VERSION);
        assert_eq!(v["espacio_libre_bytes"], 100 * GIB);
        // Una segunda petición con el modelo listo no vuelve a descargar.
        s.install_local_model().await.unwrap();
    }

    #[tokio::test]
    async fn cancel_returns_to_pending_and_failures_become_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/version"))
            .respond_with(ResponseTemplate::new(200).set_body_string("{}"))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/pull"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_string("{\"status\":\"pulling manifest\"}\n")
                    .set_delay(Duration::from_secs(30)),
            )
            .mount(&server)
            .await;
        let d = tempfile::tempdir().unwrap();
        let s = service(d.path(), &server.uri(), None, true);
        s.accept_terms(DOCUMENTS_VERSION).await.unwrap();
        s.install_local_model().await.unwrap();
        assert!(s.skip_local_model().await.is_err(), "no se omite a medias");
        assert_eq!(
            s.status("listo").await["modelo_local"]["estado"],
            "instalando"
        );
        s.cancel_local_model().await;
        let st = wait_phase(&s, ModelPhase::Pending).await;
        assert!(st.model.message.contains("cancelada"));

        let failing = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/version"))
            .respond_with(ResponseTemplate::new(200).set_body_string("{}"))
            .mount(&failing)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/pull"))
            .respond_with(
                ResponseTemplate::new(200).set_body_string("{\"error\":\"disco lleno\"}\n"),
            )
            .mount(&failing)
            .await;
        let s = service(d.path(), &failing.uri(), None, true);
        s.install_local_model().await.unwrap();
        let st = wait_phase(&s, ModelPhase::Error).await;
        assert!(
            st.model.message.contains("disco lleno"),
            "{}",
            st.model.message
        );
    }

    #[tokio::test]
    async fn skip_and_terms_are_persisted_and_status_matches_the_contract() {
        let d = tempfile::tempdir().unwrap();
        let s = service(d.path(), DEAD, Some(5 * GIB), false);
        let v = s.status("no_instalado").await;
        assert_eq!(v["terminos"]["aceptados"], false);
        assert_eq!(v["modelo_local"]["estado"], "pendiente");
        assert_eq!(v["modelo_local"]["ollama"], "no_instalado");
        assert_eq!(v["completo"], false);
        let bad = s.accept_terms("1999").await.unwrap_err();
        assert!(matches!(bad, FerimentyError::Validation(_)));
        s.accept_terms(DOCUMENTS_VERSION).await.unwrap();
        s.skip_local_model().await.unwrap();
        // Otro servicio sobre la misma carpeta lo recupera.
        let again = service(d.path(), DEAD, None, false);
        let v = again.status("listo").await;
        assert_eq!(v["terminos"]["aceptados"], true);
        assert!(
            v["terminos"]["aceptados_en"]
                .as_str()
                .unwrap()
                .contains('T')
        );
        assert_eq!(v["modelo_local"]["estado"], "omitido");
        assert_eq!(v["completo"], true);
    }

    #[tokio::test]
    async fn a_local_model_that_already_exists_can_be_chosen_checked_and_dropped() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "llama3.1:8b"}]})),
            )
            .mount(&server)
            .await;
        let d = tempfile::tempdir().unwrap();
        let s = service(d.path(), DEAD, None, false);
        assert!(s.local_model_choice().await.is_null());
        // Un modelo que el servidor no tiene, una dirección insegura y un tipo desconocido se rechazan.
        assert!(
            s.set_local_model_choice("openai", &server.uri(), "otro")
                .await
                .is_err()
        );
        assert!(
            s.set_local_model_choice("openai", "http://ejemplo.com", "llama3.1:8b")
                .await
                .is_err()
        );
        assert!(
            s.set_local_model_choice("nube", &server.uri(), "llama3.1:8b")
                .await
                .is_err()
        );
        assert!(!d.path().join(LOCAL_MODEL_FILE).exists());
        s.set_local_model_choice("openai", &server.uri(), "llama3.1:8b")
            .await
            .unwrap();
        assert_eq!(s.local_model_choice().await["model"], "llama3.1:8b");
        let mut cfg = ferimenty_config::Config::from_toml_str(include_str!(
            "../../../deploy/profiles/dev-mac.toml"
        ))
        .unwrap();
        apply_local_choice(&mut cfg, &load_local_choice(d.path()).unwrap());
        assert_eq!(cfg.llm.adapter, "openai");
        assert_eq!(cfg.llm.writer_model.as_deref(), Some("llama3.1:8b"));
        assert!(cfg.llm.thinking_model.is_none());
        s.clear_local_model_choice().await.unwrap();
        assert!(s.local_model_choice().await.is_null());
    }

    #[tokio::test]
    async fn connect_registers_in_a_temporary_home_only() {
        let d = tempfile::tempdir().unwrap();
        let s = service(d.path(), DEAD, None, false);
        // Nada detectado en `auto`: respuesta vacía, no error.
        let none = s.connect_ai("auto", false).await.unwrap();
        assert_eq!(none["resultados"].as_array().unwrap().len(), 0);
        // «estado» no toca nada: sin clientes instalados, todos figuran como no instalados.
        let none = s.connect_ai("estado", false).await.unwrap();
        assert!(
            none["clientes"]
                .as_array()
                .unwrap()
                .iter()
                .all(|c| c["estado"] == "no_instalado")
        );
        assert!(!d.path().join("home/.codex").exists());
        let first = s.connect_ai("codex", false).await.unwrap();
        assert_eq!(first["resultados"][0]["cliente"], "Codex");
        assert_eq!(first["resultados"][0]["resultado"], "registrado");
        assert_eq!(first["reiniciar"][0], "Codex");
        let cfg = d.path().join("home/.codex/config.toml");
        assert!(
            std::fs::read_to_string(&cfg)
                .unwrap()
                .contains("mcp_servers.ferimenty")
        );
        let status = s.connect_ai("estado", false).await.unwrap();
        assert_eq!(status["clientes"][0]["id"], "codex");
        assert_eq!(status["clientes"][0]["estado"], "conectado");
        let again = s.connect_ai("codex", false).await.unwrap();
        assert_eq!(again["resultados"][0]["resultado"], "ya_estaba");
        assert_eq!(again["reiniciar"].as_array().unwrap().len(), 0);
        // Una entrada distinta no se pisa.
        std::fs::write(&cfg, "[mcp_servers.ferimenty]\ncommand = \"otro\"\n").unwrap();
        let diff = s.connect_ai("codex", false).await.unwrap();
        assert_eq!(diff["resultados"][0]["resultado"], "distinto");
        let status = s.connect_ai("estado", false).await.unwrap();
        assert_eq!(status["clientes"][0]["estado"], "distinto");
        // Con `replace` (botón «Reemplazar») sí se actualiza, y el resto del archivo se conserva.
        let fixed = s.connect_ai("codex", true).await.unwrap();
        assert_eq!(fixed["resultados"][0]["resultado"], "actualizado");
        assert_eq!(fixed["reiniciar"][0], "Codex");
        assert!(std::fs::read_to_string(&cfg).unwrap().contains("mcp-stdio"));
    }
}
