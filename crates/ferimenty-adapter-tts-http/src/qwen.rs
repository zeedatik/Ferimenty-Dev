//! `QwenTts`: puerto `SpeechSynthesizer` con Qwen3-TTS local (contrato v14).
//!
//! Compone tres cosas:
//! - el **servicio** (sidecar Python en loopback, arrancado y parado por la app) con el cliente
//!   genérico [`HttpTts`];
//! - la **descarga** de pesos y entorno ([`crate::installer`]) con progreso visible;
//! - el **almacén de voces propias** (muestra + registro del consentimiento) en la carpeta de
//!   datos, con borrado a petición.
//!
//! Mientras el modelo no esté descargado, las voces `say`/eSpeak (adaptador de respaldo) siguen
//! funcionando y se rotulan con calidad baja. Un solo recurso pesado a la vez: el modelo vive en
//! un proceso aparte que `unload()` termina (la memoria vuelve entera al sistema).

use crate::installer::{self, Paths, Progress};
use crate::manifest::{
    Manifest, SIDECAR_PY, VOICE_QWEN_EN_AIDEN, VOICE_QWEN_EN_RYAN, VOICE_QWEN_EN_SERENA,
    VOICE_QWEN_ES_F, VOICE_QWEN_ES_M, VOICES_CATALOG,
};
use crate::{HttpTts, HttpTtsConfig, silence, wav_info, write_atomic};
use async_trait::async_trait;
use ferimenty_domain::logic::tts_text::normalize_for_speech;
use ferimenty_domain::logic::voice_sample::is_clone_id;
use ferimenty_domain::{CancelToken, FerimentyError, VoiceEngineStatus, VoiceInfo, VoiceRef};
use ferimenty_ports::{CloneVoiceRequest, SpeechRequest, SpeechResult, SpeechSynthesizer};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

pub const QWEN_ADAPTER_VERSION: &str = "tts-qwen/3";
/// Voz que resuelve `default` cuando el modelo está instalado.
pub const DEFAULT_QWEN_VOICE: &str = "qwen-es-f";

#[derive(Clone)]
pub struct QwenConfig {
    pub paths: Paths,
    /// Carpeta de voces propias: `<id>/sample.wav` + `meta.json`.
    pub voices_dir: PathBuf,
    /// Adaptador de respaldo (`say`/eSpeak) para las voces que no son de Qwen.
    pub fallback: Option<Arc<dyn SpeechSynthesizer>>,
    /// Segundos sin uso tras los que el servicio se libera solo.
    pub idle_seconds: u32,
    /// Recorte de silencios tras sintetizar (`None` lo apaga). No entra en `version()`: el audio ya
    /// grabado no queda obsoleto.
    pub silence: Option<silence::Limits>,
    pub manifest: Manifest,
    /// Solo pruebas: otro intérprete y script (sin entorno de Python ni pesos).
    pub launch_override: Option<LaunchOverride>,
    /// Solo pruebas: servidor local que imita al origen de las descargas.
    pub download_base_url: Option<String>,
}

#[derive(Clone, Debug)]
pub struct LaunchOverride {
    pub python: PathBuf,
    pub script: PathBuf,
}

impl QwenConfig {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            paths: Paths {
                models_dir: data_dir.join("models"),
                runtime_dir: data_dir.join("voice-runtime"),
            },
            voices_dir: data_dir.join("voces"),
            fallback: None,
            idle_seconds: 120,
            silence: Some(silence::Limits::default()),
            manifest: Manifest::embedded(),
            launch_override: None,
            download_base_url: None,
        }
    }
}

struct Running {
    child: Child,
    tts: Arc<HttpTts>,
}

#[derive(Default)]
struct Shared {
    estado: String,
    fase: String,
    archivo: String,
    mensaje: String,
}

struct Inner {
    cfg: QwenConfig,
    running: tokio::sync::Mutex<Option<Running>>,
    shared: Mutex<Shared>,
    done: AtomicU64,
    installing: AtomicBool,
    cancel: AtomicBool,
}

#[derive(Clone)]
pub struct QwenTts {
    inner: Arc<Inner>,
}

struct Tracker<'a>(&'a Inner);
impl Progress for Tracker<'_> {
    fn add(&self, bytes: u64) {
        self.0.done.fetch_add(bytes, Ordering::Relaxed);
    }
    fn set_file(&self, name: &str) {
        self.0.shared.lock().unwrap().archivo = name.to_string();
    }
    fn set_phase(&self, phase: &str) {
        self.0.shared.lock().unwrap().fase = phase.to_string();
    }
}

fn ext(m: impl Into<String>) -> FerimentyError {
    FerimentyError::External {
        service: "tts-qwen".into(),
        message: m.into(),
        retryable: false,
    }
}

fn io(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(e.to_string())
}

fn catalog() -> Vec<Value> {
    serde_json::from_str(VOICES_CATALOG).expect("catálogo de voces embebido")
}

pub fn is_qwen_voice(id: &str) -> bool {
    id.starts_with("qwen-") || is_clone_id(id)
}

impl QwenTts {
    pub fn new(cfg: QwenConfig) -> Self {
        Self {
            inner: Arc::new(Inner {
                cfg,
                running: tokio::sync::Mutex::new(None),
                shared: Mutex::new(Shared::default()),
                done: AtomicU64::new(0),
                installing: AtomicBool::new(false),
                cancel: AtomicBool::new(false),
            }),
        }
    }

    fn cfg(&self) -> &QwenConfig {
        &self.inner.cfg
    }

    /// Pesos verificados y entorno listos (con un lanzador de pruebas basta con los pesos).
    pub fn is_ready(&self) -> bool {
        let c = self.cfg();
        installer::weights_ready(&c.paths, &c.manifest)
            && (c.launch_override.is_some() || installer::runtime_ready(&c.paths, &c.manifest))
    }

    /// Voces propias en disco (`sample.wav` + `meta.json`).
    fn cloned(&self) -> Vec<VoiceInfo> {
        let Ok(rd) = std::fs::read_dir(&self.cfg().voices_dir) else {
            return Vec::new();
        };
        let mut out: Vec<VoiceInfo> = rd
            .flatten()
            .filter_map(|e| {
                let id = e.file_name().to_str()?.to_string();
                if !is_clone_id(&id) || !e.path().join("sample.wav").is_file() {
                    return None;
                }
                let meta: Value =
                    serde_json::from_slice(&std::fs::read(e.path().join("meta.json")).ok()?)
                        .ok()?;
                let mut v = VoiceInfo::new(
                    id,
                    meta["nombre"].as_str().unwrap_or("Mi voz"),
                    meta["idioma"].as_str().unwrap_or("es"),
                    "sample",
                );
                v.calidad = Some("alta".into());
                v.requiere_modelo = !self.is_ready();
                Some(v)
            })
            .collect();
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    fn voice_dir(&self, id: &str) -> Result<PathBuf, FerimentyError> {
        if !is_clone_id(id) {
            return Err(FerimentyError::NotFound(format!("voz {id}")));
        }
        Ok(self.cfg().voices_dir.join(id))
    }

    /// Escribe el script y las voces incluidas junto al entorno (solo si cambian).
    async fn stage_sidecar(&self) -> Result<(PathBuf, PathBuf), FerimentyError> {
        let dir = self.cfg().paths.sidecar_dir();
        let voices = dir.join("voices");
        tokio::fs::create_dir_all(&voices).await.map_err(io)?;
        let files: [(PathBuf, &[u8]); 7] = [
            (dir.join("qwen_server.py"), SIDECAR_PY.as_bytes()),
            (voices.join("catalog.json"), VOICES_CATALOG.as_bytes()),
            (voices.join("qwen-es-f.wav"), VOICE_QWEN_ES_F),
            (voices.join("qwen-es-m.wav"), VOICE_QWEN_ES_M),
            (voices.join("qwen-en-ryan.wav"), VOICE_QWEN_EN_RYAN),
            (voices.join("qwen-en-aiden.wav"), VOICE_QWEN_EN_AIDEN),
            (voices.join("qwen-en-serena.wav"), VOICE_QWEN_EN_SERENA),
        ];
        for (path, bytes) in files {
            if tokio::fs::read(&path).await.ok().as_deref() != Some(bytes) {
                tokio::fs::write(&path, bytes).await.map_err(io)?;
            }
        }
        Ok((dir.join("qwen_server.py"), voices))
    }

    /// Arranca el servicio si no corre. Devuelve el cliente listo.
    async fn ensure_running(&self) -> Result<Arc<HttpTts>, FerimentyError> {
        let mut guard = self.inner.running.lock().await;
        if let Some(r) = guard.as_mut() {
            match r.child.try_wait() {
                Ok(None) => return Ok(r.tts.clone()),
                _ => *guard = None, // terminó (inactividad o fallo): se vuelve a lanzar
            }
        }
        if !self.is_ready() {
            return Err(ext(
                "el modelo de voz no está descargado; descárgalo desde el selector de voz",
            ));
        }
        let c = self.cfg();
        let (script, builtin) = self.stage_sidecar().await?;
        tokio::fs::create_dir_all(&c.voices_dir).await.map_err(io)?;
        let (python, script) = match &c.launch_override {
            Some(o) => (o.python.clone(), o.script.clone()),
            None => (c.paths.venv_python(), script),
        };
        tokio::fs::create_dir_all(&c.paths.runtime_dir)
            .await
            .map_err(io)?;
        let log = std::fs::File::create(c.paths.runtime_dir.join("sidecar.log"))
            .map(Stdio::from)
            .unwrap_or_else(|_| Stdio::null());
        let mut cmd = Command::new(&python);
        cmd.arg("-I")
            .arg(&script)
            .args(["--port", "0"])
            .arg("--model-dir")
            .arg(c.paths.model_dir(&c.manifest))
            .args(["--model-label", &c.manifest.label])
            .args(["--model-version", &c.manifest.revision])
            .arg("--builtin-dir")
            .arg(&builtin)
            .arg("--voices-dir")
            .arg(&c.voices_dir)
            .args(["--default-voice", DEFAULT_QWEN_VOICE])
            .args(["--idle-seconds", &c.idle_seconds.to_string()])
            .args(["--parent-pid", &std::process::id().to_string()])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", std::env::var("HOME").unwrap_or_default())
            .env("TMPDIR", std::env::temp_dir())
            .env("HF_HUB_OFFLINE", "1")
            .env("TRANSFORMERS_OFFLINE", "1")
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(log)
            .kill_on_drop(true);
        let mut child = cmd
            .spawn()
            .map_err(|e| ext(format!("no se pudo iniciar el servicio de voz: {e}")))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| ext("sin salida del servicio"))?;
        let mut lines = BufReader::new(stdout).lines();
        let port = tokio::time::timeout(Duration::from_secs(120), async {
            while let Ok(Some(line)) = lines.next_line().await {
                if let Some(p) = line.strip_prefix("FERIMENTY_TTS_READY ") {
                    return p.trim().parse::<u16>().ok();
                }
            }
            None
        })
        .await
        .ok()
        .flatten()
        .ok_or_else(|| ext("el servicio de voz no respondió al arrancar (revisa sidecar.log)"))?;
        // Se sigue leyendo la salida para que el proceso no se bloquee por la tubería.
        tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
        let mut cfg = HttpTtsConfig::new(format!("http://127.0.0.1:{port}"));
        cfg.model_label = c.manifest.label.clone();
        cfg.timeout = Duration::from_secs(300);
        let tts = Arc::new(HttpTts::new(cfg)?);
        *guard = Some(Running {
            child,
            tts: tts.clone(),
        });
        Ok(tts)
    }

    /// Calienta el servicio: arranca el sidecar y sintetiza una frase corta que se descarta.
    /// Los errores se ignoran a propósito (es solo una optimización de la primera síntesis).
    pub async fn warm_up(&self) {
        let out_wav = self.cfg().paths.runtime_dir.join("warmup.wav");
        let _ = tokio::fs::create_dir_all(&self.cfg().paths.runtime_dir).await;
        let req = SpeechRequest {
            text: "Hola.".into(),
            voice: VoiceRef::Builtin(DEFAULT_QWEN_VOICE.into()),
            language: "es".into(),
            out_wav: out_wav.clone(),
        };
        let _ = self.synthesize(req, &CancelToken::default()).await;
        let _ = tokio::fs::remove_file(&out_wav).await;
    }

    async fn stop(&self) {
        let mut guard = self.inner.running.lock().await;
        if let Some(mut r) = guard.take() {
            let _ = r.child.kill().await;
        }
    }

    /// Acorta los silencios del WAV recién sintetizado y devuelve su duración nueva.
    async fn trim_silence(
        &self,
        path: &Path,
        text: &str,
        mut result: SpeechResult,
    ) -> Result<SpeechResult, FerimentyError> {
        let Some(limits) = self.cfg().silence else {
            return Ok(result);
        };
        let bytes = tokio::fs::read(path).await.map_err(io)?;
        if let Some(trimmed) = silence::trim(&bytes, text, limits) {
            result.duration_s = wav_info(&trimmed)?.0;
            write_atomic(path, &trimmed)?;
        }
        Ok(result)
    }

    fn fallback_for(&self, voice: &VoiceRef) -> Option<&Arc<dyn SpeechSynthesizer>> {
        let wants_qwen = match voice {
            VoiceRef::Builtin(id) => is_qwen_voice(id) || (id == "default" && self.is_ready()),
            VoiceRef::Sample(_) => true,
        };
        if wants_qwen {
            None
        } else {
            self.cfg().fallback.as_ref()
        }
    }
}

#[async_trait]
impl SpeechSynthesizer for QwenTts {
    async fn synthesize(
        &self,
        mut req: SpeechRequest,
        cancel: &CancelToken,
    ) -> Result<SpeechResult, FerimentyError> {
        if let Some(fb) = self.fallback_for(&req.voice) {
            return fb.synthesize(req, cancel).await;
        }
        let (spoken, out_wav) = (req.text.clone(), req.out_wav.clone());
        // El motor neuronal lee mal cifras, siglas y símbolos: se expanden a palabras. El texto
        // del beat y su hash no cambian.
        // El idioma lo manda el texto: un guion en inglés dentro de un proyecto marcado como español no debe
        // leerse con las reglas ni el acento del español (ni al revés).
        req.language =
            ferimenty_domain::logic::lang::effective(&req.language, &req.text).into_owned();
        match req
            .language
            .split(['-', '_'])
            .next()
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("es") => req.text = normalize_for_speech(&req.text),
            Some("en") => {
                req.text = ferimenty_domain::logic::tts_text_en::normalize_for_speech(&req.text)
            }
            _ => {}
        }
        // Voz propia: el sidecar la resuelve por id dentro del almacén de voces.
        if let VoiceRef::Builtin(id) = &req.voice
            && is_clone_id(id)
            && !self.voice_dir(id)?.join("sample.wav").is_file()
        {
            return Err(FerimentyError::NotFound(format!(
                "la voz {id} ya no existe (se olvidó); elige otra voz"
            )));
        }
        let tts = self.ensure_running().await?;
        let result = match tts.synthesize(req.clone(), cancel).await {
            // Si el servicio se cayó entre medias, se reintenta una vez con uno nuevo.
            Err(FerimentyError::External {
                retryable: true, ..
            }) => {
                self.stop().await;
                self.ensure_running().await?.synthesize(req, cancel).await
            }
            other => other,
        }?;
        self.trim_silence(&out_wav, &spoken, result).await
    }

    async fn list_voices(&self) -> Result<Vec<VoiceInfo>, FerimentyError> {
        let ready = self.is_ready();
        let mut out: Vec<VoiceInfo> = catalog()
            .into_iter()
            .map(|v| {
                let mut i = VoiceInfo::new(
                    v["id"].as_str().unwrap_or_default(),
                    v["nombre"].as_str().unwrap_or_default(),
                    v["idioma"].as_str().unwrap_or("es"),
                    "builtin",
                );
                i.genero = v["genero"].as_str().map(str::to_owned);
                i.calidad = Some("alta".into());
                i.requiere_modelo = !ready;
                i
            })
            .collect();
        out.extend(self.cloned());
        if let Some(fb) = &self.cfg().fallback {
            for mut v in fb.list_voices().await.unwrap_or_default() {
                v.calidad = Some("baja".into());
                out.push(v);
            }
        }
        Ok(out)
    }

    fn version(&self) -> String {
        // Estable aunque el modelo se descargue o no: no invalida el audio por eso.
        let fb = self
            .cfg()
            .fallback
            .as_ref()
            .map(|f| format!(" + {}", f.version()))
            .unwrap_or_default();
        format!(
            "{QWEN_ADAPTER_VERSION} ({}@{}){fb}",
            self.cfg().manifest.label,
            &self.cfg().manifest.revision[..7]
        )
    }

    fn supports_cloning(&self) -> bool {
        self.is_ready()
    }

    async fn clone_voice(&self, req: CloneVoiceRequest) -> Result<VoiceInfo, FerimentyError> {
        if !self.is_ready() {
            return Err(ext("el modelo de voz no está descargado"));
        }
        let dir = self.voice_dir(&req.id)?;
        let parent = &self.cfg().voices_dir;
        tokio::fs::create_dir_all(parent).await.map_err(io)?;
        let staging = tempfile::Builder::new()
            .prefix(".voz-")
            .tempdir_in(parent)
            .map_err(io)?;
        tokio::fs::copy(&req.sample_wav, staging.path().join("sample.wav"))
            .await
            .map_err(io)?;
        let meta = json!({
            "nombre": req.name, "idioma": req.language, "ref_text": req.ref_text,
            "duracion_seg": req.duration_s, "consentimiento": req.consent,
        });
        tokio::fs::write(
            staging.path().join("meta.json"),
            serde_json::to_vec_pretty(&meta).unwrap(),
        )
        .await
        .map_err(io)?;
        restrict(staging.path()).await?;
        if dir.exists() {
            if let Some(existing) = self.cloned().into_iter().find(|voice| voice.id == req.id) {
                return Ok(existing);
            }
            // Una subida antigua pudo dejar solo el WAV. El nuevo registro ya está completo.
            tokio::fs::remove_dir_all(&dir).await.map_err(io)?;
        }
        tokio::fs::rename(staging.path(), &dir).await.map_err(io)?;
        let mut v = VoiceInfo::new(req.id, req.name, req.language, "sample");
        v.calidad = Some("alta".into());
        Ok(v)
    }

    async fn delete_voice(&self, id: &str) -> Result<(), FerimentyError> {
        let dir = self.voice_dir(id)?;
        if !dir.is_dir() {
            return Err(FerimentyError::NotFound(format!("voz {id}")));
        }
        // El servicio puede tener la muestra en memoria: se detiene antes de borrar.
        self.stop().await;
        tokio::fs::remove_dir_all(&dir).await.map_err(io)
    }

    async fn unload(&self) -> Result<(), FerimentyError> {
        self.stop().await;
        if let Some(fb) = &self.cfg().fallback {
            fb.unload().await?;
        }
        Ok(())
    }

    async fn engine_status(&self) -> VoiceEngineStatus {
        let c = self.cfg();
        let total = c.manifest.total_bytes();
        let installing = self.inner.installing.load(Ordering::SeqCst);
        let (estado, hechos) = if installing {
            (
                "instalando",
                self.inner.done.load(Ordering::Relaxed).min(total),
            )
        } else if self.is_ready() {
            ("listo", total)
        } else if self.inner.shared.lock().unwrap().estado == "error" {
            ("error", 0)
        } else {
            ("no_instalado", 0)
        };
        let sh = self.inner.shared.lock().unwrap();
        VoiceEngineStatus {
            estado: estado.into(),
            motor: "Qwen3-TTS (local, MLX)".into(),
            modelo: c.manifest.label.clone(),
            fase: if installing {
                sh.fase.clone()
            } else {
                String::new()
            },
            bytes_hechos: hechos,
            bytes_total: total,
            archivo: if installing {
                sh.archivo.clone()
            } else {
                String::new()
            },
            mensaje: if estado == "error" {
                sh.mensaje.clone()
            } else {
                String::new()
            },
            clonacion: true,
        }
    }

    async fn install_engine(&self) -> Result<(), FerimentyError> {
        if self.is_ready() || self.inner.installing.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        self.inner.cancel.store(false, Ordering::SeqCst);
        self.inner.done.store(0, Ordering::Relaxed);
        {
            let mut sh = self.inner.shared.lock().unwrap();
            *sh = Shared {
                estado: "instalando".into(),
                fase: "Descargando los pesos del modelo".into(),
                ..Shared::default()
            };
        }
        let me = self.clone();
        tokio::spawn(async move {
            let inner = &me.inner;
            let c = &inner.cfg;
            let tracker = Tracker(inner);
            let r = async {
                installer::install_weights(
                    &c.paths,
                    &c.manifest,
                    c.download_base_url.as_deref(),
                    &tracker,
                    &inner.cancel,
                )
                .await?;
                if c.launch_override.is_none() && !installer::runtime_ready(&c.paths, &c.manifest) {
                    installer::install_runtime(&c.paths, &c.manifest, &tracker, &inner.cancel)
                        .await?;
                }
                Ok::<(), FerimentyError>(())
            }
            .await;
            let succeeded = r.is_ok();
            {
                let mut sh = inner.shared.lock().unwrap();
                match r {
                    Ok(()) => sh.estado = String::new(),
                    Err(FerimentyError::Cancelled) => {
                        sh.estado = String::new();
                        sh.mensaje = "descarga cancelada; lo descargado se conserva".into();
                    }
                    Err(e) => {
                        sh.estado = "error".into();
                        sh.mensaje = e.to_string();
                    }
                }
            }
            inner.installing.store(false, Ordering::SeqCst);
            // Con el motor listo se calienta el servicio para que la primera síntesis real no
            // pague la carga del modelo (si falla no pasa nada: la síntesis real lo reintenta).
            if succeeded && me.is_ready() {
                me.warm_up().await;
            }
        });
        Ok(())
    }

    async fn cancel_install(&self) {
        self.inner.cancel.store(true, Ordering::SeqCst);
    }

    async fn remove_engine(&self) -> Result<(), FerimentyError> {
        self.stop().await;
        let c = self.cfg();
        let _ = tokio::fs::remove_dir_all(c.paths.model_dir(&c.manifest)).await;
        let _ = tokio::fs::remove_dir_all(&c.paths.runtime_dir).await;
        Ok(())
    }
}

/// Permisos solo del dueño en la carpeta de la voz (muestra y registro).
async fn restrict(dir: &Path) -> Result<(), FerimentyError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
            .await
            .map_err(io)?;
        for f in ["sample.wav", "meta.json"] {
            tokio::fs::set_permissions(dir.join(f), std::fs::Permissions::from_mode(0o600))
                .await
                .map_err(io)?;
        }
    }
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}
