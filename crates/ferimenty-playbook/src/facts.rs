//! Hoja de hechos del plano (FI.1.3 y FI.2.2 del plan de fidelidad): lo que la narración dice que debe
//! verse, extraído de forma determinista y sin LLM.
//!
//! Es el port a Rust de `bench/fidelidad/libro_hechos.py` (`libro_hechos@2`), que sigue siendo la
//! referencia con la que se mide. Es léxico y heurístico: determinantes + sustantivo, listas de
//! colores, números y tamaños, «sin X» y «no usa X». No entiende gramática, sinónimos ni verbos (la
//! acción no se extrae). Sirve para que el director no ignore lo que la narración nombra y para que
//! el **sujeto** no sea nunca un lugar; no es una verdad absoluta.
//!
//! Va detrás de `FERIMENTY_SCENE_FACT_SHEET=1` (apagada por defecto): con ella apagada el brief, su
//! `hash` y el mensaje del director son los de siempre.

use ferimenty_domain::{FactAttribute, FactAttributeKind, FactSheet};
use regex::Regex;
use std::sync::OnceLock;

/// Variable de entorno que activa la hoja de hechos.
pub const FACT_SHEET_FLAG: &str = "FERIMENTY_SCENE_FACT_SHEET";
/// Versión del extractor (igual que la del script de medición, para comparar medidas).
pub const EXTRACTOR_VERSION: &str = "libro_hechos@2";

pub fn enabled() -> bool {
    std::env::var(FACT_SHEET_FLAG).is_ok_and(|v| v == "1")
}

const DETERMINERS: &[&str] = &[
    "el", "la", "los", "las", "un", "una", "unos", "unas", "su", "sus", "este", "esta", "estos",
    "estas", "ese", "esa", "aquel", "aquella",
];
const NUMBERS: &[(&str, u32)] = &[
    ("dos", 2),
    ("tres", 3),
    ("cuatro", 4),
    ("cinco", 5),
    ("seis", 6),
    ("siete", 7),
    ("ocho", 8),
    ("nueve", 9),
    ("diez", 10),
    ("once", 11),
    ("doce", 12),
];
const PRENOMINAL: &[&str] = &[
    "gran", "pequeno", "pequena", "pequenos", "pequenas", "enorme", "enormes", "viejo", "vieja",
    "nuevo", "nueva", "mismo", "misma", "primer", "primera", "ultimo", "ultima", "solo", "sola",
    "mucha", "muchos", "muchas", "pocos", "otro", "otra", "otros", "otras", "cada", "ambos",
    "ambas", "todo", "toda", "todos", "todas", "pocas", "poco",
];
const COLORS: &[&str] = &[
    "rojo",
    "roja",
    "rojos",
    "rojas",
    "azul",
    "azules",
    "verde",
    "verdes",
    "amarillo",
    "amarilla",
    "amarillos",
    "amarillas",
    "rosa",
    "rosado",
    "rosada",
    "rosados",
    "rosadas",
    "dorado",
    "dorada",
    "dorados",
    "doradas",
    "blanco",
    "blanca",
    "blancos",
    "blancas",
    "negro",
    "negra",
    "negros",
    "negras",
    "gris",
    "grises",
    "morado",
    "morada",
    "naranja",
    "marron",
    "celeste",
    "plateado",
    "plateada",
    "violeta",
    "turquesa",
    "anaranjado",
];
const SIZES: &[&str] = &[
    "grande",
    "grandes",
    "pequeno",
    "pequena",
    "pequenos",
    "pequenas",
    "enorme",
    "enormes",
    "gigante",
    "gigantes",
    "diminuto",
    "diminuta",
    "minusculo",
    "minuscula",
];
const LOCATIVES: &[&str] = &[
    "junto a",
    "dentro de",
    "frente a",
    "a traves de",
    "en medio de",
    "sobre",
    "bajo",
    "entre",
    "en",
];
const NON_PLACES: &[&str] = &[
    "manana", "tarde", "noche", "momento", "vez", "instante", "medio", "cambio", "silencio", "voz",
    "cara", "mano", "manos", "cuenta", "serio", "serie", "total", "general", "realidad", "fin",
    "base", "todo", "parte", "forma", "modo", "caso", "lugar", "segundo", "minuto", "hora", "dia",
    "ano", "mes",
];
const NEGATION_VERBS: &[&str] = &[
    "usa",
    "usan",
    "uso",
    "lleva",
    "llevan",
    "tiene",
    "tienen",
    "hay",
    "necesita",
    "necesitan",
    "quiere",
    "puede",
    "pone",
    "ponen",
    "trae",
    "traen",
    "toca",
    "tocan",
    "abre",
    "abren",
    "come",
    "beben",
    "bebe",
];
const NOT_FACTS: &[&str] = &[
    "historia",
    "explicacion",
    "conversacion",
    "despues",
    "antes",
    "finalmente",
    "entonces",
    "escena",
    "necesito",
    "ella",
    "ellos",
    "ellas",
    "nosotros",
    "tambien",
    "mientras",
    "asi",
    "por",
    "cada",
    "sigue",
    "ahora",
    "luego",
    "hacia",
    "aqui",
    "alli",
    "cuyo",
    "mas",
    "nada",
    "ningun",
    "ninguna",
    "ninguno",
    "mucho",
    "poco",
    "se",
    "lo",
    "le",
    "que",
    "como",
    "si",
    "ya",
    "solo",
    "cuando",
    "donde",
    "porque",
    "pero",
    "y",
    "o",
    "no",
    "ni",
];
/// Sustantivos de lugar o paisaje: describen DÓNDE ocurre el plano, nunca QUIÉN actúa.
const PLACE_NOUNS: &[&str] = &[
    "acuario",
    "aldea",
    "bosque",
    "calle",
    "camino",
    "campo",
    "casa",
    "castillo",
    "cielo",
    "ciudad",
    "cocina",
    "costa",
    "cueva",
    "desierto",
    "escenario",
    "estacion",
    "habitacion",
    "isla",
    "jardin",
    "lago",
    "laguna",
    "mar",
    "montana",
    "oceano",
    "oasis",
    "paisaje",
    "parque",
    "pasillo",
    "playa",
    "pueblo",
    "rio",
    "sabana",
    "selva",
    "taller",
    "teatro",
    "valle",
    "biblioteca",
    "hospital",
    "puerto",
    "obra",
    "orilla",
    "horizonte",
];

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("expresión de hechos válida"))
}

fn alternation(words: &[&str]) -> String {
    words.join("|")
}

/// Minúsculas sin tildes ni eñes: la forma en que se compara todo.
pub fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

fn words(text: &str) -> Vec<String> {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, "[a-z0-9]+")
        .find_iter(&fold(text))
        .map(|m| m.as_str().to_string())
        .collect()
}

/// Raíz para comparar sin plurales ni género (misma regla que el script de medición).
pub fn stem(word: &str) -> String {
    let mut word = fold(word);
    if word.chars().count() > 4 && word.ends_with("es") {
        word.truncate(word.len() - 2);
    } else if word.chars().count() > 3 && word.ends_with('s') {
        word.truncate(word.len() - 1);
    }
    if word.chars().count() > 3 && word.ends_with(['a', 'o', 'e']) {
        word.truncate(word.len() - 1);
    }
    word
}

fn sentences(text: &str) -> Vec<String> {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"[.!?;¿¡\n]+|—|: ")
        .split(text)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn is_infinitive(word: &str) -> bool {
    word.chars().count() >= 5 && (word.ends_with("ar") || word.ends_with("ir"))
}

fn count_of(token: &str) -> Option<u32> {
    NUMBERS
        .iter()
        .find(|(word, _)| *word == token)
        .map(|(_, n)| *n)
        .or_else(|| token.parse::<u32>().ok().filter(|n| *n > 1))
}

/// Índices de los sustantivos que siguen a un determinante o a un número, con su cantidad.
fn noun_phrases(tokens: &[String]) -> Vec<(usize, Option<u32>)> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let count = count_of(&tokens[i]);
        if DETERMINERS.contains(&tokens[i].as_str()) || count.is_some() {
            let mut j = i + 1;
            while j < tokens.len()
                && (PRENOMINAL.contains(&tokens[j].as_str())
                    || DETERMINERS.contains(&tokens[j].as_str()))
            {
                j += 1;
            }
            if j < tokens.len() {
                let t = tokens[j].as_str();
                let usable = !is_infinitive(t)
                    && !NOT_FACTS.contains(&t)
                    && !COLORS.contains(&t)
                    && !SIZES.contains(&t)
                    && t.chars().count() >= 3
                    && count_of(t).is_none_or(|_| t.parse::<u32>().is_ok());
                let is_number_word = NUMBERS.iter().any(|(w, _)| *w == t);
                if usable && !is_number_word {
                    found.push((j, count));
                    i = j;
                }
            }
        }
        i += 1;
    }
    found
}

/// Los hechos tal como salen de la narración, antes de elegir el sujeto.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Extracted {
    pub subjects: Vec<String>,
    pub objects: Vec<String>,
    pub attributes: Vec<FactAttribute>,
    pub place: Option<String>,
    pub absent: Vec<String>,
}

pub fn extract(narration: &str) -> Extracted {
    let mut out = Extracted::default();
    let mut seen: Vec<String> = Vec::new();
    let det_all = alternation(DETERMINERS);
    let det_place = alternation(
        &DETERMINERS
            .iter()
            .copied()
            .filter(|d| !matches!(*d, "su" | "sus"))
            .collect::<Vec<_>>(),
    );
    let prenominal = alternation(PRENOMINAL);
    let negation = alternation(NEGATION_VERBS);
    static RAW: OnceLock<Regex> = OnceLock::new();
    let raw_words = re(&RAW, "[A-Za-zÁÉÍÓÚÑáéíóúñ0-9]+");
    static ABSENT: OnceLock<[Regex; 3]> = OnceLock::new();
    let absent_res = ABSENT.get_or_init(|| {
        [
            Regex::new(&format!(r"\bsin (?:(?:{det_all}) )?([a-z]{{3,}})")),
            Regex::new(&format!(
                r"\bno (?:se )?(?:{negation}) (?:(?:{det_all}) )?([a-z]{{3,}})"
            )),
            Regex::new(&format!(r"\bni (?:(?:{det_all}) )?([a-z]{{3,}})")),
        ]
        .map(|r| r.expect("expresión de ausencias válida"))
    });
    static PLACES: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    let place_res = PLACES.get_or_init(|| {
        LOCATIVES
            .iter()
            .map(|prep| {
                (
                    *prep,
                    Regex::new(&format!(
                        r"\b{prep} (?:{det_place}) (?:(?:{prenominal}) )?([a-z0-9]{{3,}})"
                    ))
                    .expect("expresión de lugar válida"),
                )
            })
            .collect()
    });

    let mut add = |bucket: &mut Vec<String>, surface: &str, folded: &str| {
        let key = stem(folded);
        if !seen.contains(&key) && !NOT_FACTS.contains(&folded) {
            seen.push(key);
            bucket.push(surface.to_string());
        }
    };

    for sentence in sentences(narration) {
        let tokens = words(&sentence);
        let raw: Vec<&str> = raw_words.find_iter(&sentence).map(|m| m.as_str()).collect();
        // Con la misma cantidad de palabras se muestra la forma con tilde; si no, la plegada.
        let surface = |i: usize| -> String {
            if raw.len() == tokens.len() {
                raw[i].to_lowercase()
            } else {
                tokens[i].clone()
            }
        };
        let phrases = noun_phrases(&tokens);
        let heads: Vec<usize> = phrases.iter().map(|(j, _)| *j).collect();
        let first_is_name_or_det = raw
            .first()
            .is_none_or(|w| w.chars().next().is_some_and(char::is_uppercase))
            || tokens.first().is_some_and(|t| {
                DETERMINERS.contains(&t.as_str()) || NUMBERS.iter().any(|(w, _)| w == t)
            });
        for (n, (j, count)) in phrases.iter().enumerate() {
            let as_subject = n == 0 && first_is_name_or_det && *j <= 4;
            let bucket = if as_subject {
                &mut out.subjects
            } else {
                &mut out.objects
            };
            add(bucket, &surface(*j), &tokens[*j]);
            if let Some(count) = count {
                out.attributes.push(FactAttribute {
                    of: surface(*j),
                    kind: FactAttributeKind::Count,
                    value: count.to_string(),
                });
            }
        }
        // Nombre propio al inicio de la oración («Clara se detiene»).
        if let (Some(first_raw), Some(first)) = (raw.first(), tokens.first()) {
            let locative_text = fold(&LOCATIVES.join(" "));
            if first_raw.chars().next().is_some_and(char::is_uppercase)
                && !DETERMINERS.contains(&first.as_str())
                && !NOT_FACTS.contains(&first.as_str())
                && count_of(first).is_none()
                && !NUMBERS.iter().any(|(w, _)| w == first)
                && !matches!(
                    first.as_str(),
                    "no" | "sin" | "en" | "con" | "cuando" | "mientras" | "si"
                )
                && !heads.contains(&0)
                && tokens.len() > 1
                && first.chars().count() >= 3
                && !locative_text.contains(first.as_str())
            {
                add(&mut out.subjects, &surface(0), first);
            }
        }
        // Nombres propios dentro de la oración («... y Clara no se mueve»).
        for (i, word) in raw.iter().enumerate().skip(1) {
            let folded = fold(word);
            if word.chars().next().is_some_and(char::is_uppercase)
                && word.chars().count() >= 3
                && !NOT_FACTS.contains(&folded.as_str())
                && !DETERMINERS.contains(&folded.as_str())
                && i < tokens.len()
            {
                add(&mut out.subjects, &word.to_lowercase(), &folded);
            }
        }
        for (i, token) in tokens.iter().enumerate() {
            let kind = if COLORS.contains(&token.as_str()) {
                FactAttributeKind::Color
            } else if SIZES.contains(&token.as_str()) {
                FactAttributeKind::Size
            } else {
                continue;
            };
            let left = (i.saturating_sub(3)..i).rev().find(|j| heads.contains(j));
            let right = (i + 1..(i + 3).min(tokens.len())).find(|j| heads.contains(j));
            if let Some(target) = left.or(right) {
                out.attributes.push(FactAttribute {
                    of: surface(target),
                    kind,
                    value: surface(i),
                });
            }
        }
        let normalized = tokens.join(" ");
        if out.place.is_none() {
            for (_, regex) in place_res {
                if let Some(m) = regex.captures(&normalized) {
                    let noun = &m[1];
                    if !NON_PLACES.contains(&noun) && !NOT_FACTS.contains(&noun) {
                        // La forma con tilde, si la narración la trae.
                        out.place = Some(
                            tokens
                                .iter()
                                .position(|t| t == noun)
                                .map_or_else(|| noun.to_string(), surface),
                        );
                        break;
                    }
                }
            }
        }
        for regex in absent_res {
            for m in regex.captures_iter(&normalized) {
                let noun = &m[1];
                if !NOT_FACTS.contains(&noun)
                    && !PRENOMINAL.contains(&noun)
                    && !(noun.chars().count() >= 5
                        && (noun.ends_with("ar") || noun.ends_with("er") || noun.ends_with("ir")))
                {
                    let shown = tokens
                        .iter()
                        .position(|t| t == noun)
                        .map_or_else(|| noun.to_string(), surface);
                    if !out.absent.contains(&shown) {
                        out.absent.push(shown);
                    }
                }
            }
        }
    }
    // Lo negado no es sujeto ni objeto.
    let gone: Vec<String> = out.absent.iter().map(|a| stem(a)).collect();
    out.subjects.retain(|s| !gone.contains(&stem(s)));
    out.objects.retain(|o| !gone.contains(&stem(o)));
    out
}

/// ¿La palabra nombra un lugar o un paisaje (nunca un actor)? `extra` trae los lugares que ya conoce
/// el plano (memoria, lugar del propio plano).
pub fn is_place(word: &str, extra: &[&str]) -> bool {
    let key = stem(word);
    let head = words(word)
        .into_iter()
        .find(|w| !DETERMINERS.contains(&w.as_str()));
    PLACE_NOUNS
        .iter()
        .any(|p| head.as_deref().is_some_and(|h| stem(h) == stem(p)) || stem(p) == key)
        || extra.iter().any(|place| {
            let e = stem(place);
            !e.is_empty() && (e == key || head.as_deref().is_some_and(|h| stem(h) == e))
        })
}

const MAX_OBJECTS: usize = 6;
const MAX_ATTRIBUTES: usize = 6;
const MAX_ABSENT: usize = 4;
const CHANGES_CHARS: usize = 80;

/// La hoja de hechos de un plano. El sujeto es el primer sujeto de la narración que no es un lugar
/// ni algo negado. `previous` es la narración del plano anterior: lo nuevo respecto de ella va en
/// `cambia`. `known_places` son lugares ya conocidos del plano (memoria, lugar del director).
pub fn sheet(narration: &str, previous: Option<&str>, known_places: &[&str]) -> FactSheet {
    let now = extract(narration);
    let subject = now
        .subjects
        .iter()
        .find(|s| !is_place(s, known_places))
        .cloned();
    let place = now.place.clone();
    let subject_key = subject.as_deref().map(stem);
    let mut objects: Vec<String> = now
        .subjects
        .iter()
        .chain(&now.objects)
        .filter(|w| Some(stem(w)) != subject_key)
        .filter(|w| !place.as_deref().is_some_and(|p| stem(p) == stem(w)))
        .cloned()
        .collect();
    objects.truncate(MAX_OBJECTS);
    let mut attributes = now.attributes.clone();
    attributes.truncate(MAX_ATTRIBUTES);
    let mut absent = now.absent.clone();
    absent.truncate(MAX_ABSENT);
    let changes = previous.map(extract).and_then(|before| {
        let known: Vec<String> = before
            .subjects
            .iter()
            .chain(&before.objects)
            .chain(before.place.iter())
            .map(|w| stem(w))
            .collect();
        let new: Vec<&str> = subject
            .iter()
            .map(String::as_str)
            .chain(objects.iter().map(String::as_str))
            .chain(place.iter().map(String::as_str))
            .filter(|w| !known.contains(&stem(w)))
            .collect();
        (!new.is_empty()).then(|| {
            let text = format!("aparece {}", new.join(", "));
            text.chars().take(CHANGES_CHARS).collect::<String>()
        })
    });
    FactSheet {
        subject,
        action: None,
        objects,
        attributes,
        place,
        absent,
        changes,
    }
}

fn kind_label(kind: FactAttributeKind) -> &'static str {
    match kind {
        FactAttributeKind::Color => "color",
        FactAttributeKind::Count => "cantidad",
        FactAttributeKind::Size => "tamaño",
        FactAttributeKind::State => "estado",
    }
}

/// El texto que lee el director. Vacío si la hoja no tiene hechos.
pub fn render(sheet: &FactSheet) -> String {
    let mut parts = Vec::new();
    if let Some(subject) = &sheet.subject {
        parts.push(format!("sujeto: {subject}"));
    }
    if !sheet.objects.is_empty() {
        parts.push(format!("objetos: {}", sheet.objects.join(", ")));
    }
    if !sheet.attributes.is_empty() {
        let list: Vec<String> = sheet
            .attributes
            .iter()
            .map(|a| format!("{} {} {}", a.of, kind_label(a.kind), a.value))
            .collect();
        parts.push(format!("atributos: {}", list.join("; ")));
    }
    if let Some(place) = &sheet.place {
        parts.push(format!("lugar: {place}"));
    }
    if !sheet.absent.is_empty() {
        parts.push(format!(
            "ausentes (no mostrar): {}",
            sheet.absent.join(", ")
        ));
    }
    if let Some(changes) = &sheet.changes {
        parts.push(format!("cambia: {changes}"));
    }
    if parts.is_empty() {
        return String::new();
    }
    format!(
        "hechos del plano (de la narración): {}\n",
        parts.join(" · ")
    )
}
