//! Modos de IA y vínculo con una IA externa (plan de modos de IA y conexiones).
//!
//! Contrato **aditivo**: `ProjectSettings.ia` no se serializa mientras valga su valor por defecto, de modo
//! que los proyectos anteriores se leen y se guardan igual, y el hash de entrada de las imágenes no cambia.

use super::ValidationIssue;
use serde::{Deserialize, Serialize};

/// Cómo se reparte el trabajo entre la IA local y una IA externa vinculada.
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum AiMode {
    /// Todo con la IA local desde el inicio; al final, solo las escenas marcadas pasan a la IA externa
    /// para mejorarlas (si hay una vinculada). Es el valor por defecto: no exige nada externo.
    #[default]
    Hibrido,
    /// La IA local hace todo el flujo y la IA externa **solo ilustra**: devuelve HTML o SVG que la app
    /// sanea y renderiza. Ahorra uso de la IA de pago.
    Optimizado,
    /// La IA externa escribe y critica el guion y hace las imágenes.
    Detallado,
}

/// Vía por la que se usa la IA externa.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum ExternalRoute {
    /// El cliente (Claude Desktop, Claude Code, Codex CLI…) usa el servidor MCP de Ferimenty.
    Mcp,
    /// Ferimenty lanza el cliente de la persona en modo no interactivo. Opción avanzada: la conformidad
    /// con los términos de su suscripción es responsabilidad del usuario.
    Cli,
    /// Clave de API de un proveedor.
    Api,
}

/// Por qué una escena está marcada para mejorarse con la IA externa.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum MarkReason {
    /// Marcador honesto: el sujeto no se pudo dibujar.
    Placeholder,
    /// El sujeto principal no está dibujado.
    SubjectMissing,
    /// Repite uno de los planos anteriores.
    Repeats,
    /// Cobertura baja de lo que dice la narración.
    LowCoverage,
    /// La persona la marcó a mano.
    Manual,
}

/// Una escena marcada para mejorar. Las marcas automáticas las propone la app y la persona puede
/// quitarlas o añadir otras a mano.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct SceneMark {
    pub beat_id: String,
    pub reason: MarkReason,
    /// `true` si la propuso la app; `false` si la marcó la persona.
    pub auto: bool,
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct AiSettings {
    #[serde(default)]
    pub mode: AiMode,
    /// `None`: no hay IA externa vinculada.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<ExternalRoute>,
    /// La persona aceptó que el texto del proyecto salga a un tercero (obligatorio con IA externa).
    #[serde(default)]
    pub third_party_consent: bool,
    /// La persona aceptó el aviso de verificar los términos de su suscripción (obligatorio con la vía CLI).
    #[serde(default)]
    pub cli_terms_acknowledged: bool,
    /// Tope opcional de tokens de la IA externa para este proyecto.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_budget: Option<u32>,
    /// Escenas marcadas para mejorar (modo híbrido).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<SceneMark>,
}

impl AiSettings {
    /// Verdadero con los valores de siempre: es lo que permite no serializar el campo.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// ¿El modo pide una IA externa vinculada para funcionar?
    pub fn needs_external(&self) -> bool {
        matches!(self.mode, AiMode::Optimizado | AiMode::Detallado)
    }

    /// Reglas del contrato. No toca la red: solo dice qué falta para que el modo sea válido.
    pub fn validate(&self) -> Vec<ValidationIssue> {
        let issue = |code: &str, path: &str, message: &str, hint: &str| ValidationIssue {
            code: code.into(),
            path: path.into(),
            message: message.into(),
            hint: Some(hint.into()),
            fix: None,
        };
        let mut found = Vec::new();
        if self.needs_external() && self.route.is_none() {
            found.push(issue(
                "ai_external_missing",
                "/ajustes/ia/route",
                "Este modo necesita una IA externa vinculada.",
                "vincula una (MCP, CLI o clave de API) o elige el modo híbrido con IA local",
            ));
        }
        if self.route.is_some() && !self.third_party_consent {
            found.push(issue(
                "ai_consent_missing",
                "/ajustes/ia/third_party_consent",
                "Falta el consentimiento para enviar el texto del proyecto a un tercero.",
                "la persona debe aceptarlo, con la lista de lo que se envía",
            ));
        }
        if self.route == Some(ExternalRoute::Cli) && !self.cli_terms_acknowledged {
            found.push(issue(
                "ai_cli_terms_missing",
                "/ajustes/ia/cli_terms_acknowledged",
                "Falta el aviso aceptado: verifica que los términos de tu suscripción permiten este uso.",
                "los términos de la suscripción son responsabilidad del usuario",
            ));
        }
        if self.token_budget == Some(0) {
            found.push(issue(
                "ai_budget_zero",
                "/ajustes/ia/token_budget",
                "El tope de tokens no puede ser cero.",
                "quita el tope o fija un valor positivo",
            ));
        }
        found
    }
}
