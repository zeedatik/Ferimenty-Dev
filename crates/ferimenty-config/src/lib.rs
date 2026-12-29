//! Configuración tipada y perfiles (docs/14 §3.10). Mínimo de N0: estructuras TOML + validación.
//! Las variables `FERIMENTY_*` y la carga de perfiles por nombre se amplían en N5/N8 (slice A).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(thiserror::Error, Debug)]
pub enum ConfigError {
    #[error("no se pudo leer {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("TOML inválido: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("configuración inválida: {0}")]
    Invalid(String),
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub data: DataConfig,
    pub llm: LlmConfig,
    pub tts: TtsConfig,
    pub align: AlignConfig,
    pub capture: CaptureConfig,
    pub assembler: AssemblerConfig,
    #[serde(default)]
    pub resources: ResourcesConfig,
    #[serde(default)]
    pub mcp: McpConfig,
    /// Cuenta y licencia de Ferimenty Cloud (opcional: la app funciona sin ellas).
    #[serde(default)]
    pub cloud: CloudConfig,
    /// Carpeta del usuario donde la app deja copia de cada video terminado.
    #[serde(default)]
    pub delivery: DeliveryConfig,
}

/// `[delivery]`: dónde deja la app una copia de los videos terminados, para que la persona no tenga que
/// buscarlos en la carpeta interna de datos (`Library`, oculta en el Finder). Sin `dir` no copia nada.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default, deny_unknown_fields)]
pub struct DeliveryConfig {
    /// Ruta de la carpeta. `{documents}` se sustituye por la carpeta Documentos de cada usuario
    /// (`/Users/ana/Documents`, `C:\Users\ana\Documents`), p. ej. `{documents}/Ferimenty`.
    /// También `FERIMENTY_DELIVERY_DIR` (`off` la desactiva).
    pub dir: Option<String>,
}

/// `[cloud]`: dónde está Ferimenty Cloud y con qué llaves se verifican sus respuestas firmadas.
/// Todo es opcional; sin llaves de confianza la app trabaja «sin conexión con tu cuenta».
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default, deny_unknown_fields)]
pub struct CloudConfig {
    /// Origen de Cloud (`https://…`; `http://` solo hacia loopback). Por omisión `https://ferimenty.com`.
    /// También `FERIMENTY_CLOUD_ORIGIN`.
    pub origin: Option<String>,
    /// Interruptor de desarrollo: `false` apaga la cuenta (sin red y sin límites). También `FERIMENTY_CLOUD=off`.
    pub enabled: Option<bool>,
    /// Clave pública raíz Ed25519 (64 caracteres hex). También `FERIMENTY_CLOUD_ROOT_KEY`.
    pub root_key: Option<String>,
    /// Archivo con el conjunto de claves de servicio FKS1 (`FKS1.root.…`). También `FERIMENTY_CLOUD_KEYSET_FILE`.
    pub keyset_file: Option<PathBuf>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct ServerConfig {
    pub bind: String,
    /// Permite servir la API web en la red privada de un contenedor.
    #[serde(default)]
    pub container_network: bool,
}
impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind: "127.0.0.1:8787".into(),
            container_network: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct DataConfig {
    pub dir: PathBuf,
}
impl Default for DataConfig {
    fn default() -> Self {
        Self {
            dir: "./data".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct LlmConfig {
    /// "fake" | "ollama" | "openai" (cualquier servidor con la API `/v1/chat/completions`)
    pub adapter: String,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub writer_model: Option<String>,
    #[serde(default)]
    pub planner_model: Option<String>,
    #[serde(default)]
    pub scene_model: Option<String>,
    /// Modelo opcional del dibujante. Por defecto usa scene_model.
    #[serde(default)]
    pub illustration_model: Option<String>,
    #[serde(default)]
    pub thinking_model: Option<String>,
    #[serde(default)]
    pub num_ctx: Option<u32>,
    #[serde(default)]
    pub role_limits: LlmRoleLimits,
    #[serde(default)]
    pub thinking_budget_tokens: Option<u32>,
    #[serde(default)]
    pub keep_alive: Option<String>,
    /// Solo `openai`: NOMBRE de la variable de entorno con la clave de la API. La clave nunca va en el perfil.
    #[serde(default)]
    pub api_key_env: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(default, deny_unknown_fields)]
pub struct LlmRoleLimits {
    pub script_writer: LlmRequestLimits,
    pub critic: LlmRequestLimits,
    pub segmenter: LlmRequestLimits,
    pub scene_author: LlmRequestLimits,
    pub scene_fixer: LlmRequestLimits,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(default, deny_unknown_fields)]
pub struct LlmRequestLimits {
    pub num_ctx: Option<std::num::NonZeroU32>,
    pub max_output_tokens: Option<std::num::NonZeroU32>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct TtsConfig {
    /// "fake" | "say" | "http" | "qwen" (Qwen3-TTS local, contrato v14)
    pub adapter: String,
    #[serde(default)]
    pub voice: Option<String>,
    /// Solo `http`: URL del sidecar, p. ej. `http://127.0.0.1:8765`.
    #[serde(default)]
    pub base_url: Option<String>,
    /// Solo `qwen`: motor de respaldo mientras el modelo no esté descargado ("say").
    #[serde(default)]
    pub fallback: Option<String>,
    /// Solo `qwen`: segundos de inactividad tras los que el servicio libera la memoria.
    #[serde(default)]
    pub idle_seconds: Option<u32>,
    /// Solo `qwen`: recortar los silencios de la voz sintetizada (sí por defecto).
    #[serde(default)]
    pub trim_silence: Option<bool>,
    /// Solo `qwen`: pausa interna máxima en milisegundos (300 por defecto).
    #[serde(default)]
    pub max_pause_ms: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct AlignConfig {
    /// "proportional"
    pub adapter: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct CaptureConfig {
    /// "fake" | "chromium"
    pub adapter: String,
    #[serde(default)]
    pub binary: Option<String>,
    #[serde(default)]
    pub extra_args: Vec<String>,
    /// Motor 3D externo: "auto" (junto al ejecutable; valor por omisión), "off" o ruta absoluta.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_3d: Option<String>,
    /// Fotogramas del motor 3D: "auto" (RGB por tubería si el motor lo admite) o "jpeg".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frames_3d: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct AssemblerConfig {
    /// "fake" | "ffmpeg"
    pub adapter: String,
    #[serde(default)]
    pub binary: Option<String>,
    #[serde(default)]
    pub brand_watermark: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct ResourcesConfig {
    pub heavy_slots: u32,
    /// Archivo de turno compartido. "auto" usa una ruta de la cuenta local.
    #[serde(default)]
    pub host_lock: Option<PathBuf>,
}
impl Default for ResourcesConfig {
    fn default() -> Self {
        Self {
            heavy_slots: 1,
            host_lock: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct McpConfig {
    pub stdio: bool,
    pub http: bool,
}
impl Default for McpConfig {
    fn default() -> Self {
        Self {
            stdio: true,
            http: false,
        }
    }
}

/// Modelo único de un servidor `openai`: no hay roles de modelo como en Ollama.
/// `https://…` siempre; `http://` solo hacia loopback (esta misma máquina).
pub fn is_secure_url(url: &str) -> bool {
    let url = url.trim();
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let host = rest.split(['/', '?']).next().unwrap_or("");
    let host = if let Some(v6) = host.strip_prefix('[') {
        v6.split(']').next().unwrap_or("")
    } else {
        host.split(':').next().unwrap_or("")
    };
    host == "localhost"
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

pub fn openai_model(llm: &LlmConfig) -> Option<&str> {
    [&llm.scene_model, &llm.writer_model, &llm.planner_model]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .find(|m| !m.trim().is_empty())
}

impl Config {
    pub fn from_toml_str(s: &str) -> Result<Self, ConfigError> {
        let cfg: Config = toml::from_str(s)?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn from_file(path: &Path) -> Result<Self, ConfigError> {
        let s = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_toml_str(&s)
    }

    /// *Fail fast*: valores que ningún adaptador sabría interpretar.
    pub fn validate(&self) -> Result<(), ConfigError> {
        fn one_of(sec: &str, v: &str, ok: &[&str]) -> Result<(), ConfigError> {
            if ok.contains(&v) {
                Ok(())
            } else {
                Err(ConfigError::Invalid(format!(
                    "[{sec}] adapter \"{v}\" no es uno de {ok:?}"
                )))
            }
        }
        one_of("llm", &self.llm.adapter, &["fake", "ollama", "openai"])?;
        one_of("tts", &self.tts.adapter, &["fake", "say", "http", "qwen"])?;
        one_of("align", &self.align.adapter, &["proportional"])?;
        one_of("capture", &self.capture.adapter, &["fake", "chromium"])?;
        one_of("assembler", &self.assembler.adapter, &["fake", "ffmpeg"])?;
        if let Some(v) = self.capture.frames_3d.as_deref()
            && !["auto", "jpeg"].contains(&v)
        {
            return Err(ConfigError::Invalid(format!(
                "[capture] frames_3d \"{v}\" no es \"auto\" ni \"jpeg\""
            )));
        }
        if self.resources.heavy_slots == 0 {
            return Err(ConfigError::Invalid(
                "[resources] heavy_slots debe ser >= 1".into(),
            ));
        }
        if self.llm.adapter == "ollama" && self.llm.base_url.is_none() {
            return Err(ConfigError::Invalid("[llm] ollama exige base_url".into()));
        }
        if self.llm.adapter == "openai" {
            if self.llm.base_url.is_none() {
                return Err(ConfigError::Invalid("[llm] openai exige base_url".into()));
            }
            if openai_model(&self.llm).is_none() {
                return Err(ConfigError::Invalid(
                    "[llm] openai exige un modelo (scene_model, writer_model o planner_model)"
                        .into(),
                ));
            }
        }
        if self.tts.adapter == "http" && self.tts.base_url.is_none() {
            return Err(ConfigError::Invalid("[tts] http exige base_url".into()));
        }
        // Entrega segura siempre: fuera de loopback solo se admite https.
        for (section, url) in [
            ("llm", self.llm.base_url.as_deref()),
            ("tts", self.tts.base_url.as_deref()),
        ] {
            if let Some(url) = url
                && url != "auto"
                && !is_secure_url(url)
            {
                return Err(ConfigError::Invalid(format!(
                    "[{section}] base_url debe usar https:// (http solo en loopback)"
                )));
            }
        }
        if let Some(origin) = self.cloud.origin.as_deref()
            && !is_secure_url(origin)
        {
            return Err(ConfigError::Invalid(
                "[cloud] origin debe usar https:// (http solo en loopback)".into(),
            ));
        }
        if let Some(key) = self.cloud.root_key.as_deref()
            && !(key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(ConfigError::Invalid(
                "[cloud] root_key debe ser una clave pública Ed25519 en 64 caracteres hex".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAKE: &str = include_str!("../../../deploy/profiles/fake.toml");
    const DEV_MAC: &str = include_str!("../../../deploy/profiles/dev-mac.toml");

    #[test]
    fn frames_3d_only_accepts_auto_or_jpeg() {
        let mut c = Config::from_toml_str(FAKE).unwrap();
        for (value, ok) in [("auto", true), ("jpeg", true), ("rgb", false)] {
            c.capture.frames_3d = Some(value.into());
            assert_eq!(c.validate().is_ok(), ok, "{value}");
        }
    }

    #[test]
    fn fake_profile_parses() {
        let c = Config::from_toml_str(FAKE).unwrap();
        assert_eq!(c.server.bind, "127.0.0.1:8787");
        assert_eq!(c.llm.adapter, "fake");
        assert_eq!(c.align.adapter, "proportional");
        assert_eq!(c.resources.heavy_slots, 1);
    }

    #[test]
    fn dev_mac_profile_parses() {
        let c = Config::from_toml_str(DEV_MAC).unwrap();
        assert_eq!(
            c.llm.writer_model.as_deref(),
            Some("qwen3:4b-instruct-2507-q4_K_M")
        );
        assert_eq!(c.llm.num_ctx, Some(8192));
        assert_eq!(c.llm.keep_alive.as_deref(), Some("5m"));
        assert_eq!(c.tts.adapter, "qwen");
        assert_eq!(c.tts.fallback.as_deref(), Some("say"));
        assert_eq!(c.tts.voice.as_deref(), Some("default"));
        assert!(c.mcp.stdio && !c.mcp.http);
    }

    #[test]
    fn profile_accepts_nonzero_role_limits() {
        let text = format!(
            "{DEV_MAC}\n[llm.role_limits.scene_author]\nnum_ctx = 4096\nmax_output_tokens = 192"
        );
        let config = Config::from_toml_str(&text).unwrap();
        assert_eq!(
            config.llm.role_limits.scene_author.num_ctx.unwrap().get(),
            4096
        );
        assert_eq!(
            config
                .llm
                .role_limits
                .scene_author
                .max_output_tokens
                .unwrap()
                .get(),
            192
        );
        assert_eq!(
            config.llm.role_limits.segmenter,
            LlmRequestLimits::default()
        );
        assert!(Config::from_toml_str(&text.replace("4096", "0")).is_err());
        assert!(Config::from_toml_str(&text.replace("scene_author", "unknown_role")).is_err());
    }

    #[test]
    fn roundtrip_toml() {
        for src in [FAKE, DEV_MAC] {
            let c = Config::from_toml_str(src).unwrap();
            let s = toml::to_string(&c).unwrap();
            assert_eq!(Config::from_toml_str(&s).unwrap(), c);
        }
    }

    #[test]
    fn remote_urls_must_be_https() {
        for ok in [
            "https://api.ejemplo.com",
            "http://127.0.0.1:1234",
            "http://localhost:8765",
            "http://[::1]:1/v1",
        ] {
            assert!(is_secure_url(ok), "{ok}");
        }
        for bad in [
            "http://10.0.0.5:1234",
            "http://ejemplo.com",
            "http://127.0.0.1.evil.com",
            "ftp://x",
            "ejemplo.com",
        ] {
            assert!(!is_secure_url(bad), "{bad}");
        }
        let mut c = Config::from_toml_str(DEV_MAC).unwrap();
        c.tts.adapter = "http".into();
        c.tts.base_url = Some("http://10.0.0.5:8765".into());
        assert!(c.validate().is_err());
        c.tts.base_url = Some("https://10.0.0.5:8765".into());
        assert!(c.validate().is_ok());
    }

    #[test]
    fn openai_adapter_needs_a_url_and_a_model_and_never_a_key_in_the_profile() {
        for toml in [
            "[llm]\nadapter=\"openai\"\nscene_model=\"m\"",
            "[llm]\nadapter=\"openai\"\nbase_url=\"http://127.0.0.1:1234\"",
        ] {
            let mut c = Config::from_toml_str(DEV_MAC).unwrap();
            let parsed: toml::Value = toml::from_str(toml).unwrap();
            c.llm = parsed["llm"].clone().try_into().unwrap();
            assert!(c.validate().is_err(), "{toml}");
        }
        let mut c = Config::from_toml_str(DEV_MAC).unwrap();
        c.llm.adapter = "openai".into();
        c.llm.base_url = Some("http://127.0.0.1:1234".into());
        c.llm.scene_model = Some("modelo".into());
        c.llm.api_key_env = Some("MI_CLAVE".into());
        assert!(c.validate().is_ok());
        assert_eq!(openai_model(&c.llm), Some("modelo"));
        // Un campo `api_key` en el perfil no existe: el archivo lo rechazaría.
        assert!(toml::from_str::<LlmConfig>("adapter=\"openai\"\napi_key=\"secreto\"").is_err());
    }

    #[test]
    fn cloud_section_is_optional_and_validated() {
        let c = Config::from_toml_str(DEV_MAC).unwrap();
        assert_eq!(c.cloud, CloudConfig::default());
        let mut c = c;
        c.cloud.origin = Some("https://ferimenty.com".into());
        c.cloud.root_key = Some("ab".repeat(32));
        assert!(c.validate().is_ok());
        c.cloud.origin = Some("http://ferimenty.com".into());
        assert!(c.validate().is_err());
        c.cloud.origin = Some("http://127.0.0.1:8787".into());
        assert!(c.validate().is_ok());
        c.cloud.root_key = Some("corta".into());
        assert!(c.validate().is_err());
        assert!(toml::from_str::<CloudConfig>("origin=\"https://x.test\"\ntoken=\"1\"").is_err());
    }

    #[test]
    fn fail_fast() {
        let bad = FAKE.replace("adapter = \"fake\"\n\n[tts]", "adapter = \"nope\"\n\n[tts]");
        assert!(Config::from_toml_str(&bad).is_err());
        assert!(Config::from_toml_str("[llm]\nadapter=\"fake\"").is_err());
    }
}
