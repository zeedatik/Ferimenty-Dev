//! `SceneSpec`: refleja 1:1 `ferimenty-playbook/assets/schemas/scene.schema.json` (docs/14 §3.4).

use super::{Aspect, Phase};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct SceneSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewpoint: Option<FigureView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elevation: Option<ViewAngle>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub atmosphere: Vec<AmbientEffect>,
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
    /// Plano, anclaje y suelo (contrato v12). Sin él se usa la geometría fija de la plantilla (v1 a v11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition: Option<Composition>,
    /// Parámetros de micro-movimiento para el render animado y FFmpeg (contrato v12). Solo datos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<MotionHints>,
    /// Pasos en orden (`flow-steps`) o los dos paneles de `compare-split` (contrato v12).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<Panel>,
    /// «N de cada M» con figuras resaltadas (`data-figures`, contrato v12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figures: Option<Figures>,
    /// Cómo se resolvió el sujeto principal (S0 del plan de fidelidad). Lo rellena el compilador de
    /// escenas (agente B); el LLM no lo escribe y Rust descarta lo que traiga. Vacío en specs anteriores.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<SceneResolution>,
    /// Escena completa dibujada por una IA de pago (`submit_scene_art`). Ya saneada. Si existe, sustituye
    /// a todo el arte de la plantilla; el título y el movimiento siguen igual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<SceneArt>,
    /// No rotular con nombres del catálogo («CUERPO», «TIEMPO») lo que dibuja la plantilla. Lo decide
    /// Rust en las infografías de un relato; las specs anteriores no lo traen y conservan su hash.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hide_labels: bool,
    /// Las dos figuras son dos adultos en igualdad: se dibujan del mismo tamaño. Lo pone Rust.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub peers: bool,
    /// La toma no mueve nada: la cosa protagonista empieza donde acabó este movimiento de la
    /// anterior. Lo pone Rust.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled: Option<crate::Movement>,
    /// Segundo verbo de la frase: se encadena tras el movimiento de la toma. Lo pone Rust.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub then_movement: Option<crate::Movement>,
    /// Props que ya estaban en la toma anterior del mismo lugar: empiezan puestos, sin entrada.
    /// Lo pone Rust.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub present: Vec<String>,
    /// Color del suelo que nombra la voz o la idea. Lo pone Rust.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor_color: Option<String>,
    /// Igual, para el cielo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sky_color: Option<String>,
}

/// Dibujo de escena completa: `viewbox` (`0 0 ancho alto`, con la proporción del lienzo) y SVG interior.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct SceneArt {
    pub viewbox: String,
    pub svg: String,
    /// Movimiento que la IA le pone a las piezas del dibujo (ver `ArtMotion`). Sin él, entran escalonadas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<ArtMotion>,
}

/// Cómo entran los grupos de primer nivel del dibujo cuando la IA no mueve cada pieza a mano.
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum ArtEntrance {
    /// Todo está en su sitio desde el primer fotograma; solo se mueve lo que dicen las pistas.
    #[default]
    None,
    Fade,
    Rise,
    Pop,
}

/// Curva de una pista entre fotogramas clave.
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum TrackEase {
    Linear,
    /// Arranca rápido y frena al llegar.
    #[default]
    Out,
    InOut,
    /// Se pasa un poco y vuelve (rebote corto).
    Back,
    /// Oscila y se asienta, como un resorte.
    Spring,
}

fn one() -> f32 {
    1.0
}
fn one_u8() -> u8 {
    1
}

/// Un instante de una pista. `t` va de 0 a 1 (fracción de la duración de la escena); lo demás es relativo a la
/// posición original de la pieza: `x`/`y` en unidades del `viewBox`, `r` en grados, `s` escala, `o` opacidad y `d`
/// cuánto del trazo está dibujado (0 a 1; solo para líneas y formas con contorno).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct MotionKey {
    pub t: f32,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub r: f32,
    #[serde(default = "one")]
    pub s: f32,
    #[serde(default = "one")]
    pub o: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub d: Option<f32>,
}

/// Movimiento de una pieza del dibujo (el elemento con ese `id`): entra, cruza la escena, gira, se agita…
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct MotionTrack {
    /// `id` de un elemento del SVG.
    pub target: String,
    pub keys: Vec<MotionKey>,
    #[serde(default)]
    pub ease: TrackEase,
    /// Veces que se repite la pista dentro de la escena (movimientos continuos: nubes, líneas de carretera, llamas).
    #[serde(default = "one_u8")]
    pub repeat: u8,
    /// Al repetir, ir y volver en vez de saltar al inicio.
    #[serde(default)]
    pub yoyo: bool,
    /// Punto fijo del giro y la escala dentro de la pieza (0 a 1, `[0.5, 0.5]` es el centro). Un brazo gira desde el hombro.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pivot: Option<[f32; 2]>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct ArtMotion {
    /// Controles opcionales del runtime, validados por el esquema de SceneSpec.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rig: Option<serde_json::Value>,
    #[serde(default)]
    pub entrance: ArtEntrance,
    #[serde(default)]
    pub tracks: Vec<MotionTrack>,
}

/// Nivel de la cascada de resolución con el que se dibujó el sujeto (de más a menos fiable).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum ResolvedBy {
    /// Catálogo del preset (personaje, atuendo, prop).
    Catalog,
    /// Biblioteca de símbolos.
    Symbol,
    /// Plantilla paramétrica por clase.
    Template,
    /// Dibujo libre por capas.
    Free,
    /// Marcador honesto: el sujeto no pudo dibujarse.
    Placeholder,
}

/// Resolución del sujeto principal de una escena.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct SceneResolution {
    pub resolved_by: ResolvedBy,
    /// Presente solo con `resolved_by = placeholder`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<Placeholder>,
}

/// Marcador honesto: qué sujeto no se pudo representar y por qué (el editor lo muestra).
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Placeholder {
    pub subject: String,
    pub reason: String,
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
    /// Pasos numerados en orden (contrato v12).
    FlowSteps,
    /// «N de cada M» con figuras resaltadas (contrato v12).
    DataFigures,
    /// Dos paneles enfrentados (contrato v12).
    CompareSplit,
    /// Tres personajes a la vez (contrato v12).
    TrioGroup,
}

/// Escala del plano: cuánto del cuadro ocupa el héroe.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum ShotScale {
    General,
    Medio,
    PrimerPlano,
}

/// Dónde se ancla el héroe (regla de tercios o centro bajo).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Anchor {
    Center,
    CenterLow,
    ThirdLeft,
    ThirdRight,
}

/// Composición explícita de una escena de personajes (contrato v12).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Composition {
    pub shot: ShotScale,
    pub anchor: Anchor,
    /// Dibuja un suelo y la sombra bajo los personajes cuando no hay fondo ambiental.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub floor: bool,
    /// Relación física con geometría propia. Los planos guardados sin este campo usan su layout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staging: Option<Staging>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rider_look: Option<CharacterLook>,
    /// Número explícito descubierto sobre un papel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_number: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Staging {
    OnSurface { surface: Surface },
    Riding,
    Parked,
    StepsIntoDepth,
    LookingOut,
    Presenting,
    Facing,
    Conversation,
    Embrace,
    Handoff,
    OpenDoor,
    SitDown,
    PickUp,
    ClimbStairs,
    Hammer,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Surface {
    Roof,
    Wood,
    Counter,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum EntryKind {
    None,
    Fade,
    Pop,
    SlideUp,
    SlideLeft,
    SlideRight,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum EmphasisKind {
    None,
    Pulse,
    Pop,
    Shake,
}

/// Énfasis puntual sobre un elemento (`hero`, `title`, `cast.N`, `props.N`).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Emphasis {
    pub target: String,
    pub kind: EmphasisKind,
    /// Instante dentro de la escena, de 0 a 1.
    pub at: f32,
}

/// Zoom suave hacia un elemento: `from` y `to` en [1.0, 1.25].
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Zoom {
    pub from: f32,
    pub to: f32,
    pub target: String,
}

/// Parámetros de entrada, énfasis y zoom que consumen el render animado y FFmpeg (HyperFrames:
/// un movimiento héroe por plano, los secundarios 50 a 70 % de recorrido y 100 a 200 ms después).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct MotionHints {
    pub entry: EntryKind,
    /// Duración de la entrada del héroe (200 a 800 ms).
    pub entry_ms: u32,
    /// Retraso entre elementos (0 a 200 ms).
    pub stagger_ms: u32,
    /// Fracción del recorrido de los movimientos secundarios (0.5 a 0.7).
    pub secondary_scale: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emphasis: Option<Emphasis>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<Zoom>,
}

/// Un paso (o un panel) con su rótulo y un icono opcional (id de prop o de personaje).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    /// <= 28 caracteres.
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// «N de cada M»: `total` figuras de las que `highlighted` van resaltadas.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Figures {
    pub total: u8,
    pub highlighted: u8,
    /// Id de personaje o de prop con el que se dibuja cada figura.
    pub icon: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct ArtBackdrop {
    pub place: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contacts: Vec<GroundContact>,
}

/// Centro del apoyo y ancho de la huella, en porcentajes del lienzo.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct GroundContact {
    pub x: u8,
    pub y: u8,
    pub width: u8,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Background {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assistance: Option<ArtBackdrop>,
    /// PNG indexado de difusión local. Se conserva para recapturas sin el modelo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_png: Option<String>,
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
    /// Postura del cuerpo entero (contrato v12): `parado`, `zancada`, `guardia`, `agachado`. Sin ella
    /// el personaje es un busto (v1 a v11) o Rust le asigna un cuerpo según el plano.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// Apariencia estable de esta persona, resuelta desde la memoria de la historia.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<CharacterLook>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct CharacterLook {
    pub variant: u32,
    pub hair: HairShape,
    pub presentation: Presentation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment_color: Option<LookColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hair_color: Option<LookColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin: Option<SkinTone>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facial_hair: Option<FacialHair>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garment: Option<Garment>,
    /// Ausente en las personas y en las specs anteriores (conservan su `spec_hash`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species: Option<Species>,
    /// Edad que cambia las proporciones del cuerpo; sin ella, un adulto.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<AgeStage>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub barefoot: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum AgeStage {
    Baby,
    Child,
    Elder,
}

/// Tipo de un actor que no es una persona. `Creature` es la figura neutra para lo que
/// todavía no tiene dibujo propio.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Species {
    Alien,
    Robot,
    Creature,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum SkinTone {
    Light,
    Medium,
    Brown,
    Dark,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum FacialHair {
    Beard,
    Mustache,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Garment {
    Shirt,
    Hoodie,
    Dress,
    Coat,
    Sweater,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum LookColor {
    Black,
    Brown,
    Blond,
    Gray,
    White,
    Red,
    Green,
    Blue,
    Yellow,
    Purple,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum HairShape {
    Short,
    Curly,
    Bob,
    Long,
    Tied,
    Shaved,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Presentation {
    Feminine,
    Masculine,
    Unspecified,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct PropRef {
    pub id: String,
    pub slot: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint: Option<String>,
    /// Cuántos ejemplares se dibujan (2 a 5). Sin valor, uno.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u8>,
    /// `big` o `small` cuando la historia exagera el tamaño.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// `left` o `right`: hacia dónde mira lo que avanza. `in`: dos ejemplares que van al encuentro.
    /// `on` o `inside`: va encima o dentro del otro objeto del plano.
    /// `bigger` o `smaller`: se ve claramente mayor o menor que ese otro.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faces: Option<String>,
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

/// Una figura local sola. En los giros la imagen fija muestra el destino.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum FigureView {
    ProfileLeft,
    ProfileRight,
    Back,
    TurnLeft,
    TurnRight,
    TurnAway,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum ViewAngle {
    High,
    Low,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum AmbientEffect {
    Vegetation,
    Wind,
    Rain,
    Water,
    Smoke,
}
