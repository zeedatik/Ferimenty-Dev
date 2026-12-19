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

/// Máximo de caracteres de la descripción del estilo propio.
pub const STYLE_DESCRIPTION_MAX: usize = 800;
/// Máximo de imágenes de referencia.
pub const STYLE_REFERENCES_MAX: usize = 4;
/// Tamaño máximo de cada imagen de referencia (5 MiB).
pub const STYLE_REFERENCE_MAX_BYTES: u32 = 5 * 1024 * 1024;
/// Tipos de imagen admitidos como referencia.
pub const STYLE_REFERENCE_MIMES: [&str; 3] = ["image/png", "image/jpeg", "image/webp"];

/// Una imagen de referencia del estilo. El archivo vive en el almacén del proyecto (`estilo/<id>.<ext>`).
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct StyleReference {
    /// 32 caracteres hexadecimales.
    pub id: String,
    pub mime: String,
    pub bytes: u32,
    pub sha256: String,
    /// Nombre para mostrar (≤ 60 caracteres); nunca una ruta.
    pub name: String,
}

/// Estilo propio de las ilustraciones para los modos que las hace una IA de pago: una descripción, imágenes
/// de referencia o ambas. Ninguna de las dos es obligatoria por separado, pero debe haber al menos una.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct StyleRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<StyleReference>,
}

impl StyleRequest {
    pub fn is_empty(&self) -> bool {
        self.description
            .as_deref()
            .is_none_or(|d| d.trim().is_empty())
            && self.references.is_empty()
    }
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct AiSettings {
    /// Solo se lee el proyecto de origen al crear la continuación.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cast_from_project: Option<super::ProjectId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub visual_cast: Vec<VisualIdentity>,
    #[serde(default)]
    pub mode: AiMode,
    /// `None`: no hay IA externa vinculada.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<ExternalRoute>,
    /// La IA de pago que la persona eligió (texto libre y corto: «Claude», «Codex», «Gemini», otra).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// La persona aceptó que el texto del proyecto salga a un tercero (obligatorio con IA externa).
    #[serde(default)]
    pub third_party_consent: bool,
    /// La persona aceptó el aviso de verificar los términos de su suscripción (obligatorio con la vía CLI).
    #[serde(default)]
    pub cli_terms_acknowledged: bool,
    /// Solo lectura de proyectos antiguos: el tope de tokens ya no existe (cada persona decide cuánto gasta).
    #[doc(hidden)]
    #[serde(default, rename = "token_budget", skip_serializing)]
    pub legacy_token_budget: Option<u32>,
    /// Escenas marcadas para mejorar (modo híbrido).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<SceneMark>,
    /// Estilo propio de las ilustraciones (solo con IA de pago). Ausente = el estilo del proyecto.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<StyleRequest>,
}

/// Copia autónoma del personaje. No contiene guion, rutas ni píxeles del proyecto de origen.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct VisualIdentity {
    pub name: String,
    pub appearance: String,
    pub look: super::CharacterLook,
    pub outfit: Option<String>,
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
    /// Reglas de FORMA que valen siempre que se guardan los ajustes: no dependen de que ya haya una IA vinculada.
    pub fn validate_shape(&self) -> Vec<ValidationIssue> {
        let issue = |code: &str, path: &str, message: &str, hint: &str| ValidationIssue {
            code: code.into(),
            path: path.into(),
            message: message.into(),
            hint: Some(hint.into()),
            fix: None,
        };
        let mut found = Vec::new();
        if let Some(style) = &self.style {
            if !self.needs_external() {
                found.push(issue(
                    "ai_style_needs_external",
                    "/ajustes/ia/style",
                    "El estilo propio solo se usa cuando una IA de pago hace las ilustraciones.",
                    "elige el modo optimizado o el detallado, o quita el estilo propio",
                ));
            }
            if style.is_empty() {
                found.push(issue(
                    "ai_style_empty",
                    "/ajustes/ia/style",
                    "El estilo propio no tiene ni descripción ni imágenes de referencia.",
                    "escribe cómo quieres las imágenes, sube una referencia o ambas",
                ));
            }
            if style
                .description
                .as_deref()
                .is_some_and(|d| d.chars().count() > STYLE_DESCRIPTION_MAX)
            {
                found.push(issue(
                    "ai_style_too_long",
                    "/ajustes/ia/style/description",
                    "La descripción del estilo es demasiado larga.",
                    "resúmela en 800 caracteres o menos",
                ));
            }
            if style.references.len() > STYLE_REFERENCES_MAX {
                found.push(issue(
                    "ai_style_too_many_references",
                    "/ajustes/ia/style/references",
                    "Hay demasiadas imágenes de referencia.",
                    "usa 4 como máximo",
                ));
            }
            for (i, reference) in style.references.iter().enumerate() {
                let path = format!("/ajustes/ia/style/references/{i}");
                let hex =
                    |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit());
                if !hex(&reference.id, 32) || !hex(&reference.sha256, 64) {
                    found.push(issue(
                        "ai_style_reference_invalid",
                        &path,
                        "La referencia no tiene un identificador válido.",
                        "vuelve a subir la imagen",
                    ));
                } else if !STYLE_REFERENCE_MIMES.contains(&reference.mime.as_str()) {
                    found.push(issue(
                        "ai_style_reference_type",
                        &path,
                        "El tipo de imagen no está admitido.",
                        "usa PNG, JPEG o WebP",
                    ));
                } else if reference.bytes == 0 || reference.bytes > STYLE_REFERENCE_MAX_BYTES {
                    found.push(issue(
                        "ai_style_reference_size",
                        &path,
                        "La imagen es demasiado grande o está vacía.",
                        "usa una de hasta 5 MB",
                    ));
                } else if reference.name.chars().count() > 60
                    || reference.name.contains(['/', '\\'])
                    || reference.name.chars().any(char::is_control)
                {
                    found.push(issue(
                        "ai_style_reference_invalid",
                        &path,
                        "El nombre de la referencia no es válido.",
                        "usa un nombre corto, sin rutas",
                    ));
                }
            }
        }
        found
    }

    /// Forma más lo necesario para empezar a ilustrar con la IA externa (ruta, consentimiento, aviso de la CLI).
    pub fn validate(&self) -> Vec<ValidationIssue> {
        let issue = |code: &str, path: &str, message: &str, hint: &str| ValidationIssue {
            code: code.into(),
            path: path.into(),
            message: message.into(),
            hint: Some(hint.into()),
            fix: None,
        };
        let mut found = self.validate_shape();
        if self.needs_external() && self.route.is_none() {
            found.push(issue(
                "ai_external_missing",
                "/ajustes/ia/route",
                "Este modo necesita una IA externa vinculada.",
                "vincula una (MCP, CLI o clave de API) o elige el modo híbrido con IA local",
            ));
        }
        if self.route.is_some()
            && self
                .provider
                .as_deref()
                .is_none_or(|p| p.trim().is_empty() || p.chars().count() > 60)
        {
            found.push(issue(
                "ai_provider_missing",
                "/ajustes/ia/provider",
                "Falta elegir qué IA ilustrará el proyecto.",
                "elige tu IA de la lista o escribe su nombre (hasta 60 caracteres)",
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
        found
    }
}
