use std::time::Duration;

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
    /// Modelo de razonamiento; `None` desactiva `Thinking::Budget` (se ignora la petición).
    pub thinking_model: Option<String>,
    pub num_ctx: u32,
    /// Tope superior de tokens de razonamiento.
    pub thinking_budget_tokens: u32,
    /// `"5m"` dentro de una etapa, `"0"` para descargar tras cada llamada.
    pub keep_alive: String,
    pub top_p: f32,
    /// Silencio máximo permitido entre fragmentos (incluye la carga del modelo).
    pub idle_timeout: Duration,
    pub license: String,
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
            thinking_model: None,
            num_ctx: 8192,
            thinking_budget_tokens: 2048,
            keep_alive: "5m".into(),
            top_p: 0.9,
            idle_timeout: Duration::from_secs(300),
            license: p.license.into(),
        }
    }

    /// Modo thinking: añade el modelo de razonamiento (el instruct sigue sirviendo a los demás).
    pub fn with_thinking(mut self) -> Self {
        self.thinking_model = Some(ModelProfile::THINKING.model.into());
        self
    }
}
