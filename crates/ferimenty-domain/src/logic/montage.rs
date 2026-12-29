//! Montaje propio de un video: tramos, pistas de audio y marcas en una sola línea de tiempo. Aquí están el
//! documento que entrega la IA y el cálculo puro de los tiempos; no abre archivos.
//!
//! Los tiempos se escriben en segundos o con un ancla (`"golpe"`, `"baile.end-0.5"`): así, si un tramo cambia de
//! duración (otra voz, otro idioma), lo que depende de él se mueve solo.

use crate::ValidationIssue;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub const MAX_SECONDS: f64 = 900.;
pub const MAX_ITEMS: usize = 200;

/// Segundos o ancla `nombre[.start|.end][±segundos]`, donde `nombre` es un tramo, una marca, una pista o `end`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(untagged)]
pub enum When {
    Seconds(f64),
    Anchor(String),
}

impl Default for When {
    fn default() -> Self {
        Self::Seconds(0.)
    }
}

/// Un valor fijo o una curva `[[segundo, valor], ...]` con los segundos contados desde el inicio de la pista.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(untagged)]
pub enum Level {
    Flat(f64),
    Curve(Vec<(f64, f64)>),
}

impl Level {
    pub fn points(&self) -> Vec<(f64, f64)> {
        match self {
            Self::Flat(v) => vec![(0., *v)],
            Self::Curve(p) => p.clone(),
        }
    }
}

/// `"follow"` (el tono sigue a la velocidad), `"keep"` (se conserva) o semitonos, fijos o en curva.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(untagged)]
pub enum PitchDoc {
    Mode(String),
    Semitones(Level),
}

/// Archivo ya guardado en el proyecto.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct StoredMedia {
    /// `medios/<huella>.<extensión>`.
    pub file: String,
    /// Nombre original.
    pub name: String,
    pub sha256: String,
    /// `audio`, `video` o `image`.
    pub kind: String,
    #[serde(default)]
    pub seconds: f64,
    #[serde(default)]
    pub has_audio: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<(u32, u32)>,
    /// Golpes detectados: `[segundo, fuerza 0-1]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub onsets: Vec<(f64, f32)>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(untagged)]
pub enum MediaEntry {
    /// Ruta absoluta de un archivo de la persona: se copia al proyecto.
    Path(String),
    Stored(StoredMedia),
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(untagged)]
pub enum Mark {
    At(When),
    /// El golpe número `onset` (desde 1) de los detectados en el tramo que suena de esa pista.
    Onset { track: String, onset: usize },
    /// El segundo `time` del archivo original, cuando suena en esa pista.
    Source { track: String, time: f64 },
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(untagged)]
pub enum VoiceDoc {
    /// `false` quita la voz automática de un tramo `scene`.
    Use(bool),
    Scene(String),
}

fn is_zero(v: &f64) -> bool {
    *v == 0.
}

/// Un tramo de imagen. Exactamente uno de `scene`, `document`, `document_file` o `media`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<String>,
    /// Segundo del video donde empieza (`media` de video).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub from: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<When>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<VoiceDoc>,
    /// Segundos que espera la voz dentro del tramo.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub voice_at: f64,
    /// Segundos que el tramo sigue después de la voz.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tail: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fade_in: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fade_out: f64,
    /// Movimiento de cámara de una imagen (`push-in`, `pan-left`...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<crate::CameraMove>,
}

impl Segment {
    /// Escena cuya voz suena sola en este tramo.
    pub fn voice_scene(&self) -> Option<&str> {
        match &self.voice {
            Some(VoiceDoc::Scene(s)) => Some(s),
            Some(VoiceDoc::Use(false)) => None,
            _ => self.scene.as_deref(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct EchoDoc {
    pub delay: f64,
    pub decay: f64,
    pub repeats: u32,
}

/// Una pista de audio: `media` (un archivo) o `voice` (la voz de una escena).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct AudioTrack {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
    #[serde(default)]
    pub at: When,
    /// Segundo del archivo donde empieza.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub from: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<When>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain_db: Option<Level>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fade_in: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fade_out: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pan: f64,
    /// Velocidad: 1 = original.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<Level>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<PitchDoc>,
    #[serde(default, rename = "loop", skip_serializing_if = "std::ops::Not::not")]
    pub repeat: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reverse: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub normalize: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lowpass_hz: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highpass_hz: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub echo: Option<EchoDoc>,
    /// Decibelios que baja mientras suena una voz.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub duck_db: f64,
}

impl AudioTrack {
    pub fn speed_points(&self) -> Vec<(f64, f64)> {
        self.speed
            .as_ref()
            .map_or_else(|| vec![(0., 1.)], Level::points)
    }
}

/// Texto en pantalla.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct TextDoc {
    pub text: String,
    pub at: When,
    pub until: When,
    /// `top`, `center` o `bottom`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    /// `#RRGGBB`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct Montage {
    pub v: u32,
    #[serde(default)]
    pub media: BTreeMap<String, MediaEntry>,
    #[serde(default)]
    pub marks: BTreeMap<String, Mark>,
    pub segments: Vec<Segment>,
    #[serde(default)]
    pub audio: Vec<AudioTrack>,
    /// Subtítulos de la voz; sin indicarlo manda el ajuste del proyecto.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captions: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<TextDoc>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub master_db: f64,
}

impl Montage {
    pub fn stored(&self, name: &str) -> Option<&StoredMedia> {
        match self.media.get(name)? {
            MediaEntry::Stored(m) => Some(m),
            MediaEntry::Path(_) => None,
        }
    }

    /// Las pistas escritas y, delante, la voz que cada tramo trae consigo.
    pub fn tracks(&self) -> Vec<AudioTrack> {
        let mut out: Vec<AudioTrack> = self
            .segments
            .iter()
            .filter_map(|s| {
                Some(AudioTrack {
                    id: format!("voz:{}", s.id),
                    voice: Some(s.voice_scene()?.to_owned()),
                    at: When::Anchor(format!("{}+{}", s.id, s.voice_at)),
                    ..Default::default()
                })
            })
            .collect();
        for (i, t) in self.audio.iter().enumerate() {
            let mut t = t.clone();
            if t.id.is_empty() {
                t.id = format!("pista{}", i + 1);
            }
            out.push(t);
        }
        out
    }
}

/// Lo que el cálculo necesita saber del proyecto.
pub struct Facts<'a> {
    pub fps: u32,
    /// Duración de la voz de cada escena (`s01`), ya con el ritmo del video.
    pub voices: &'a BTreeMap<String, f64>,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Placed {
    pub id: String,
    pub start: f64,
    pub end: f64,
}

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct Timeline {
    pub seconds: f64,
    pub segments: Vec<Placed>,
    pub marks: BTreeMap<String, f64>,
    pub tracks: Vec<Placed>,
    /// `[inicio, fin]` de cada texto.
    pub texts: Vec<(f64, f64)>,
}

/// `"baile.end-0.5"` -> (`baile`, fin, -0,5).
fn parse_anchor(text: &str) -> Option<(&str, bool, f64)> {
    let text = text.trim().trim_start_matches('@');
    let cut = text
        .char_indices()
        .rev()
        .find(|(i, c)| {
            matches!(c, '+' | '-')
                && !text[i + 1..].is_empty()
                && text[i + 1..].trim().parse::<f64>().is_ok()
        })
        .map(|(i, _)| i);
    let (name, offset) = match cut {
        Some(i) => (&text[..i], text[i..].replace(' ', "").parse::<f64>().ok()?),
        None => (text, 0.),
    };
    let name = name.trim();
    if let Some(n) = name.strip_suffix(".end") {
        return Some((n, true, offset));
    }
    Some((name.strip_suffix(".start").unwrap_or(name), false, offset))
}

type Fail = (String, String);

struct Solver<'a> {
    doc: &'a Montage,
    tracks: Vec<AudioTrack>,
    facts: &'a Facts<'a>,
    memo: HashMap<String, Option<f64>>,
}

impl Solver<'_> {
    fn once(
        &mut self,
        key: String,
        path: &str,
        f: impl FnOnce(&mut Self) -> Result<f64, Fail>,
    ) -> Result<f64, Fail> {
        match self.memo.get(&key) {
            Some(Some(v)) => return Ok(*v),
            Some(None) => {
                return Err((
                    path.into(),
                    format!("Los tiempos se definen en círculo en «{key}»."),
                ));
            }
            None => {}
        }
        self.memo.insert(key.clone(), None);
        let v = f(self)?;
        if !v.is_finite() {
            return Err((path.into(), "Tiempo no válido.".into()));
        }
        self.memo.insert(key, Some(v));
        Ok(v)
    }

    fn snap(&self, t: f64) -> f64 {
        let fps = f64::from(self.facts.fps.max(1));
        (t * fps).round() / fps
    }

    fn when(&mut self, w: &When, path: &str) -> Result<f64, Fail> {
        match w {
            When::Seconds(v) => Ok(*v),
            When::Anchor(text) => self.anchor(text, path),
        }
    }

    fn anchor(&mut self, text: &str, path: &str) -> Result<f64, Fail> {
        let unknown = || {
            (
                path.to_owned(),
                format!("«{text}» no es un tramo, una marca ni una pista."),
            )
        };
        let (name, end, offset) = parse_anchor(text).ok_or_else(unknown)?;
        let base = if let Some(i) = self.doc.segments.iter().position(|s| s.id == name) {
            if end { self.segment_end(i)? } else { self.segment_start(i)? }
        } else if self.doc.marks.contains_key(name) {
            self.mark(name)?
        } else if let Some(i) = self.tracks.iter().position(|t| t.id == name) {
            if end { self.track_end(i)? } else { self.track_start(i)? }
        } else if name == "end" {
            self.segment_end(self.doc.segments.len() - 1)?
        } else if name.is_empty() {
            0.
        } else {
            return Err(unknown());
        };
        Ok(base + offset)
    }

    fn segment_start(&mut self, i: usize) -> Result<f64, Fail> {
        if i == 0 { Ok(0.) } else { self.segment_end(i - 1) }
    }

    fn segment_end(&mut self, i: usize) -> Result<f64, Fail> {
        let path = format!("/segments/{i}");
        self.once(format!("tramo {i}"), &path.clone(), move |s| {
            let start = s.segment_start(i)?;
            let doc = s.doc;
            let seg = &doc.segments[i];
            let end = if let Some(until) = &seg.until {
                s.when(until, &format!("{path}/until"))?
            } else if let Some(seconds) = seg.seconds {
                start + seconds
            } else if let Some(scene) = seg.voice_scene() {
                let voice = s.facts.voices.get(scene).ok_or_else(|| {
                    (path.clone(), format!("La escena {scene} no existe o no tiene voz: indica `seconds`."))
                })?;
                start + seg.voice_at + voice + seg.tail
            } else if let Some(m) = seg
                .media
                .as_deref()
                .and_then(|m| doc.stored(m))
                .filter(|m| m.kind == "video")
            {
                start + m.seconds - seg.from
            } else {
                return Err((path.clone(), "Indica `seconds` o `until`.".into()));
            };
            let end = s.snap(end);
            if end - start < 0.066 {
                return Err((path, format!("El tramo «{}» queda sin duración.", seg.id)));
            }
            Ok(end)
        })
    }

    fn mark(&mut self, name: &str) -> Result<f64, Fail> {
        let path = format!("/marks/{name}");
        self.once(format!("marca {name}"), &path.clone(), |s| {
            let doc = s.doc;
            let find = |s: &Self, track: &str| {
                s.tracks
                    .iter()
                    .position(|t| t.id == track)
                    .ok_or_else(|| (path.clone(), format!("No hay una pista con id «{track}».")))
            };
            match &doc.marks[name] {
                Mark::At(w) => s.when(w, &path),
                Mark::Source { track, time } => {
                    let i = find(s, track)?;
                    let start = s.track_start(i)?;
                    let t = &s.tracks[i];
                    if *time < t.from {
                        return Err((path.clone(), "Ese momento queda antes del inicio de la pista.".into()));
                    }
                    Ok(start + inverse(&t.speed_points(), time - t.from))
                }
                Mark::Onset { track, onset } => {
                    let i = find(s, track)?;
                    let start = s.track_start(i)?;
                    let t = &s.tracks[i];
                    let hits: Vec<f64> = t
                        .media
                        .as_deref()
                        .and_then(|m| doc.stored(m))
                        .into_iter()
                        .flat_map(|m| &m.onsets)
                        .map(|h| h.0)
                        .filter(|h| *h >= t.from)
                        .collect();
                    let time = onset
                        .checked_sub(1)
                        .and_then(|n| hits.get(n))
                        .ok_or_else(|| {
                            (path.clone(), format!("La pista «{track}» tiene {} golpes desde su inicio.", hits.len()))
                        })?;
                    Ok(start + inverse(&t.speed_points(), time - t.from))
                }
            }
        })
    }

    fn track_start(&mut self, i: usize) -> Result<f64, Fail> {
        let path = format!("/audio/{}/at", self.tracks[i].id);
        self.once(format!("inicio de la pista {i}"), &path.clone(), |s| {
            let at = s.tracks[i].at.clone();
            s.when(&at, &path)
        })
    }

    fn track_end(&mut self, i: usize) -> Result<f64, Fail> {
        let path = format!("/audio/{}", self.tracks[i].id);
        self.once(format!("fin de la pista {i}"), &path.clone(), |s| {
            let start = s.track_start(i)?;
            let doc = s.doc;
            let t = s.tracks[i].clone();
            if let Some(until) = &t.until {
                return s.when(until, &path);
            }
            if let Some(seconds) = t.seconds {
                return Ok(start + seconds);
            }
            let material = match (&t.voice, &t.media) {
                (Some(scene), _) => s
                    .facts
                    .voices
                    .get(scene)
                    .copied()
                    .ok_or_else(|| (path.clone(), format!("La escena {scene} no existe o no tiene voz.")))?,
                (None, Some(m)) => doc.stored(m).map_or(0., |m| m.seconds),
                _ => 0.,
            };
            if t.repeat {
                return s.segment_end(doc.segments.len() - 1);
            }
            Ok(start + inverse(&t.speed_points(), (material - t.from).max(0.)))
        })
    }
}

fn speed_at(points: &[(f64, f64)], t: f64) -> f64 {
    let next = points.partition_point(|(x, _)| *x <= t);
    match (next.checked_sub(1).map(|i| points[i]), points.get(next)) {
        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0).max(1e-9),
        (Some(a), None) => a.1,
        (None, Some(b)) => b.1,
        (None, None) => 1.,
    }
}

/// Segundos de salida que tarda en consumirse `amount` de material a esa velocidad.
fn inverse(points: &[(f64, f64)], amount: f64) -> f64 {
    let (mut t, mut left) = (0., amount);
    let ends: Vec<f64> = points.iter().map(|p| p.0).filter(|x| *x > 0.).collect();
    for end in ends {
        let (a, b) = (speed_at(points, t), speed_at(points, end));
        let area = (a + b) / 2. * (end - t);
        if area >= left {
            // a·x + k·x²/2 = left
            let k = (b - a) / (end - t);
            let x = if k.abs() < 1e-9 {
                left / a
            } else {
                ((a * a + 2. * k * left).max(0.).sqrt() - a) / k
            };
            return t + x;
        }
        left -= area;
        t = end;
    }
    t + left / speed_at(points, t).max(1e-3)
}

fn issue(path: impl Into<String>, message: impl Into<String>) -> ValidationIssue {
    ValidationIssue {
        code: "montage_invalid".into(),
        path: path.into(),
        message: message.into(),
        hint: None,
        fix: None,
    }
}

fn name_ok(id: &str) -> bool {
    (1..=40).contains(&id.chars().count())
        && id
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
        && id != "end"
        && id.trim() == id
}

fn within(v: f64, low: f64, high: f64) -> bool {
    v.is_finite() && (low..=high).contains(&v)
}

fn level_ok(level: &Option<Level>, low: f64, high: f64) -> bool {
    level.as_ref().is_none_or(|l| {
        let p = l.points();
        !p.is_empty()
            && p.len() <= 200
            && p.iter().all(|(t, v)| within(*t, 0., MAX_SECONDS) && within(*v, low, high))
            && p.windows(2).all(|w| w[0].0 < w[1].0)
    })
}

/// Forma del documento, sin tocar archivos. Reúne todos los errores.
pub fn check(doc: &Montage) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    if doc.v != 1 {
        out.push(issue("/v", "El montaje usa v=1."));
    }
    if doc.segments.is_empty() || doc.segments.len() > MAX_ITEMS {
        out.push(issue("/segments", "Hacen falta de 1 a 200 tramos."));
    }
    if doc.audio.len() > MAX_ITEMS || doc.texts.len() > MAX_ITEMS || doc.media.len() > MAX_ITEMS {
        out.push(issue("/", "Máximo 200 pistas, 200 textos y 200 archivos."));
    }
    if !within(doc.master_db, -40., 20.) {
        out.push(issue("/master_db", "Entre -40 y 20 dB."));
    }
    let mut names = std::collections::HashSet::new();
    let mut unique = |id: &str, path: String, out: &mut Vec<ValidationIssue>| {
        if !name_ok(id) {
            out.push(issue(path, format!("«{id}» no sirve de nombre: letras, números, espacios, _ y - (máximo 40).")));
        } else if !names.insert(id.to_owned()) {
            out.push(issue(path, format!("El nombre «{id}» ya se usa en otro tramo, marca o pista.")));
        }
    };
    for (i, s) in doc.segments.iter().enumerate() {
        let path = format!("/segments/{i}");
        unique(&s.id, format!("{path}/id"), &mut out);
        let visuals = [
            s.scene.is_some(),
            s.document.is_some(),
            s.document_file.is_some(),
            s.media.is_some(),
        ];
        if visuals.iter().filter(|v| **v).count() != 1 {
            out.push(issue(&path, "Cada tramo lleva exactamente uno: scene, document, document_file o media."));
        }
        if let Some(m) = &s.media
            && doc.stored(m).is_none_or(|m| m.kind == "audio")
        {
            out.push(issue(format!("{path}/media"), format!("«{m}» no es una imagen ni un video de `media`.")));
        }
        if s.seconds.is_some() && s.until.is_some() {
            out.push(issue(&path, "Usa `seconds` o `until`, no los dos."));
        }
        if !within(s.seconds.unwrap_or(1.), 0.05, MAX_SECONDS)
            || !within(s.from, 0., 86_400.)
            || ![s.voice_at, s.tail, s.fade_in, s.fade_out].iter().all(|v| within(*v, 0., 60.))
        {
            out.push(issue(&path, "Hay un tiempo fuera de rango."));
        }
    }
    for name in doc.marks.keys() {
        unique(name, format!("/marks/{name}"), &mut out);
    }
    for (i, t) in doc.audio.iter().enumerate() {
        let path = format!("/audio/{i}");
        if !t.id.is_empty() {
            unique(&t.id, format!("{path}/id"), &mut out);
        }
        if t.media.is_some() == t.voice.is_some() {
            out.push(issue(&path, "Cada pista lleva `media` o `voice`, una de las dos."));
        }
        if let Some(m) = &t.media
            && doc.stored(m).is_none_or(|m| !m.has_audio)
        {
            out.push(issue(format!("{path}/media"), format!("«{m}» no es un archivo con sonido de `media`.")));
        }
        if t.seconds.is_some() && t.until.is_some() {
            out.push(issue(&path, "Usa `seconds` o `until`, no los dos."));
        }
        if !level_ok(&t.speed, 0.1, 8.) {
            out.push(issue(format!("{path}/speed"), "De 0.1 a 8, con los segundos en orden creciente."));
        }
        if !level_ok(&t.gain_db, -80., 24.) {
            out.push(issue(format!("{path}/gain_db"), "De -80 a 24 dB, con los segundos en orden creciente."));
        }
        match &t.pitch {
            Some(PitchDoc::Mode(m)) if m != "follow" && m != "keep" => {
                out.push(issue(format!("{path}/pitch"), "`follow`, `keep` o semitonos."));
            }
            Some(PitchDoc::Semitones(l)) if !level_ok(&Some(l.clone()), -36., 36.) => {
                out.push(issue(format!("{path}/pitch"), "De -36 a 36 semitonos, con los segundos en orden creciente."));
            }
            _ => {}
        }
        let numbers = within(t.from, 0., 86_400.)
            && within(t.seconds.unwrap_or(1.), 0.01, MAX_SECONDS)
            && within(t.fade_in, 0., 120.)
            && within(t.fade_out, 0., 120.)
            && within(t.pan, -1., 1.)
            && within(t.duck_db, 0., 60.)
            && within(t.lowpass_hz.unwrap_or(1000.), 20., 20_000.)
            && within(t.highpass_hz.unwrap_or(1000.), 20., 20_000.)
            && t.echo.as_ref().is_none_or(|e| {
                within(e.delay, 0.01, 5.) && within(e.decay, 0., 0.95) && (1..=16).contains(&e.repeats)
            });
        if !numbers {
            out.push(issue(&path, "Hay un valor fuera de rango (from, seconds, fundidos, pan, duck_db, filtros o eco)."));
        }
    }
    for (i, t) in doc.texts.iter().enumerate() {
        let path = format!("/texts/{i}");
        if t.text.trim().is_empty() || t.text.chars().count() > 300 {
            out.push(issue(format!("{path}/text"), "De 1 a 300 caracteres."));
        }
        if t.place.as_deref().is_some_and(|p| !["top", "center", "bottom"].contains(&p)) {
            out.push(issue(format!("{path}/place"), "top, center o bottom."));
        }
        if !within(t.scale.unwrap_or(1.), 0.4, 4.) {
            out.push(issue(format!("{path}/scale"), "De 0.4 a 4."));
        }
        let hex = |c: &str| {
            c.strip_prefix('#')
                .is_some_and(|h| h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()))
        };
        if t.color.as_deref().is_some_and(|c| !hex(c)) {
            out.push(issue(format!("{path}/color"), "Color #RRGGBB."));
        }
    }
    out
}

/// Sitúa todo en segundos. Llamar después de `check`.
pub fn solve(doc: &Montage, facts: &Facts) -> Result<Timeline, Vec<ValidationIssue>> {
    let mut solver = Solver {
        doc,
        tracks: doc.tracks(),
        facts,
        memo: HashMap::new(),
    };
    let mut errors: Vec<ValidationIssue> = Vec::new();
    let mut keep = |r: Result<f64, Fail>| match r {
        Ok(v) => v,
        Err((path, message)) => {
            if !errors.iter().any(|e| e.message == message) {
                errors.push(issue(path, message));
            }
            0.
        }
    };
    let mut out = Timeline::default();
    for (i, s) in doc.segments.iter().enumerate() {
        let start = keep(solver.segment_start(i));
        let end = keep(solver.segment_end(i));
        out.segments.push(Placed {
            id: s.id.clone(),
            start,
            end,
        });
        out.seconds = end;
    }
    for name in doc.marks.keys() {
        out.marks.insert(name.clone(), keep(solver.mark(name)));
    }
    for i in 0..solver.tracks.len() {
        let start = keep(solver.track_start(i));
        let end = keep(solver.track_end(i));
        out.tracks.push(Placed {
            id: solver.tracks[i].id.clone(),
            start,
            end,
        });
    }
    for (i, t) in doc.texts.iter().enumerate() {
        let start = keep(solver.when(&t.at, &format!("/texts/{i}/at")));
        let end = keep(solver.when(&t.until, &format!("/texts/{i}/until")));
        out.texts.push((start, end));
    }
    if errors.is_empty() {
        if out.seconds > MAX_SECONDS {
            errors.push(issue("/segments", format!("El montaje dura {:.0} s; el máximo es {MAX_SECONDS:.0}.", out.seconds)));
        }
        for t in out.tracks.iter().filter(|t| t.end <= t.start) {
            errors.push(issue(format!("/audio/{}", t.id), "La pista no llega a sonar: revisa at, from, seconds y until."));
        }
        for (i, (a, b)) in out.texts.iter().enumerate() {
            if b <= a {
                errors.push(issue(format!("/texts/{i}"), "El texto termina antes de empezar."));
            }
        }
    }
    if errors.is_empty() { Ok(out) } else { Err(errors) }
}

impl Timeline {
    /// Segundo de un ancla ya resuelta. En un documento, `@+0.4` cuenta desde el inicio de su tramo.
    pub fn at(&self, text: &str, segment: usize) -> Option<f64> {
        let (name, end, offset) = parse_anchor(text)?;
        let pick = |p: &Placed| if end { p.end } else { p.start };
        let base = if name.is_empty() {
            self.segments.get(segment).map(pick)?
        } else {
            self.segments
                .iter()
                .chain(&self.tracks)
                .find(|p| p.id == name)
                .map(pick)
                .or_else(|| self.marks.get(name).copied())
                .or_else(|| (name == "end").then_some(self.seconds))?
        };
        Some(base + offset)
    }

    /// Cambia cada cadena `"@golpe"` de un documento por la fracción del tramo en la que ocurre.
    pub fn resolve_document(
        &self,
        value: &mut serde_json::Value,
        segment: usize,
    ) -> Result<(), String> {
        use serde_json::Value;
        match value {
            Value::String(s) if s.starts_with('@') => {
                let place = &self.segments[segment];
                let t = self
                    .at(s, segment)
                    .ok_or_else(|| format!("«{s}» no es un tramo, una marca ni una pista."))?;
                let x = (t - place.start) / (place.end - place.start);
                if !(-0.02..=1.02).contains(&x) {
                    return Err(format!(
                        "«{s}» ocurre en {t:.2} s, fuera del tramo «{}» ({:.2} a {:.2} s).",
                        place.id, place.start, place.end
                    ));
                }
                *value = serde_json::json!((x.clamp(0., 1.) * 1e5).round() / 1e5);
                Ok(())
            }
            Value::Array(items) => items
                .iter_mut()
                .try_for_each(|v| self.resolve_document(v, segment)),
            Value::Object(map) => map
                .values_mut()
                .try_for_each(|v| self.resolve_document(v, segment)),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_guide_example_is_a_valid_montage() {
        let guide = include_str!("../../../../docs/montaje-agentes.md");
        let json = guide.split("```text\n").nth(1).unwrap().split("```").next().unwrap();
        let mut doc: Montage = serde_json::from_str(json).unwrap();
        for (name, entry) in &mut doc.media {
            let kind = if name == "foto" { "image" } else { "audio" };
            *entry = MediaEntry::Stored(StoredMedia {
                file: name.clone(),
                name: name.clone(),
                sha256: name.clone(),
                kind: kind.into(),
                seconds: 90.,
                has_audio: kind == "audio",
                size: None,
                onsets: vec![(13., 1.), (14., 1.), (20., 1.)],
            });
        }
        assert_eq!(check(&doc), Vec::new());
        let voices = BTreeMap::from([("s01".into(), 3.), ("s02".into(), 3.)]);
        let line = solve(&doc, &Facts { fps: 30, voices: &voices }).unwrap();
        assert_eq!(line.marks["pum"], 8.);
        let mut data = doc.segments[1].document.clone().unwrap();
        line.resolve_document(&mut data, 1).unwrap();
        assert!(data["performance"][0]["keys"][1][0].as_f64().is_some_and(|t| t < 1.));
    }

    fn doc() -> Montage {
        serde_json::from_value(json!({
            "v": 1,
            "media": {"tema": {"file":"medios/a.mp3","name":"tema.mp3","sha256":"a","kind":"audio","seconds":60.0,
                "has_audio":true,"onsets":[[1.0,0.5],[10.5,1.0],[12.0,0.8]]}},
            "marks": {"golpe": {"track":"musica","onset":1}, "luego":"golpe+0.5", "verso":{"track":"musica","time":14.0}},
            "segments": [
                {"id":"intro","scene":"s01","tail":0.5},
                {"id":"baile","document":{"v":2},"until":"golpe"},
                {"id":"cierre","document":{"v":2},"seconds":3.0,"voice":"s02","voice_at":0.5}
            ],
            "audio": [{"id":"musica","media":"tema","at":"intro.end","from":10.0,"speed":[[0,1],[2,2]],"until":"end"}],
            "texts": [{"text":"Fin","at":"cierre+1","until":"end"}]
        }))
        .unwrap()
    }

    fn solved(doc: &Montage, v1: f64) -> Result<Timeline, Vec<ValidationIssue>> {
        let voices = BTreeMap::from([("s01".to_string(), v1), ("s02".to_string(), 1.5)]);
        assert_eq!(check(doc), []);
        solve(doc, &Facts { fps: 30, voices: &voices })
    }

    #[test]
    fn times_follow_the_voice_and_the_music() {
        let d = doc();
        let t = solved(&d, 2.).unwrap();
        assert_eq!(t.segments[0].end, 2.5);
        // El primer golpe desde el segundo 10 está en 10,5; a velocidad creciente llega antes de medio segundo.
        assert!((t.marks["golpe"] - 2.9499).abs() < 1e-3, "{t:?}");
        assert!((t.segments[1].end - 2.9333).abs() < 1e-3 || (t.segments[1].end - 2.9667).abs() < 1e-3);
        assert!((t.marks["luego"] - t.marks["golpe"] - 0.5).abs() < 1e-9);
        // 4 s de material: 3 en los primeros 2 s (de 1x a 2x) y el resto a 2x.
        assert!((t.marks["verso"] - 5.).abs() < 1e-6);
        let voice = t.tracks.iter().find(|p| p.id == "voz:cierre").unwrap();
        assert!((voice.start - t.segments[2].start - 0.5).abs() < 1e-9);
        assert_eq!(t.tracks.iter().find(|p| p.id == "musica").unwrap().end, t.seconds);
        // Otra voz (otro idioma) mueve todo lo demás.
        let longer = solved(&d, 3.).unwrap();
        assert!((longer.marks["golpe"] - t.marks["golpe"] - 1.).abs() < 1e-6);
        assert!((longer.seconds - t.seconds - 1.).abs() < 0.04);
    }

    #[test]
    fn documents_can_name_the_sounds() {
        let t = solved(&doc(), 2.).unwrap();
        let mut d = json!({"direct":{"actions":[{"from":"@+0.5","until":"@cierre.end","color":"#ff0000"}]},"keys":[["@luego",1]]});
        t.resolve_document(&mut d, 2).unwrap();
        let a = &d["direct"]["actions"][0];
        assert!((a["from"].as_f64().unwrap() - 0.5 / 3.).abs() < 1e-3);
        assert_eq!(a["until"], 1.0);
        assert_eq!(a["color"], "#ff0000");
        assert!(d["keys"][0][0].is_number());
        assert!(t.resolve_document(&mut json!("@intro"), 2).unwrap_err().contains("fuera del tramo"));
        assert!(t.resolve_document(&mut json!("@nada"), 2).unwrap_err().contains("no es un tramo"));
    }

    #[test]
    fn circles_unknown_names_and_bad_shapes_are_explained() {
        let mut d = doc();
        d.marks.insert("golpe".into(), Mark::At(When::Anchor("baile.end".into())));
        assert!(solved(&d, 2.).unwrap_err()[0].message.contains("círculo"));
        let mut d = doc();
        d.segments[1].until = Some(When::Anchor("nada".into()));
        assert!(solved(&d, 2.).unwrap_err()[0].message.contains("«nada»"));
        let mut d = doc();
        d.segments[1].scene = Some("s02".into());
        d.segments[2].id = "intro".into();
        d.audio[0].speed = Some(Level::Curve(vec![(1., 1.), (0., 1.)]));
        d.audio[0].media = Some("otra".into());
        assert_eq!(check(&d).len(), 4);
        assert!(serde_json::from_value::<Montage>(json!({"v":1,"segments":[],"musica":1})).is_err());
    }

    #[test]
    fn anchors_read_names_with_dashes() {
        assert_eq!(parse_anchor("golpe-1"), Some(("golpe", false, -1.)));
        assert_eq!(parse_anchor("la-plaza"), Some(("la-plaza", false, 0.)));
        assert_eq!(parse_anchor("@baile.end + 0.5"), Some(("baile", true, 0.5)));
        assert_eq!(parse_anchor("@"), Some(("", false, 0.)));
    }
}
