//! `SceneSpec`: refleja 1:1 `ferimenty-playbook/assets/schemas/scene.schema.json` (docs/14 §3.4).

use super::{Aspect, Phase};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct SceneSpec {
    pub schema_version: u32,
    pub scene_id: String,
    pub beat_id: String,
    /// [1.5, 8]
    pub est_duration: f32,
    /// Real; la fija la etapa de voz.
    #[serde(default)]
    pub duration: Option<f32>,
    pub aspect: Aspect,
    pub template: Template,
    pub style_ref: String,
    pub phase: Phase,
    pub bg: Background,
    pub title: Title,
    #[serde(default)]
    pub chip: Option<String>,
    #[serde(default)]
    pub cast: Vec<CastMember>,
    #[serde(default)]
    pub props: Vec<PropRef>,
    #[serde(default)]
    pub marks: Vec<String>,
    /// "cast.0", "props.1" o "title".
    pub hero: String,
    #[serde(default)]
    pub framing: Option<Framing>,
    pub camera: Camera,
    pub transition_in: TransitionIn,
    /// Nivel 2: un solo hueco SVG por escena.
    #[serde(default)]
    pub fragment: Option<Fragment>,
    #[serde(default)]
    pub seed: u64,
    /// Solo modo `HtmlExperimental` (<= 80 líneas); no es el camino por defecto.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
}

/// Enum cerrado de plantillas del núcleo (v1). Amplía solo A + C (docs/14 §4.4).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Template {
    TitleInfographic,
    SoloReaction,
    DuoDialogue,
    PropFocus,
    ScaleCompare,
    ThoughtMemory,
    AlertScene,
    QuoteCard,
    CtaEnd,
    SceneVector,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Background {
    pub token: String,
    pub vignette: u8,
    /// Fondo ambiental del catálogo (`interior-cuerpo`, `biblioteca`...), contrato v10.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Title {
    /// <= 64 caracteres y <= 7 palabras.
    pub text: String,
    #[serde(default)]
    pub accent_word: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct CastMember {
    pub id: String,
    pub pose: String,
    pub expression: String,
    pub slot: String,
    pub scale: f32,
    /// Atuendo del catálogo (`casco-militar`, `gorro-militar`...), contrato v10. Sin él el personaje
    /// conserva su aspecto (el casco de `defensa`, las gafas de `sabio`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outfit: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct PropRef {
    pub id: String,
    pub slot: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Framing {
    pub focus: Focus,
    pub safe_profile: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Focus {
    pub x: f32,
    pub y: f32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    #[serde(rename = "move")]
    pub movement: CameraMove,
    /// 1, 2 o 3.
    pub amount: u8,
    pub anchor: CameraAnchor,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum CameraMove {
    None,
    PushIn,
    PullOut,
    PanLeft,
    PanRight,
    DriftUp,
    DriftDown,
    ShakeSoft,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum CameraAnchor {
    Center,
    Focus,
    Top,
    Bottom,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct TransitionIn {
    pub kind: TransitionKind,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    Cut,
    Fade,
    Dip,
    Whip,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Fragment {
    pub slot: String,
    pub viewbox: String,
    /// <= 16 KB, <= 40 nodos, lista blanca de etiquetas.
    pub svg: String,
}
