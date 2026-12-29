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
    /// Trayectoria del sujeto cuando es una cosa; vocabulario cerrado.
    #[serde(
        default,
        deserialize_with = "known",
        skip_serializing_if = "Option::is_none"
    )]
    pub movement: Option<Movement>,
    /// Qué es el sujeto según el director. Es una señal, no decide sola.
    #[serde(
        default,
        deserialize_with = "known",
        skip_serializing_if = "Option::is_none"
    )]
    pub subject_kind: Option<SubjectKind>,
    /// Acciones con papeles (máx. 2). El motor las prefiere a `movement` cuando su cita es válida.
    #[serde(
        default,
        deserialize_with = "actions",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub acciones: Vec<Accion>,
    /// Hora en que ocurre, si la voz o la historia la dicen.
    #[serde(
        default,
        deserialize_with = "known",
        skip_serializing_if = "Option::is_none"
    )]
    pub hora: Option<Hora>,
    /// Tiempo atmosférico, si la voz o la historia lo dicen.
    #[serde(
        default,
        deserialize_with = "known",
        skip_serializing_if = "Option::is_none"
    )]
    pub clima: Option<Clima>,
    /// Lo que la voz dice que no está («sin sombrero»).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sin: Vec<String>,
    /// Nombre en inglés de cada elemento, con la numeración de `Accion`: 0 es el sujeto y `n` es
    /// `must_show[n - 1]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub en: Vec<String>,
}

/// Lo que se ve hacer. Cada tipo se compone con pocas primitivas del motor.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum TipoAccion {
    Trasladar,
    Entregar,
    Cruzar,
    Meter,
    Sacar,
    Juntar,
    Separar,
    Cambiar,
    Aparecer,
    Crecer,
}

/// Una acción y sus papeles. Cada papel es un índice: 0 es `subject` y `n` es `must_show[n - 1]`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Accion {
    pub tipo: TipoAccion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quien: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub que: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desde: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hacia: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub con: Option<u8>,
    /// Trozo literal de la narración que la justifica.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cita: String,
}

/// Cuántas acciones admite un plano.
pub const MAX_ACCIONES: usize = 2;

/// Una acción mal formada o de un tipo desconocido se ignora; no tumba la dirección.
fn actions<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Accion>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| serde_json::from_value(a.clone()).ok())
        .take(MAX_ACCIONES)
        .collect())
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Hora {
    Amanecer,
    Dia,
    Atardecer,
    Noche,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Clima {
    Despejado,
    Nublado,
    Lluvia,
    Nieve,
    Niebla,
    Viento,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum SubjectKind {
    Persona,
    Animal,
    Cosa,
    Lugar,
}

/// Familias de movimiento que el motor sabe dibujar.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Movement {
    Caer,
    Avanzar,
    Chocar,
    Rebotar,
    Alejarse,
    Encoger,
    Crecer,
    Girar,
    Balancear,
    Derretir,
    Sonar,
    Desinflarse,
    Recoger,
    Brillar,
    Empujar,
    Encontrar,
}

/// Un valor que el modelo inventa se ignora en vez de tumbar la dirección.
fn known<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let value = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(value).ok())
}

impl Movement {
    /// La familia del primer verbo reconocido, ya sea en infinitivo o conjugado. Negado, ninguna.
    pub fn from_text(text: &str) -> Option<Self> {
        Self::sequence(text).first().copied()
    }

    /// ¿La frase cuenta cómo quedó algo («quedó rota», «está girado»)?
    pub fn states(text: &str) -> bool {
        let words = spoken(text);
        (0..words.len()).any(|i| is_state(&words, i))
    }

    /// Hasta dos acciones distintas, en el orden en que se dicen.
    pub fn sequence(text: &str) -> Vec<Self> {
        const ENDINGS: &[&str] = &[
            "a", "an", "ar", "ando", "o", "ó", "aron", "e", "en", "er", "ir", "io", "ió", "ieron",
            "iendo", "ece", "ecen", "ecer",
        ];
        const STEMS: &[(Movement, &[&str])] = &[
            (Movement::Caer, &["desplom", "precipit"]),
            (Movement::Chocar, &["choc", "estrell", "colision", "impact"]),
            (Movement::Rebotar, &["rebot", "brinc", "salt"]),
            (Movement::Encoger, &["encog", "achic", "consum"]),
            (Movement::Desinflarse, &["desinfl", "deshinch"]),
            (Movement::Derretir, &["derrit", "gote", "chorre"]),
            (
                Movement::Sonar,
                &[
                    "cant", "habl", "grit", "suen", "sonar", "ladr", "maull", "rug", "chill",
                    "silb",
                ],
            ),
            (
                Movement::Recoger,
                &["recog", "recoj", "junt", "amonton", "recolect"],
            ),
            (
                Movement::Brillar,
                &[
                    "brill",
                    "encend",
                    "enciend",
                    "ilumin",
                    "resplandec",
                    "relampag",
                ],
            ),
            (Movement::Empujar, &["empuj"]),
            (
                Movement::Encontrar,
                &["encuentr", "encontr", "descubr", "mir", "observ", "hall"],
            ),
            (
                Movement::Crecer,
                &["crec", "infl", "agrand", "hinch", "expand"],
            ),
            (Movement::Balancear, &["balance", "tambale", "oscil", "mec"]),
            (
                Movement::Alejarse,
                &[
                    "vuel", "vol", "elev", "despeg", "alej", "ascend", "sub", "flot",
                ],
            ),
            (Movement::Girar, &["gir", "rot"]),
            (
                Movement::Avanzar,
                &["avanz", "rued", "rod", "cruz", "desliz", "naveg", "corr"],
            ),
        ];
        let words = spoken(text);
        let family = |(i, word): (usize, &String)| {
            // «No cabe» sí es una acción: empuja y no entra.
            if matches!(
                word.as_str(),
                "cabe" | "caben" | "cabía" | "cabían" | "entra" | "entran"
            ) && i > 0
                && words[i - 1] == "no"
            {
                return Some(Self::Empujar);
            }
            if words[i.saturating_sub(2)..i]
                .iter()
                .any(|w| matches!(w.as_str(), "no" | "nunca" | "sin"))
            {
                return None;
            }
            if is_state(&words, i) {
                return None;
            }
            if matches!(
                word.as_str(),
                "cae" | "caen" | "caer" | "cayó" | "cayeron" | "cayendo"
            ) {
                return Some(Self::Caer);
            }
            // «Junto a» sitúa; no recoge nada.
            if word == "junto" {
                return None;
            }
            let word = word
                .strip_suffix("se")
                .filter(|w| w.ends_with('r'))
                .unwrap_or(word);
            STEMS.iter().find_map(|(movement, stems)| {
                stems
                    .iter()
                    .any(|stem| {
                        word.strip_prefix(stem)
                            .is_some_and(|end| ENDINGS.contains(&end))
                    })
                    .then_some(*movement)
            })
        };
        let mut found: Vec<Self> = Vec::new();
        for movement in words.iter().enumerate().filter_map(family) {
            if found.len() < 2 && !found.contains(&movement) {
                found.push(movement);
            }
        }
        found
    }
}

fn spoken(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// «Quedó / está + participio»: un estado; nada se mueve.
fn is_state(words: &[String], i: usize) -> bool {
    let word = words[i].trim_end_matches('s');
    [
        "ado", "ada", "ido", "ida", "oto", "ota", "rto", "rta", "sto", "sta",
    ]
    .iter()
    .any(|end| word.ends_with(end))
        && words[i.saturating_sub(2)..i].iter().any(|w| {
            matches!(
                w.as_str(),
                "quedó"
                    | "quedo"
                    | "queda"
                    | "quedan"
                    | "quedaron"
                    | "quedaba"
                    | "está"
                    | "están"
                    | "estaba"
                    | "estaban"
            )
        })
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
