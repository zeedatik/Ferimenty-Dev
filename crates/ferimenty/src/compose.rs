//! Construcción de `App` a partir de `Config`: perfiles `fake`, `media`, `dev-mac` o un TOML propio.

use chrono::{DateTime, Utc};
use ferimenty_adapter_align_proportional::ProportionalAligner;
use ferimenty_adapter_capture_chromium::{ChromiumCapturer, ChromiumConfig};
use ferimenty_adapter_ffmpeg::{FfmpegAssembler, FfmpegConfig};
use ferimenty_adapter_fs::FsArtifactStore;
use ferimenty_adapter_llm_ollama::{OllamaBackend, OllamaConfig, RequestLimits};
use ferimenty_adapter_llm_openai::{OpenAiBackend, OpenAiConfig};
use ferimenty_adapter_sqlite::SqliteRepository;
use ferimenty_adapter_tts_http::{HttpTts, HttpTtsConfig, QwenConfig, QwenTts};
use ferimenty_adapter_tts_say::{SayConfig, SayTts};
use ferimenty_app::{App, AppConfig, AppDeps, RandomIdGen, SemaphoreGate};
use ferimenty_config::{Config, LlmConfig};
use ferimenty_domain::{Clock, FerimentyError};
use ferimenty_ports::{
    LlmBackend, LlmRole, MotionCapturer, SceneCapturer, SpeechSynthesizer, VideoAssembler,
};
use ferimenty_testkit::{FakeAligner, FakeAssembler, FakeCapturer, FakeLlm, FakeTts};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const PROFILE_FAKE: &str = include_str!("../../../deploy/profiles/fake.toml");
const PROFILE_MEDIA: &str = include_str!("../../../deploy/profiles/media.toml");
const PROFILE_MEDIA_VOZ: &str = include_str!("../../../deploy/profiles/media-voz.toml");
const PROFILE_DEV_MAC: &str = include_str!("../../../deploy/profiles/dev-mac.toml");

/// Reloj real. `chrono` aquí no trae la feature `clock`, así que se parte de `SystemTime`.
#[derive(Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        let d = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        DateTime::from_timestamp(d.as_secs() as i64, d.subsec_nanos()).unwrap_or_default()
    }
}

/// `App` ya compuesta, más lo que la entrada (CLI/HTTP) necesita conocer.
pub struct Built {
    pub app: App,
    pub artifacts: Arc<FsArtifactStore>,
    pub data_dir: PathBuf,
    pub config: Config,
    /// Cuenta de la persona; el `App` ya usa su cuota. `serve` arranca su mantenimiento en segundo plano.
    pub account: Arc<ferimenty_account::AccountService>,
    /// Mientras viva, los demás procesos saben que este usa la carpeta de datos.
    pub presence: crate::presence::Presence,
}

fn cfg_err(e: ferimenty_config::ConfigError) -> FerimentyError {
    FerimentyError::Internal(format!("configuración: {e}"))
}

/// `fake`, `media` y `dev-mac` son perfiles embebidos; cualquier otro valor es una ruta a un TOML.
pub fn load_profile(name_or_path: &str) -> Result<Config, FerimentyError> {
    match name_or_path {
        "fake" => Config::from_toml_str(PROFILE_FAKE),
        "media" => Config::from_toml_str(PROFILE_MEDIA),
        "media-voz" => Config::from_toml_str(PROFILE_MEDIA_VOZ),
        "dev-mac" => Config::from_toml_str(PROFILE_DEV_MAC),
        p => Config::from_file(Path::new(p)),
    }
    .map_err(cfg_err)
}

fn opt_path(v: &Option<String>, auto: &[&str]) -> Option<PathBuf> {
    v.as_deref()
        .filter(|s| !auto.contains(s))
        .map(PathBuf::from)
}

fn host_lock_path(path: &Path) -> Result<PathBuf, FerimentyError> {
    if path != Path::new("auto") {
        return std::path::absolute(path)
            .map_err(|e| FerimentyError::Internal(format!("turno local {}: {e}", path.display())));
    }
    let home = std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .ok_or_else(|| {
            FerimentyError::Internal("El turno local automático requiere HOME".into())
        })?;
    let directory = if cfg!(target_os = "macos") {
        "Library/Application Support/Ferimenty"
    } else {
        ".cache/ferimenty"
    };
    Ok(PathBuf::from(home).join(directory).join("heavy-turn.lock"))
}

pub fn ollama_config(l: &LlmConfig) -> OllamaConfig {
    let mut c = OllamaConfig::default();
    if let Some(v) = &l.base_url {
        c.base_url = v.clone();
    }
    if let Some(v) = &l.writer_model {
        c.writer_model = v.clone();
    }
    if let Some(v) = &l.planner_model {
        c.planner_model = v.clone();
    }
    if let Some(v) = &l.scene_model {
        c.scene_model = v.clone();
    }
    c.illustration_model.clone_from(&l.illustration_model);
    c.thinking_model = l.thinking_model.clone();
    if let Some(v) = l.num_ctx {
        c.num_ctx = v;
    }
    let limits = l.role_limits;
    c.role_limits = [
        (LlmRole::ScriptWriter, limits.script_writer),
        (LlmRole::Critic, limits.critic),
        (LlmRole::Segmenter, limits.segmenter),
        (LlmRole::SceneAuthor, limits.scene_author),
        (LlmRole::SceneFixer, limits.scene_fixer),
    ]
    .into_iter()
    .map(|(role, limits)| {
        (
            role,
            RequestLimits {
                num_ctx: limits.num_ctx,
                max_output_tokens: limits.max_output_tokens,
            },
        )
    })
    .collect();
    if let Some(v) = l.thinking_budget_tokens {
        c.thinking_budget_tokens = v;
    }
    if let Some(v) = &l.keep_alive {
        c.keep_alive = v.clone();
    }
    c
}

/// Comprueba conectividad y modelos sin cargar pesos ni abrir una base de proyectos.
pub async fn check_llm(cfg: &Config) -> Result<(), FerimentyError> {
    if cfg.llm.adapter == "openai" {
        let model = ferimenty_config::openai_model(&cfg.llm).unwrap_or_default();
        let mut c = OpenAiConfig::local(cfg.llm.base_url.as_deref().unwrap_or_default(), model);
        c.api_key = cfg
            .llm
            .api_key_env
            .as_deref()
            .and_then(|name| std::env::var(name).ok())
            .filter(|key| !key.trim().is_empty());
        let report = OpenAiBackend::new(c)?.diagnostics().await.ok_or_else(|| {
            FerimentyError::Internal("el servidor no devolvió su diagnóstico".into())
        })?;
        if let Some(error) = report.error {
            return Err(FerimentyError::ToolMissing(error));
        }
        println!(
            "Servidor compatible con OpenAI disponible en {}",
            report.endpoint
        );
        for model in report.models {
            let status = if model.installed {
                "disponible"
            } else {
                "no aparece en la lista"
            };
            println!("{}: {} ({status})", model.role, model.name);
            if !model.installed {
                return Err(FerimentyError::ToolMissing(format!(
                    "Falta el modelo {}",
                    model.name
                )));
            }
        }
        return Ok(());
    }
    if cfg.llm.adapter != "ollama" {
        println!(
            "LLM: {} (sin servidor Ollama en este perfil)",
            cfg.llm.adapter
        );
        return Ok(());
    }

    let backend = OllamaBackend::new(ollama_config(&cfg.llm))?;
    let report = backend
        .diagnostics()
        .await
        .ok_or_else(|| FerimentyError::Internal("Ollama no devolvió su diagnóstico".into()))?;
    if let Some(error) = report.error {
        return Err(FerimentyError::ToolMissing(error));
    }
    println!("Ollama disponible en {}", report.endpoint);
    let mut missing = Vec::new();
    for model in report.models {
        if model.required && !model.installed {
            missing.push(format!("{}: {}", model.role, model.name));
        }
        let status = match (model.installed, model.required) {
            (true, _) => "instalado",
            (false, true) => "falta descargar",
            (false, false) => "opcional, falta descargar",
        };
        println!("{}: {} ({status})", model.role, model.name);
    }
    if missing.is_empty() {
        Ok(())
    } else {
        Err(FerimentyError::ToolMissing(format!(
            "Faltan modelos en Ollama. {}",
            missing.join(" · ")
        )))
    }
}

/// Construye los adaptadores del perfil. `data_dir` sustituye a `[data] dir` si se indica.
/// Carpeta Documentos del usuario que ejecuta la app.
fn documents_dir() -> Option<PathBuf> {
    let home = if cfg!(windows) {
        std::env::var_os("USERPROFILE")
    } else {
        std::env::var_os("HOME")
    }?;
    let home = PathBuf::from(home);
    home.is_absolute().then(|| home.join("Documents"))
}

/// Resuelve `[delivery].dir` (o `FERIMENTY_DELIVERY_DIR`) a una ruta absoluta del usuario actual. `{documents}`
/// es su carpeta Documentos. `off` o vacío apagan la entrega; una ruta relativa o sin resolver también.
pub fn resolve_delivery(raw: Option<&str>, documents: Option<&Path>) -> Option<PathBuf> {
    let raw = raw?.trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("off") {
        return None;
    }
    let path = match raw.strip_prefix("{documents}") {
        Some(rest) => documents?.join(rest.trim_start_matches(['/', '\\'])),
        None => PathBuf::from(raw),
    };
    path.is_absolute().then_some(path)
}

fn delivery_dir(cfg: &ferimenty_config::DeliveryConfig) -> Option<PathBuf> {
    let env = std::env::var("FERIMENTY_DELIVERY_DIR").ok();
    resolve_delivery(
        env.as_deref().or(cfg.dir.as_deref()),
        documents_dir().as_deref(),
    )
}

/// Localiza el motor 3D. `raw` es `[capture] engine_3d` ("auto" si falta, "off" o ruta absoluta);
/// `dev` (`FERIMENTY_3D_BIN`) lo sustituye en desarrollo. Solo dice dónde está: el permiso lo da la cuenta.
pub fn resolve_engine_3d(
    raw: Option<&str>,
    dev: Option<PathBuf>,
    exe_dir: Option<&Path>,
) -> Option<PathBuf> {
    let raw = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("auto");
    let path = match dev.filter(|p| p.is_absolute()) {
        Some(p) => p,
        None if raw.eq_ignore_ascii_case("off") => return None,
        None if raw.eq_ignore_ascii_case("auto") => {
            exe_dir?.join(format!("ferimenty-3d{}", std::env::consts::EXE_SUFFIX))
        }
        None => PathBuf::from(raw),
    };
    (path.is_absolute() && ferimenty_adapter_capture_chromium::executable(&path)).then_some(path)
}

fn engine_3d(raw: Option<&str>) -> Option<PathBuf> {
    let exe = std::env::current_exe()
        .ok()
        .map(|p| p.canonicalize().unwrap_or(p));
    resolve_engine_3d(
        raw,
        std::env::var_os("FERIMENTY_3D_BIN").map(PathBuf::from),
        exe.as_deref().and_then(Path::parent),
    )
}

pub fn build(cfg: &Config, data_dir: Option<&Path>) -> Result<Built, FerimentyError> {
    let data_dir = data_dir.map_or_else(|| cfg.data.dir.clone(), Path::to_path_buf);
    // Rutas absolutas: ffmpeg resuelve las del archivo `concat` relativas a ese archivo.
    let data_dir = std::path::absolute(&data_dir)
        .map_err(|e| FerimentyError::Internal(format!("{}: {e}", data_dir.display())))?;
    std::fs::create_dir_all(&data_dir)
        .map_err(|e| FerimentyError::Internal(format!("{}: {e}", data_dir.display())))?;
    // El modelo local que la persona eligió entre los que ya tiene sustituye al del perfil.
    let overridden;
    let cfg = match crate::arranque::load_local_choice(&data_dir) {
        Some(choice) => {
            let mut c = cfg.clone();
            crate::arranque::apply_local_choice(&mut c, &choice);
            c.validate().map_err(cfg_err)?;
            overridden = c;
            &overridden
        }
        None => cfg,
    };
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let db = Arc::new(SqliteRepository::open(
        data_dir.join("ferimenty.db"),
        clock.clone(),
    )?);
    let artifacts = Arc::new(FsArtifactStore::new(data_dir.join("proyectos")));

    let mut app_cfg = AppConfig {
        brand_watermark: cfg.assembler.brand_watermark,
        delivery_dir: delivery_dir(&cfg.delivery),
        ..AppConfig::default()
    };
    let llm: Arc<dyn LlmBackend> = match cfg.llm.adapter.as_str() {
        "ollama" => {
            let c = ollama_config(&cfg.llm);
            app_cfg.script_thinking_budget_tokens = c
                .thinking_model
                .as_deref()
                .filter(|model| !model.trim().is_empty())
                .map(|_| c.thinking_budget_tokens);
            let num_ctx = c.num_ctx;
            // Diagnóstico opt-in (`FERIMENTY_LLM_TRACE=<dir>`): guarda lo que entra y sale del LLM.
            ferimenty_app::llm_trace::TracingLlm::from_env(
                Arc::new(OllamaBackend::new(c)?),
                num_ctx,
            )?
        }
        "openai" => {
            let model = ferimenty_config::openai_model(&cfg.llm).unwrap_or_default();
            let mut c = OpenAiConfig::local(cfg.llm.base_url.as_deref().unwrap_or_default(), model);
            // La clave se lee del entorno por su nombre; si la variable no existe se sigue sin clave.
            c.api_key = cfg
                .llm
                .api_key_env
                .as_deref()
                .and_then(|name| std::env::var(name).ok())
                .filter(|key| !key.trim().is_empty());
            ferimenty_app::llm_trace::TracingLlm::from_env(
                Arc::new(OpenAiBackend::new(c)?),
                cfg.llm.num_ctx.unwrap_or(4096),
            )?
        }
        _ => Arc::new(FakeLlm::new()),
    };
    let tts: Arc<dyn SpeechSynthesizer> = match cfg.tts.adapter.as_str() {
        "say" => Arc::new(SayTts::new(SayConfig::default())),
        "http" => Arc::new(HttpTts::new(HttpTtsConfig::new(
            cfg.tts.base_url.clone().unwrap_or_default(),
        ))?),
        "qwen" => {
            // `FERIMENTY_VOICE_HOME` comparte modelos, entorno y voces entre carpetas de datos.
            let home = std::env::var_os("FERIMENTY_VOICE_HOME")
                .map_or_else(|| data_dir.clone(), PathBuf::from);
            let mut q = QwenConfig::new(&home);
            q.fallback = match cfg.tts.fallback.as_deref() {
                Some("say") => Some(Arc::new(SayTts::new(SayConfig::default()))),
                _ => None,
            };
            if let Some(s) = cfg.tts.idle_seconds {
                q.idle_seconds = s;
            }
            if cfg.tts.trim_silence == Some(false) {
                q.silence = None;
            } else if let (Some(limits), Some(ms)) = (q.silence.as_mut(), cfg.tts.max_pause_ms) {
                limits.max_pause_s = ms as f32 / 1000.0;
                limits.ellipsis_pause_s = limits.ellipsis_pause_s.max(limits.max_pause_s);
            }
            Arc::new(QwenTts::new(q))
        }
        _ => Arc::new(FakeTts::new()),
    };
    let real_capture = cfg.capture.adapter == "chromium";
    let (capturer, motion): (Arc<dyn SceneCapturer>, Arc<dyn MotionCapturer>) = if real_capture {
        let chromium = Arc::new(ChromiumCapturer::new(ChromiumConfig {
            binary: opt_path(&cfg.capture.binary, &["auto"]),
            extra_args: cfg.capture.extra_args.clone(),
            engine_3d: engine_3d(cfg.capture.engine_3d.as_deref()),
            rgb24: cfg.capture.frames_3d.as_deref() != Some("jpeg"),
            auto_3d: std::env::var("FERIMENTY_3D_AUTO").is_ok_and(|v| v == "1"),
            ..Default::default()
        }));
        (chromium.clone(), chromium)
    } else {
        let fake = Arc::new(FakeCapturer::new());
        (fake.clone(), fake)
    };
    let real_ffmpeg = cfg.assembler.adapter == "ffmpeg";
    let assembler: Arc<dyn VideoAssembler> = if real_ffmpeg {
        Arc::new(FfmpegAssembler::new(FfmpegConfig {
            ffmpeg: opt_path(&cfg.assembler.binary, &["auto", "ffmpeg"]),
            ffprobe: None,
        })?)
    } else {
        Arc::new(FakeAssembler::new())
    };

    app_cfg
        .labels
        .insert("align".into(), cfg.align.adapter.clone());
    app_cfg
        .labels
        .insert("assembler".into(), cfg.assembler.adapter.clone());
    app_cfg.tools.insert("ffmpeg".into(), real_ffmpeg);
    app_cfg.tools.insert("chromium".into(), real_capture);
    app_cfg
        .tools
        .insert("ollama".into(), cfg.llm.adapter == "ollama");

    let mut gate = SemaphoreGate::new(cfg.resources.heavy_slots as usize);
    if let Some(path) = &cfg.resources.host_lock {
        gate = gate.with_host_lock(host_lock_path(path)?)?;
    }
    let deps = AppDeps {
        llm,
        tts,
        aligner: if cfg.align.adapter == "proportional" {
            Arc::new(ProportionalAligner)
        } else {
            Arc::new(FakeAligner)
        },
        // Las dos capacidades se ofrecen cuando el equipo las tiene; cada proyecto decide si las usa
        // (`vision_local`, `difusion_local`) o la variable de entorno las fuerza para todos.
        vision: if real_capture {
            Some(Arc::new(ferimenty_adapter_llm_ollama::LocalVision))
        } else {
            None
        },
        illustrator: if real_capture && ferimenty_adapter_tts_http::diffusion::supported() {
            Some(Arc::new(ferimenty_adapter_mcp::LocalDiffusion(
                data_dir.join("biblioteca/fondos"),
            )))
        } else {
            None
        },
        capturer,
        motion,
        assembler,
        repo: db.clone(),
        jobs: db.clone(),
        events: db,
        artifacts: artifacts.clone(),
        clock,
        ids: Arc::new(RandomIdGen::default()),
        gate: Arc::new(gate),
    };
    let app = App::new(deps, app_cfg);
    let account = crate::cuenta::build_account(&cfg.cloud, &data_dir)?;
    app.set_video_quota(Arc::new(ferimenty_account::AccountHandle(account.clone())));
    Ok(Built {
        presence: crate::presence::Presence::announce(&data_dir),
        app,
        artifacts,
        data_dir,
        config: cfg.clone(),
        account,
    })
}

#[cfg(test)]
mod delivery_tests {
    use super::resolve_delivery;
    use std::path::{Path, PathBuf};

    #[test]
    fn documents_is_resolved_per_user() {
        let luis = Path::new("/Users/luis/Documents");
        let ana = Path::new("/Users/ana/Documents");
        let raw = Some("{documents}/Ferimenty");
        assert_eq!(
            resolve_delivery(raw, Some(luis)),
            Some(PathBuf::from("/Users/luis/Documents/Ferimenty"))
        );
        assert_eq!(
            resolve_delivery(raw, Some(ana)),
            Some(PathBuf::from("/Users/ana/Documents/Ferimenty"))
        );
    }

    #[test]
    fn it_can_be_turned_off_or_rejected() {
        let docs = Some(Path::new("/Users/luis/Documents"));
        assert_eq!(resolve_delivery(None, docs), None);
        assert_eq!(resolve_delivery(Some(""), docs), None);
        assert_eq!(resolve_delivery(Some("OFF"), docs), None);
        // Sin carpeta Documentos no se adivina una ruta; y las relativas no valen.
        assert_eq!(resolve_delivery(Some("{documents}/Ferimenty"), None), None);
        assert_eq!(resolve_delivery(Some("videos"), docs), None);
        assert_eq!(
            resolve_delivery(Some("/srv/entrega"), docs),
            Some(PathBuf::from("/srv/entrega"))
        );
    }
}

#[cfg(test)]
mod engine_3d_tests {
    use super::resolve_engine_3d;

    #[test]
    #[cfg(unix)]
    fn auto_looks_next_to_the_executable_and_requires_an_executable_file() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("ferimenty-3d");
        let here = Some(dir.path());
        assert_eq!(resolve_engine_3d(None, None, here), None);
        std::fs::write(&bin, "x").unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(resolve_engine_3d(Some("auto"), None, here), None);
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(resolve_engine_3d(None, None, here), Some(bin.clone()));
        assert_eq!(resolve_engine_3d(Some("off"), None, here), None);
        assert_eq!(resolve_engine_3d(Some("ferimenty-3d"), None, here), None);
        assert_eq!(
            resolve_engine_3d(bin.to_str(), None, None),
            Some(bin.clone())
        );
        assert_eq!(
            resolve_engine_3d(Some("off"), Some(bin.clone()), None),
            Some(bin.clone())
        );
        assert_eq!(
            resolve_engine_3d(None, Some("relativa".into()), here),
            Some(bin)
        );
    }
}
