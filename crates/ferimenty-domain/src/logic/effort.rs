//! Política de esfuerzo del guion (contrato v8): rondas, umbral, razonamiento, profundidad de la
//! memoria y presupuesto de tiempo por esfuerzo. Es política del producto (código), no del perfil;
//! el perfil solo aporta el tope de razonamiento del modo medio (`thinking_budget_tokens`).

use crate::model::{MemoryDepth, ProjectSettings, ScriptEffort};

/// Razonamiento de una llamada.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThinkingPlan {
    /// Sin razonamiento (modelo instruct).
    Off,
    /// El tope del perfil (`thinking_budget_tokens`).
    Profile,
    /// Un tope fijo de la política.
    Fixed(u32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct EffortPolicy {
    pub effort: ScriptEffort,
    /// Rondas máximas del crítico (`max_iteraciones_guion`).
    pub max_rounds: u32,
    /// Umbral inicial de aprobación (rúbrica nueva; provisional).
    pub threshold: f32,
    pub writer_thinking: ThinkingPlan,
    pub critic_thinking: ThinkingPlan,
    pub memory_depth: MemoryDepth,
    /// Salida máxima del extractor de memoria.
    pub extractor_max_tokens: u32,
    /// Tope del JSON de la memoria serializada (caracteres).
    pub memory_max_chars: usize,
    /// Presupuesto de tiempo suave de la etapa del guion (segundos).
    pub time_budget_s: u64,
    /// Un aviso de gancho también provoca reescritura.
    pub hook_warning_rewrites: bool,
    /// Nombre del asset del prompt del escritor.
    pub writer_prompt: &'static str,
}

impl EffortPolicy {
    pub const fn for_effort(effort: ScriptEffort) -> Self {
        match effort {
            ScriptEffort::Low => Self {
                effort,
                max_rounds: 2,
                threshold: 7.0,
                writer_thinking: ThinkingPlan::Off,
                critic_thinking: ThinkingPlan::Off,
                memory_depth: MemoryDepth::Basica,
                extractor_max_tokens: 800,
                memory_max_chars: 2000,
                time_budget_s: 5 * 60,
                hook_warning_rewrites: false,
                writer_prompt: "escritor_bajo",
            },
            ScriptEffort::Medium => Self {
                effort,
                max_rounds: 3,
                threshold: 7.5,
                writer_thinking: ThinkingPlan::Profile,
                critic_thinking: ThinkingPlan::Off,
                memory_depth: MemoryDepth::Estandar,
                extractor_max_tokens: 1400,
                memory_max_chars: 4000,
                time_budget_s: 15 * 60,
                hook_warning_rewrites: false,
                writer_prompt: "escritor_medio",
            },
            ScriptEffort::High => Self {
                effort,
                max_rounds: 4,
                threshold: 8.0,
                writer_thinking: ThinkingPlan::Fixed(HIGH_WRITER_THINKING_TOKENS),
                critic_thinking: ThinkingPlan::Fixed(HIGH_CRITIC_THINKING_TOKENS),
                memory_depth: MemoryDepth::Profunda,
                extractor_max_tokens: 2000,
                memory_max_chars: 6000,
                time_budget_s: 30 * 60,
                hook_warning_rewrites: true,
                writer_prompt: "escritor_alto",
            },
        }
    }

    pub fn for_settings(settings: &ProjectSettings) -> Self {
        Self::for_effort(settings.effective_effort())
    }

    /// ¿Alguna llamada usa el modelo de razonamiento?
    pub fn needs_thinking_model(&self) -> bool {
        self.writer_thinking != ThinkingPlan::Off || self.critic_thinking != ThinkingPlan::Off
    }
}

/// Tope de razonamiento del escritor del modo alto.
pub const HIGH_WRITER_THINKING_TOKENS: u32 = 4096;
/// Tope de razonamiento del crítico del modo alto.
pub const HIGH_CRITIC_THINKING_TOKENS: u32 = 1024;

/// Ajustes iniciales de un proyecto nuevo: si el cliente fija `esfuerzo` y deja el umbral y las
/// rondas en los valores heredados (8,0 y 5), se rellenan con la política del esfuerzo. Los valores
/// explícitos del cliente prevalecen. Devuelve `true` si ignoró un `modo_guion` incompatible.
pub fn apply_policy_on_create(settings: &mut ProjectSettings) -> bool {
    let ignored = settings.sync_legacy_mode();
    if let Some(effort) = settings.esfuerzo {
        let policy = EffortPolicy::for_effort(effort);
        if (settings.umbral_aprobacion_guion - LEGACY_THRESHOLD).abs() < f32::EPSILON {
            settings.umbral_aprobacion_guion = policy.threshold;
        }
        if settings.max_iteraciones_guion == LEGACY_ROUNDS {
            settings.max_iteraciones_guion = policy.max_rounds;
        }
    }
    ignored
}

const LEGACY_THRESHOLD: f32 = 8.0;
const LEGACY_ROUNDS: u32 = 5;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ScriptMode;

    #[test]
    fn policy_table_matches_the_design() {
        let low = EffortPolicy::for_effort(ScriptEffort::Low);
        assert_eq!((low.max_rounds, low.threshold), (2, 7.0));
        assert_eq!(low.writer_thinking, ThinkingPlan::Off);
        assert_eq!(low.critic_thinking, ThinkingPlan::Off);
        assert_eq!(low.memory_depth, MemoryDepth::Basica);
        assert!(!low.needs_thinking_model());

        let medium = EffortPolicy::for_effort(ScriptEffort::Medium);
        assert_eq!((medium.max_rounds, medium.threshold), (3, 7.5));
        assert_eq!(medium.writer_thinking, ThinkingPlan::Profile);
        assert_eq!(medium.critic_thinking, ThinkingPlan::Off);
        assert!(medium.needs_thinking_model());

        let high = EffortPolicy::for_effort(ScriptEffort::High);
        assert_eq!((high.max_rounds, high.threshold), (4, 8.0));
        assert_eq!(high.writer_thinking, ThinkingPlan::Fixed(4096));
        assert_eq!(high.critic_thinking, ThinkingPlan::Fixed(1024));
        assert_eq!(high.memory_depth, MemoryDepth::Profunda);
        assert!(high.hook_warning_rewrites && !medium.hook_warning_rewrites);
        assert_eq!(
            [low, medium, high].map(|p| p.time_budget_s),
            [300, 900, 1800]
        );
    }

    #[test]
    fn legacy_projects_derive_the_effort_from_the_mode() {
        let mut settings = ProjectSettings {
            esfuerzo: None,
            ..ProjectSettings::default()
        };
        assert_eq!(settings.effective_effort(), ScriptEffort::Low);
        settings.modo_guion = ScriptMode::Thinking;
        assert_eq!(settings.effective_effort(), ScriptEffort::Medium);
        settings.esfuerzo = Some(ScriptEffort::High);
        assert_eq!(settings.effective_effort(), ScriptEffort::High);
    }

    #[test]
    fn new_projects_default_to_low() {
        assert_eq!(
            ProjectSettings::default().effective_effort(),
            ScriptEffort::Low
        );
    }

    #[test]
    fn creating_with_an_effort_fills_rounds_and_keeps_explicit_values() {
        let mut settings = ProjectSettings {
            esfuerzo: Some(ScriptEffort::High),
            ..ProjectSettings::default()
        };
        assert!(apply_policy_on_create(&mut settings));
        assert_eq!(settings.modo_guion, ScriptMode::Thinking);
        assert_eq!(settings.max_iteraciones_guion, 4);
        assert!((settings.umbral_aprobacion_guion - 8.0).abs() < 1e-6);

        let mut explicit = ProjectSettings {
            esfuerzo: Some(ScriptEffort::Low),
            max_iteraciones_guion: 3,
            umbral_aprobacion_guion: 6.0,
            ..ProjectSettings::default()
        };
        assert!(!apply_policy_on_create(&mut explicit));
        assert_eq!(explicit.max_iteraciones_guion, 3);
        assert!((explicit.umbral_aprobacion_guion - 6.0).abs() < 1e-6);

        let mut low = ProjectSettings::default();
        apply_policy_on_create(&mut low);
        assert_eq!(low.max_iteraciones_guion, 2);
        assert!((low.umbral_aprobacion_guion - 7.0).abs() < 1e-6);
    }

    #[test]
    fn a_legacy_project_without_effort_is_left_untouched() {
        let mut settings = ProjectSettings {
            esfuerzo: None,
            modo_guion: ScriptMode::Thinking,
            ..ProjectSettings::default()
        };
        assert!(!apply_policy_on_create(&mut settings));
        assert_eq!(settings.max_iteraciones_guion, 5);
        assert_eq!(settings.esfuerzo, None);
    }
}
