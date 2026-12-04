use super::{BeatId, FactSheet, SceneSpec, ValidationReport, VoiceRef};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Character {
    /// slug
    pub nombre: String,
    pub descripcion: String,
    /// Id del catálogo de símbolos SVG.
    pub symbol_id: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum BeatType {
    Title,
    Solo,
    Duo,
    Prop,
    Compare,
    Thought,
    Alert,
    Stat,
    Quote,
    List,
    Cta,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Emotion {
    Neutral,
    Tension,
    Humor,
    Revelation,
    Calm,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Gancho,
    Concepto,
    Mecanismo,
    Ejemplo,
    Peligro,
    Cierre,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Beat {
    pub id: BeatId,
    /// Sin "[sonido: ...]".
    pub texto_narracion: String,
    /// <= 8 palabras.
    pub concepto: String,
    pub tipo: BeatType,
    pub emocion: Emotion,
    pub fase: Phase,
    pub personajes_presentes: Vec<String>,
    /// palabras / 2.7
    pub duracion_estimada_seg: f32,
    pub audio: Option<AudioArtifact>,
    pub escena: Option<SceneState>,
    /// Segundo plano opcional dentro del mismo audio.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual_split: Option<VisualSplit>,
    /// Voz propia de esta escena (contrato v9). Sin ella se usa `ajustes.voz`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voz: Option<VoiceRef>,
}

/// Se corta después de la palabra indicada (posición desde 1).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct VisualSplit {
    pub after_word: usize,
    pub before: String,
    pub after: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene_after: Option<SceneState>,
}

/// Tiempo mínimo en segundos a cada lado para que se lea un segundo plano.
pub const MIN_SHOT_SECONDS: f32 = 1.5;

impl Beat {
    pub fn active_split(&self) -> Option<(&VisualSplit, f32)> {
        Some((self.visual_split.as_ref()?, self.visual_cut_sec()?))
    }

    pub fn visual_cut_sec(&self) -> Option<f32> {
        let split = self.visual_split.as_ref()?;
        let audio = self.audio.as_ref()?;
        if audio.palabras.len() != self.texto_narracion.split_whitespace().count() {
            return None;
        }
        let idx = split.after_word.checked_sub(1)?;
        let left = audio.palabras.get(idx)?.fin_seg;
        let right = audio.palabras.get(split.after_word)?.inicio_seg;
        let cut = (left + right) / 2.0;
        (left <= right
            && cut >= MIN_SHOT_SECONDS
            && audio.duracion_real_seg - cut >= MIN_SHOT_SECONDS)
            .then_some(cut)
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct AudioArtifact {
    pub ruta: String,
    pub duracion_real_seg: f32,
    pub sha256: String,
    pub input_hash: String,
    pub palabras: Vec<AlignedWord>,
}

/// Tiempos LOCALES al audio del beat.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct AlignedWord {
    pub texto: String,
    pub inicio_seg: f32,
    pub fin_seg: f32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SceneState {
    pub spec: SceneSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<SceneDirection>,
    pub spec_hash: String,
    pub origen: SceneOrigin,
    pub intentos: u32,
    pub estado: SceneStatus,
    pub informe: Option<ValidationReport>,
    pub png: Option<PngArtifact>,
    /// Versiones anteriores de la imagen, de la más antigua a la más reciente (contrato v9).
    /// Inmutables: restaurar una la mueve a la cabeza y archiva la vigente.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub historial: Vec<SceneRevision>,
}

/// Máximo de revisiones que conserva una escena.
pub const MAX_SCENE_REVISIONS: usize = 10;

/// Copia inmutable de lo que definía la imagen de una escena antes de reemplazarla (contrato v9).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct SceneRevision {
    /// Número creciente por escena; nunca se reutiliza.
    pub n: u32,
    /// Por qué se archivó: `regenerada`, `prompt_editado`, `spec_manual`, `rehecha`, `restaurada`...
    pub motivo: String,
    pub archivada_en: DateTime<Utc>,
    pub spec: SceneSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<SceneDirection>,
    pub spec_hash: String,
    pub origen: SceneOrigin,
    pub intentos: u32,
    pub estado: SceneStatus,
    pub informe: Option<ValidationReport>,
    pub png: Option<PngArtifact>,
}

impl SceneState {
    /// Copia de la escena como revisión archivable.
    pub fn to_revision(&self, n: u32, motivo: &str, archivada_en: DateTime<Utc>) -> SceneRevision {
        SceneRevision {
            n,
            motivo: motivo.to_string(),
            archivada_en,
            spec: self.spec.clone(),
            direction: self.direction.clone(),
            spec_hash: self.spec_hash.clone(),
            origen: self.origen,
            intentos: self.intentos,
            estado: self.estado,
            informe: self.informe.clone(),
            png: self.png.clone(),
        }
    }

    /// Número que recibirá la próxima revisión archivada.
    pub fn next_revision(&self) -> u32 {
        self.historial.iter().map(|r| r.n).max().unwrap_or(0) + 1
    }

    /// Archiva la escena vigente en `historial` (recorta las más antiguas).
    pub fn archive(&mut self, motivo: &str, now: DateTime<Utc>) {
        let n = self.next_revision();
        let rev = self.to_revision(n, motivo, now);
        self.historial.push(rev);
        let extra = self.historial.len().saturating_sub(MAX_SCENE_REVISIONS);
        self.historial.drain(..extra);
    }
}

/// Dirección del plano (etapa 1): qué se ve, qué se lee primero y cómo se compone. Los tres campos
/// de texto existen desde el contrato v6; los demás los añade el contrato v7 y son opcionales
/// (`serde(default)`), de modo que una dirección v6 se sigue leyendo igual.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct SceneDirection {
    pub action: String,
    pub focal_point: String,
    pub composition: String,
    /// Título propuesto (<= 7 palabras). Rust lo impone a la spec en el modo de dos etapas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Personajes visibles con su intención de pose/expresión y su tamaño relativo.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cast: Vec<DirectedFigure>,
    /// Ids de props del catálogo que deben verse.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub props: Vec<String>,
    /// Jerarquía de énfasis (qué se lee primero, segundo y tercero).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emphasis: Option<String>,
    /// Dato o cifra del beat que debe destacarse, copiado tal cual de la narración.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_point: Option<String>,
    /// Cómo se refleja el tono de la historia y el estilo elegido.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mood: Option<String>,
    /// Indicación libre del usuario para la imagen (contrato v9). Prevalece sobre el resto si cabe en
    /// el catálogo; el autor la recibe junto con la dirección. Hasta 400 caracteres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_note: Option<String>,
    /// Hash del `SceneBrief` con el que se escribió (detecta una dirección obsoleta).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief_hash: Option<String>,
    /// Acción visual (contrato v10): qué debe ver un espectador sin audio. Es el prompt de la imagen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual_action: Option<VisualAction>,
    /// Sujeto principal del plano (S0 del plan de fidelidad, F2.1). Opcional para que las
    /// direcciones anteriores se lean igual; el director lo emitirá primero cuando se active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<DirectionSubject>,
    /// Hechos visuales que el director declara mostrar (FI.2.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facts: Option<FactSheet>,
}

/// Sujeto principal de un plano: una entidad de la memoria o una clase («pulpo»), con su verbo y lugar.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct DirectionSubject {
    /// Nombre legible del sujeto (≤ 40 caracteres).
    pub name: String,
    /// Id de la entidad de la memoria, si existe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_id: Option<String>,
    /// Clase (`persona`, `animal`, `vehiculo`, `maquina`…) cuando no hay entidad.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verb: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
}

/// Quién escribió la acción visual. `User` impide que una regeneración la reescriba.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum ActionSource {
    #[default]
    Model,
    User,
    Template,
}

/// Encuadre que sugiere la acción visual (orienta la cámara en rebanadas futuras).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum ShotSize {
    General,
    Medio,
    Detalle,
}

/// Elemento del catálogo al que Rust resolvió un `must_show` (solo lectura para el usuario).
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
pub struct ResolvedElement {
    /// Texto original del `must_show`.
    pub text: String,
    /// `outfit`, `pose`, `prop`, `cast`; `None` si el catálogo no lo puede dibujar (`catalog_gap`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// De dónde salió (contrato v13): `catalog` (catálogo propio), `library` (biblioteca de símbolos,
    /// `id` = `ic-<nombre>`), `user` (símbolo fijado) o `drawing` (pidió `@dibujo`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    /// Cómo se halló en la biblioteca: `lexico` o `embedding`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub how: Option<String>,
    /// Puntuación de la recuperación, 0 a 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<u8>,
    /// Otros símbolos de la biblioteca que también encajan (el usuario puede elegir uno).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternatives: Vec<String>,
}

/// Acción visual de una escena: sujeto, verbo, metáfora y lo que el espectador debe ver.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct VisualAction {
    /// Sustantivo de la narración o personaje del reparto (≤ 40 caracteres).
    #[serde(default)]
    pub subject: String,
    /// Infinitivo que resume lo que ocurre (≤ 32 caracteres).
    #[serde(default)]
    pub verb: String,
    /// Imagen concreta para un concepto abstracto (≤ 40 caracteres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metaphor: Option<String>,
    /// 1 a 4 elementos que se deben ver (≤ 24 caracteres cada uno).
    #[serde(default)]
    pub must_show: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot: Option<ShotSize>,
    /// Forma de la información (`accion`, `numero`, `mito`, `antes-despues`, `comparacion`, `convergen`,
    /// `pasos`, `cita`, `capitulo`, `metafora`, `elipsis`): guía la representación visual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    /// Lugar o ambiente («interior del cuerpo», «biblioteca») que se resuelve a un fondo (≤ 40).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// Momento clave que se congela en el fotograma (≤ 40).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moment: Option<String>,
    #[serde(default)]
    pub source: ActionSource,
    /// A qué elemento del catálogo se resolvió cada `must_show`. Lo calcula Rust; se ignora al leer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resolved: Vec<ResolvedElement>,
    /// Prompt de la imagen editado como una línea de texto («Sujeto: verbo. Como: ... Mostrar: a, b.»).
    /// Solo entrada: Rust lo convierte en los campos de arriba y lo borra.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
}

impl SceneDirection {
    pub fn basic(
        action: impl Into<String>,
        focal_point: impl Into<String>,
        composition: impl Into<String>,
    ) -> Self {
        Self {
            action: action.into(),
            focal_point: focal_point.into(),
            composition: composition.into(),
            title: None,
            cast: Vec::new(),
            props: Vec::new(),
            emphasis: None,
            data_point: None,
            mood: None,
            user_note: None,
            brief_hash: None,
            visual_action: None,
            subject: None,
            facts: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct DirectedFigure {
    /// Nombre o `symbol_id` de un personaje del reparto del beat.
    pub who: String,
    /// Rol literal de una figura episódica que reutiliza un símbolo del catálogo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outfit: Option<String>,
    /// Intención de pose y expresión, en una frase corta.
    pub intent: String,
    pub size: FigureSize,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum FigureSize {
    Small,
    Medium,
    Large,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum SceneOrigin {
    Llm,
    Plantilla,
    Manual,
    ClienteMcp,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum SceneStatus {
    Pendiente,
    Valida,
    Capturada,
    ConAdvertencias,
    Fallida,
    Respaldo,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct PngArtifact {
    pub ruta: String,
    pub ancho: u32,
    pub alto: u32,
    pub sha256: String,
    pub input_hash: String,
}
