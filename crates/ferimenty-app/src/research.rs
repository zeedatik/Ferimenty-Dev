//! Investigación obligatoria de lo real antes de planear o dibujar.
//!
//! Si el video trata de personas, personajes de una obra, marcas, lugares o hechos reales, la IA debe haber buscado
//! cómo son de verdad y entregarlo con fuentes. Sin eso no se planea ni se dibuja: así no hay que rehacer un video
//! lleno de sombras y siluetas genéricas (doble gasto de tokens).

use ferimenty_domain::{FerimentyError, StoryContinuity, ValidationIssue};

pub(crate) const ARTIFACT: &str = "arte/investigacion.json";
const MIN_SOURCES: usize = 2;
const MIN_APPEARANCE: usize = 30;
const MIN_LOCATIONS: usize = 3;

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Source {
    /// De quién o de qué habla la fuente (personaje, lugar, escena).
    pub subject: String,
    pub url: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Research {
    /// ¿El video muestra algo que existe (personas, personajes de una obra, marcas, lugares, hechos)?
    pub real_subject: bool,
    pub sources: Vec<Source>,
    /// Ficha visual por personaje que se dibuja: no basta el reparto, hay que decir cómo se VE.
    pub subjects: Vec<Subject>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Subject {
    pub name: String,
    pub hair: String,
    pub eyes: String,
    pub outfit: String,
    pub source_url: String,
}

impl Research {
    pub(crate) fn from_value(v: &serde_json::Value) -> Option<Self> {
        let real_subject = v.get("real_subject")?.as_bool()?;
        let sources = v
            .get("sources")
            .and_then(|s| s.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|s| {
                        Some(Source {
                            subject: s.get("subject")?.as_str()?.to_string(),
                            url: s.get("url")?.as_str()?.to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let text = |s: &serde_json::Value, k: &str| {
            s.get(k)
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string()
        };
        let subjects = v
            .get("subjects")
            .and_then(|s| s.as_array())
            .map(|a| {
                a.iter()
                    .map(|s| Subject {
                        name: text(s, "name"),
                        hair: text(s, "hair"),
                        eyes: text(s, "eyes"),
                        outfit: text(s, "outfit"),
                        source_url: text(s, "source_url"),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(Self {
            real_subject,
            sources,
            subjects,
        })
    }

    pub(crate) fn to_value(&self) -> serde_json::Value {
        serde_json::json!({
            "real_subject": self.real_subject,
            "sources": self.sources.iter().map(|s| serde_json::json!({"subject": s.subject, "url": s.url})).collect::<Vec<_>>(),
            "subjects": self.subjects.iter().map(|s| serde_json::json!({"name": s.name, "hair": s.hair, "eyes": s.eyes, "outfit": s.outfit, "source_url": s.source_url})).collect::<Vec<_>>(),
        })
    }
}

fn problem(path: &str, message: String, hint: &str) -> ValidationIssue {
    crate::stages::issue("visual_research_required", path, message, Some(hint))
}

/// Reglas al entregar la memoria. Vacío = correcto.
pub(crate) fn check(research: &Research, memory: &StoryContinuity) -> Vec<ValidationIssue> {
    if !research.real_subject {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut urls: Vec<&str> = research
        .sources
        .iter()
        .filter(|s| s.url.starts_with("https://") && !s.subject.trim().is_empty())
        .map(|s| s.url.as_str())
        .collect();
    urls.sort_unstable();
    urls.dedup();
    if urls.len() < MIN_SOURCES {
        out.push(problem(
            "/research/sources",
            format!(
                "el tema es real y hay {} fuentes https distintas (mínimo {MIN_SOURCES})",
                urls.len()
            ),
            "busca en la web cómo son de verdad (fichas oficiales, galerías, prensa seria) y entrega las URL con subject",
        ));
    }
    // Los fondos de una obra real salen de cómo son sus lugares: sin ellos todo el video repite la misma habitación.
    let described = memory
        .locations
        .iter()
        .filter(|l| l.description.trim().chars().count() >= 20)
        .count();
    if described < MIN_LOCATIONS {
        out.push(problem(
            "/locations",
            format!(
                "el tema es real y hay {described} lugares descritos (mínimo {MIN_LOCATIONS}, con 20 caracteres o más cada uno)"
            ),
            "busca dónde ocurre cada hecho importante (el club, la alfombra roja, el laboratorio...) y descríbelos con su arquitectura, paleta y luz en locations[].description",
        ));
    }
    let short = |text: &str| text.trim().chars().count() < MIN_APPEARANCE;
    if !memory.protagonist.name.trim().is_empty() && short(&memory.protagonist.appearance) {
        out.push(problem(
            "/protagonist/appearance",
            "el aspecto del protagonista no está descrito (pelo, ojos, edad, ropa, rasgos)".into(),
            "descríbelo tal como sale en la obra; no lo dibujes como sombra ni símbolo",
        ));
    }
    for (i, c) in memory.characters.iter().enumerate() {
        if short(&c.appearance) {
            out.push(problem(
                &format!("/characters/{i}/appearance"),
                format!("el aspecto de «{}» no está descrito", c.name),
                "cada personaje que se dibuja necesita su ficha visual con rasgos, ropa y expresión",
            ));
        }
    }
    let names: Vec<(&str, &str)> = std::iter::once((
        memory.protagonist.name.as_str(),
        memory.protagonist.appearance.as_str(),
    ))
    .chain(
        memory
            .characters
            .iter()
            .map(|c| (c.name.as_str(), c.appearance.as_str())),
    )
    .collect();
    for (name, _) in names {
        let key = name.trim().to_lowercase();
        let found = research.subjects.iter().find(|s| {
            let n = s.name.trim().to_lowercase();
            !n.is_empty() && (n == key || key.contains(&n) || n.contains(&key))
        });
        let Some(sub) = found else {
            out.push(problem(
                "/research/subjects",
                format!("«{name}» no tiene ficha visual en research.subjects"),
                "por cada personaje que se dibuja: name, hair, eyes, outfit y source_url con cómo se ve en la obra (no basta el reparto de actores)",
            ));
            continue;
        };
        for (field, value) in [
            ("hair", &sub.hair),
            ("eyes", &sub.eyes),
            ("outfit", &sub.outfit),
        ] {
            if is_empty_value(value) {
                out.push(problem(
                    &format!("/research/subjects/{name}/{field}"),
                    format!("«{name}»: falta {field} verificado"),
                    "búscalo en la web (galería oficial, fotos, reseñas, entrevistas de vestuario) y descríbelo con palabras; no pidas imágenes a la persona",
                ));
            }
        }
        if !urls.contains(&sub.source_url.as_str()) {
            out.push(problem(
                &format!("/research/subjects/{name}/source_url"),
                format!("«{name}»: su source_url no está entre research.sources"),
                "cada ficha cita una de las fuentes https entregadas",
            ));
        }
    }
    out
}

fn is_empty_value(v: &str) -> bool {
    let t = v.trim().to_lowercase();
    t.chars().count() < 3
        || [
            "desconocid",
            "n/a",
            "no verific",
            "sin dato",
            "no se",
            "?",
            "pendiente",
            "tbd",
        ]
        .iter()
        .any(|w| t.starts_with(w))
}

/// Puerta antes de planear o dibujar: la investigación tiene que existir y, si el tema es real, estar completa.
pub(crate) fn require(research: Option<Research>) -> Result<(), FerimentyError> {
    match research {
        None => Err(crate::stages::validation(vec![crate::stages::issue(
            "story_memory_required",
            "/research",
            "antes de planear o dibujar entrega submit_story_memory con research",
            Some("investiga primero (web), entrega la ficha visual con fuentes y luego planea"),
        )])),
        Some(r) if r.real_subject && r.sources.len() < MIN_SOURCES => {
            Err(crate::stages::validation(vec![problem(
                "/research/sources",
                "faltan fuentes de la investigación".into(),
                "vuelve a entregar submit_story_memory con al menos dos fuentes",
            )]))
        }
        Some(_) => Ok(()),
    }
}

pub(crate) const SAMPLE_ARTIFACT: &str = "arte/muestra.json";
/// Escenas que se pueden dibujar antes de que la persona acepte la muestra (cara, vestuario y movimiento).
pub(crate) const SAMPLE_SCENES: usize = 3;

/// Palabras de multitud o extras que no necesitan ficha.
const CROWD: &[&str] = &[
    "multitud",
    "extras",
    "extra ",
    "gente",
    "público",
    "publico",
    "invitados",
    "fotógrafos",
    "fotografos",
    "paparazzi",
    "asistentes",
    "transeúntes",
    "transeuntes",
    "clientes",
    "bailarines",
];

/// Quien actúa en el plan debe tener ficha (o ser multitud). Devuelve los nombres sin ficha.
pub(crate) fn unknown_actors<'a>(
    research: &Research,
    who: impl Iterator<Item = &'a str>,
) -> Vec<String> {
    if !research.real_subject {
        return Vec::new();
    }
    who.filter(|w| {
        let l = w.trim().to_lowercase();
        if l.is_empty() || CROWD.iter().any(|c| l.contains(c)) {
            return false;
        }
        !research.subjects.iter().any(|s| {
            let n = s.name.trim().to_lowercase();
            !n.is_empty() && (l.contains(&n) || n.contains(&l))
        })
    })
    .map(str::to_string)
    .collect()
}
