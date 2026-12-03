use ferimenty_ports::LlmRole;
use std::{num::NonZeroU32, time::Duration};

pub const MODEL_INSTRUCT: &str = "qwen3:4b-instruct-2507-q4_K_M";
pub const MODEL_THINKING: &str = "qwen3:4b-thinking-2507-q4_K_M";

/// Perfil de modelo (docs/14 §6.1): permite añadir otro modelo sin tocar contratos.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelProfile {
    pub id: &'static str,
    pub model: &'static str,
    pub thinking: bool,
    pub license: &'static str,
}

impl ModelProfile {
    /// Modo rápido (por defecto): sin razonamiento.
    pub const FAST: ModelProfile = ModelProfile {
        id: "fast",
        model: MODEL_INSTRUCT,
        thinking: false,
        license: "Apache-2.0",
    };
    /// Modo thinking: razonamiento acotado (solo guion y crítico).
    pub const THINKING: ModelProfile = ModelProfile {
        id: "thinking",
        model: MODEL_THINKING,
        thinking: true,
        license: "Apache-2.0",
    };
}

/// Configuración del cliente (refleja `[llm]` de docs/14 §3.10).
#[derive(Clone, Debug)]
pub struct OllamaConfig {
    pub base_url: String,
    pub writer_model: String,
    pub planner_model: String,
    pub scene_model: String,
    pub illustration_model: Option<String>,
    /// Modelo de razonamiento; `None` desactiva `Thinking::Budget` (se ignora la petición).
    pub thinking_model: Option<String>,
    pub num_ctx: u32,
    /// Alternativas optativas por rol al contexto y al máximo de respuesta de la solicitud.
    pub role_limits: Vec<(LlmRole, RequestLimits)>,
    /// Tope superior de tokens de razonamiento.
    pub thinking_budget_tokens: u32,
    /// `"5m"` dentro de una etapa, `"0"` para descargar tras cada llamada.
    pub keep_alive: String,
    pub top_p: f32,
    /// Silencio máximo permitido entre fragmentos (incluye la carga del modelo).
    pub idle_timeout: Duration,
    /// Plazo de solicitud y confirmación de descarga, independientemente de generación.
    pub unload_timeout: Duration,
    pub license: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RequestLimits {
    pub num_ctx: Option<NonZeroU32>,
    pub max_output_tokens: Option<NonZeroU32>,
}

impl Default for OllamaConfig {
    fn default() -> Self {
        Self::fast()
    }
}

impl OllamaConfig {
    /// Modo rápido: el instruct para los cinco roles, sin thinking.
    pub fn fast() -> Self {
        let p = ModelProfile::FAST;
        Self {
            base_url: "http://127.0.0.1:11434".into(),
            writer_model: p.model.into(),
            planner_model: p.model.into(),
            scene_model: p.model.into(),
            illustration_model: None,
            thinking_model: None,
            num_ctx: 8192,
            role_limits: Vec::new(),
            thinking_budget_tokens: 2048,
            keep_alive: "5m".into(),
            top_p: 0.9,
            idle_timeout: Duration::from_secs(300),
            unload_timeout: Duration::from_secs(5),
            license: p.license.into(),
        }
    }

    /// Modo thinking: añade el modelo de razonamiento (el instruct sigue sirviendo a los demás).
    pub fn with_thinking(mut self) -> Self {
        self.thinking_model = Some(ModelProfile::THINKING.model.into());
        self
    }

    pub(crate) fn request_limits(&self, role: LlmRole, requested_output: u32) -> (u32, u32) {
        // El director de escena comparte modelo y contexto con el autor: otro `num_ctx` obligaría a
        // recargar el modelo entre las dos etapas. Su tope de salida es el pedido por el caso de uso.
        let key = match role {
            LlmRole::SceneDirector => LlmRole::SceneAuthor,
            other => other,
        };
        let limits = self
            .role_limits
            .iter()
            .find_map(|(k, limits)| (*k == key).then_some(*limits))
            .unwrap_or_default();
        let output_cap = (role != LlmRole::SceneDirector)
            .then_some(limits.max_output_tokens)
            .flatten();
        (
            limits.num_ctx.map_or(self.num_ctx, NonZeroU32::get),
            output_cap.map_or(requested_output, |cap| requested_output.min(cap.get())),
        )
    }
}

// En modo automático solo se usa un destino loopback. La URL explícita se conserva para
// instalaciones administradas y perfiles históricos con servicios en una red Docker.
pub(crate) fn resolve_base_url(
    configured: &str,
    ollama_host: impl FnOnce() -> Option<String>,
) -> Result<String, ferimenty_domain::FerimentyError> {
    let auto = configured == "auto";
    let value = if auto {
        ollama_host()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "127.0.0.1:11434".into())
    } else {
        configured.into()
    };
    let value = value.trim();
    let url = if auto && !value.contains("://") {
        format!("http://{value}")
    } else {
        value.to_owned()
    };
    let invalid = || {
        ferimenty_domain::FerimentyError::Internal(
            "URL de Ollama inválida. En modo auto OLLAMA_HOST debe indicar un puerto de localhost."
                .into(),
        )
    };
    let mut parsed = reqwest::Url::parse(&url).map_err(|_| invalid())?;
    let host = parsed.host_str().ok_or_else(invalid)?;
    let loopback = host == "localhost"
        || host
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
    if !matches!(parsed.scheme(), "http" | "https")
        || (auto && (!loopback || parsed.path() != "/"))
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(invalid());
    }
    // Las direcciones sin esquema usan el puerto de Ollama si el usuario lo omitió.
    if auto && !value.contains("://") && parsed.port().is_none() {
        let without_ipv6 = value
            .strip_prefix('[')
            .and_then(|rest| rest.split_once(']'))
            .map_or(value, |(_, suffix)| suffix);
        if !without_ipv6.contains(':') {
            parsed.set_port(Some(11434)).map_err(|_| invalid())?;
        }
    }
    Ok(parsed.as_str().trim_end_matches('/').to_owned())
}

#[cfg(test)]
mod url_tests {
    use super::resolve_base_url;

    #[test]
    fn auto_resolves_the_configured_loopback_port() {
        for (env, expected) in [
            (None, "http://127.0.0.1:11434"),
            (Some("localhost"), "http://localhost:11434"),
            (Some("127.0.0.1:11520"), "http://127.0.0.1:11520"),
            (Some("[::1]:11520"), "http://[::1]:11520"),
            (Some("https://localhost:8443"), "https://localhost:8443"),
        ] {
            assert_eq!(
                resolve_base_url("auto", || env.map(str::to_owned)).unwrap(),
                expected
            );
        }
        for env in [
            "0.0.0.0:11434",
            "https://example.com",
            "localhost:11434/prefix",
            "http://user@localhost:11434",
        ] {
            assert!(resolve_base_url("auto", || Some(env.into())).is_err());
        }
        assert_eq!(
            resolve_base_url("http://127.0.0.1:13200", || panic!(
                "debe prevalecer la configuración explícita"
            ))
            .unwrap(),
            "http://127.0.0.1:13200"
        );
    }
}
