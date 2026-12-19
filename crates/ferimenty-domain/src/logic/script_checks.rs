//! Validadores deterministas del guion (contrato v8): longitud por banda, cierre, protagonista
//! nombrado, gancho, metatexto e idioma. Funciones puras, sin E/S ni LLM. Todo ignora mayúsculas y
//! tildes y usa límites de palabra. Los números son valores de partida calibrados con las corridas
//! de `bench/twil/ronda5/`.

use crate::logic::llm_text::strip_sound_annotations;
use crate::logic::timeline::{WORDS_PER_SECOND, count_words};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Finding {
    pub code: String,
    pub message: String,
}

impl Finding {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// Banda de palabras de una duración objetivo (una sola constante de ritmo: `WORDS_PER_SECOND`).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct WordsBand {
    pub target: u32,
    /// Rango que se entrega al escritor (zona sin aviso).
    pub min: u32,
    pub max: u32,
    /// Fuera de este rango la longitud es un error.
    pub hard_min: u32,
    pub hard_max: u32,
}

pub fn words_band(duration_s: f32) -> WordsBand {
    let target = (duration_s * WORDS_PER_SECOND).round().max(1.0);
    let (min, max, hard_min, hard_max) = if duration_s <= 15.0 {
        (target - 6.0, target + 6.0, target - 12.0, target + 12.0)
    } else {
        (
            (target * 0.85).round(),
            (target * 1.15).round(),
            (target * 0.70).round(),
            (target * 1.30).round(),
        )
    };
    let u = |x: f32| x.max(1.0) as u32;
    WordsBand {
        target: target as u32,
        min: u(min),
        max: u(max),
        hard_min: u(hard_min),
        hard_max: u(hard_max),
    }
}

pub fn story_words_band(duration_s: f32, depth: Option<crate::StoryDepth>) -> WordsBand {
    let nominal = words_band(duration_s);
    let Some(depth) = depth else { return nominal };
    let (min, target, max) = match depth {
        crate::StoryDepth::Low => (82, 90, 98),
        crate::StoryDepth::Medium => (90, 100, 108),
        crate::StoryDepth::High => (98, 109, 116),
    };
    let words = |percent: u32| ((nominal.target * percent + 50) / 100).max(1);
    let min = words(min);
    WordsBand {
        min,
        target: words(target),
        max: words(max),
        hard_min: min,
        hard_max: nominal.hard_max,
    }
}

/// Un nombre propio candidato a protagonista.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct NameCandidate {
    pub name: String,
    pub count: u32,
    /// Posición (índice de palabra) de la primera aparición.
    pub first_word: u32,
    /// Posición de la última aparición.
    pub last_word: u32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct ScriptMeasures {
    pub words: u32,
    pub band: Option<WordsBand>,
    pub protagonist: Option<NameCandidate>,
    pub candidates: Vec<NameCandidate>,
    pub first_sentence_words: u32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct ScriptFindings {
    pub errors: Vec<Finding>,
    pub warnings: Vec<Finding>,
    pub measured: ScriptMeasures,
}

impl ScriptFindings {
    pub fn has_code(&self, code: &str) -> bool {
        self.errors
            .iter()
            .chain(&self.warnings)
            .any(|f| f.code == code)
    }

    /// Texto para el prompt de reescritura del escritor.
    pub fn as_prompt_lines(&self, include_warnings: bool) -> Vec<String> {
        self.errors
            .iter()
            .chain(self.warnings.iter().filter(|_| include_warnings))
            .map(|f| format!("- {}", f.message))
            .collect()
    }
}

// ---------- normalización ----------

/// Minúsculas sin tildes (conserva la eñe).
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            other => other,
        })
        .collect()
}

#[derive(Clone, Debug)]
struct Token {
    text: String,
    folded: String,
    index: u32,
    sentence_start: bool,
}

fn tokenize(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut gap = String::new();
    let mut current = String::new();
    let mut index = 0u32;
    let flush =
        |current: &mut String, gap: &mut String, tokens: &mut Vec<Token>, index: &mut u32| {
            if current.is_empty() {
                return;
            }
            let sentence_start = tokens.is_empty()
                || gap
                    .chars()
                    .any(|c| matches!(c, '.' | '?' | '!' | '…' | '\n' | '—' | ':'));
            tokens.push(Token {
                folded: fold(current),
                text: std::mem::take(current),
                index: *index,
                sentence_start,
            });
            *index += 1;
            gap.clear();
        };
    for c in text.chars() {
        if c.is_alphabetic() || (c == '\'' && !current.is_empty()) {
            current.push(c);
        } else {
            flush(&mut current, &mut gap, &mut tokens, &mut index);
            gap.push(c);
        }
    }
    flush(&mut current, &mut gap, &mut tokens, &mut index);
    tokens
}

const STOP_CAPITALIZED: &[&str] = &[
    // artículos, preposiciones, conjunciones, pronombres
    "el",
    "la",
    "los",
    "las",
    "un",
    "una",
    "unos",
    "unas",
    "lo",
    "al",
    "del",
    "de",
    "en",
    "con",
    "por",
    "para",
    "sin",
    "sobre",
    "entre",
    "hacia",
    "desde",
    "hasta",
    "tras",
    "ante",
    "bajo",
    "segun",
    "contra",
    "y",
    "e",
    "o",
    "u",
    "ni",
    "pero",
    "sino",
    "aunque",
    "porque",
    "pues",
    "que",
    "como",
    "cuando",
    "donde",
    "mientras",
    "si",
    "no",
    "ya",
    "yo",
    "tu",
    "usted",
    "el",
    "ella",
    "ello",
    "nosotros",
    "ellos",
    "ellas",
    "mi",
    "mis",
    "su",
    "sus",
    "este",
    "esta",
    "esto",
    "estos",
    "estas",
    "ese",
    "esa",
    "eso",
    "esos",
    "esas",
    "aquel",
    "aquella",
    "aquello",
    "cada",
    "todo",
    "toda",
    "todos",
    "todas",
    "nadie",
    "nada",
    "algo",
    "alguien",
    "otro",
    "otra",
    "otros",
    "otras",
    "mas",
    "menos",
    "muy",
    "tan",
    "tanto",
    "tambien",
    "ademas",
    "luego",
    "entonces",
    "despues",
    "antes",
    "ahora",
    "hoy",
    "ayer",
    "manana",
    "siempre",
    "nunca",
    "jamas",
    "aqui",
    "alli",
    "alla",
    "asi",
    "solo",
    "sola",
    "quien",
    "quienes",
    "cual",
    "cuales",
    "cuyo",
    "cuya",
    "tal",
    "hubo",
    "habia",
    "era",
    "fue",
    "son",
    "eran",
    "hay",
    "tiene",
    "pero",
    "primero",
    "segundo",
    "tercero",
    "finalmente",
    "mientras",
    "durante",
    "despues",
    "quiza",
    "quizas",
    "tal",
    "vez",
    "dos",
    "tres",
    "cuatro",
    "cinco",
    "seis",
    "siete",
    "ocho",
    "nueve",
    "diez",
    "uno",
    "una",
    "hola",
    "gracias",
    "vamos",
    "mira",
    "oye",
    "claro",
    "bueno",
    "aun",
    "apenas",
    "casi",
    "incluso",
    "acaso",
    "sin",
    "embargo",
    "mismo",
    "misma",
    "otro",
    // días y meses
    "lunes",
    "martes",
    "miercoles",
    "jueves",
    "viernes",
    "sabado",
    "domingo",
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
    "dios",
    "navidad",
];

fn is_stop(folded: &str) -> bool {
    STOP_CAPITALIZED.contains(&folded) || folded.ends_with("mente")
}

fn is_capitalized_name(text: &str) -> bool {
    let mut chars = text.chars();
    let (Some(first), rest) = (chars.next(), chars) else {
        return false;
    };
    first.is_uppercase()
        && text.chars().count() >= 3
        && rest.clone().all(|c| c.is_lowercase() || c == '\'')
}

/// Candidatos a nombre propio: capitalizados fuera de inicio de frase, o repetidos al menos tres
/// veces aunque inicien frase. Ordenados por apariciones (y por primera aparición).
pub fn name_candidates(text: &str) -> Vec<NameCandidate> {
    let tokens = tokenize(text);
    let mut map: Vec<(String, NameCandidate, u32)> = Vec::new();
    for t in &tokens {
        if !is_capitalized_name(&t.text) || is_stop(&t.folded) {
            continue;
        }
        if let Some((_, cand, mid)) = map.iter_mut().find(|(k, _, _)| *k == t.folded) {
            cand.count += 1;
            cand.last_word = t.index;
            if !t.sentence_start {
                *mid += 1;
            }
        } else {
            map.push((
                t.folded.clone(),
                NameCandidate {
                    name: t.text.clone(),
                    count: 1,
                    first_word: t.index,
                    last_word: t.index,
                },
                u32::from(!t.sentence_start),
            ));
        }
    }
    let mut out: Vec<NameCandidate> = map
        .into_iter()
        .filter(|(_, c, mid)| *mid >= 1 || c.count >= 3)
        .map(|(_, c, _)| c)
        .collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then(a.first_word.cmp(&b.first_word)));
    out
}

/// Número de apariciones (palabra completa, sin tildes ni mayúsculas) de `name` en `text`.
pub fn count_name(text: &str, name: &str) -> u32 {
    let wanted = fold(name.trim());
    if wanted.is_empty() {
        return 0;
    }
    let parts: Vec<&str> = wanted.split_whitespace().collect();
    let tokens = tokenize(text);
    if parts.len() == 1 {
        return tokens.iter().filter(|t| t.folded == parts[0]).count() as u32;
    }
    tokens
        .windows(parts.len())
        .filter(|w| w.iter().zip(&parts).all(|(t, p)| t.folded == *p))
        .count() as u32
}

const NAME_STOP_WORDS: &[&str] = &[
    "de", "del", "la", "las", "el", "los", "y", "en", "un", "una",
];

/// ¿Aparece el nombre (de personaje o lugar) en el texto? Basta una palabra significativa del
/// nombre (3 letras o más, sin artículos): «Faro de la isla Norte» se verifica con «faro».
pub fn name_in_text(text: &str, name: &str) -> bool {
    let folded = fold(name);
    let words: Vec<&str> = folded
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| w.chars().count() >= 3 && !NAME_STOP_WORDS.contains(w))
        .collect();
    if words.is_empty() {
        return false;
    }
    let tokens = tokenize(text);
    words.iter().any(|w| tokens.iter().any(|t| t.folded == *w))
}

fn edit_distance_one(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a == b || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let (short, long) = if a.len() <= b.len() {
        (&a, &b)
    } else {
        (&b, &a)
    };
    if short.len() == long.len() {
        return short.iter().zip(long).filter(|(x, y)| x != y).count() == 1;
    }
    (0..long.len()).any(|skip| {
        long.iter()
            .enumerate()
            .filter(|(i, _)| *i != skip)
            .map(|(_, c)| c)
            .eq(short.iter())
    })
}

// ---------- gancho ----------

const FORBIDDEN_OPENINGS: &[&str] = &[
    "habia una vez",
    "erase una vez",
    "hoy vamos a",
    "esta es la historia de",
    "te voy a contar",
    "hola",
    "bienvenid",
    "en un lugar",
    "era una",
];

const TENSION_ROOTS: &[&str] = &[
    "miedo",
    "secreto",
    "desaparec",
    "ultimo",
    "ultima",
    "nadie",
    "mentira",
    "peligro",
    "muert",
    "morir",
    "sangre",
    "traicion",
    "huir",
    "huy",
    "escond",
    "amenaz",
    "grit",
    "oscur",
    "noche",
    "sombra",
    "prohib",
    "culpa",
    "descubr",
    "error",
    "perdi",
    "perder",
    "tiempo",
    "ultimatum",
    "alarma",
    "encontr",
    "abandon",
    "robo",
    "robar",
    "fuego",
    "tormenta",
    "veneno",
    "trampa",
    "locura",
    "terror",
    "susurr",
    "nunca",
    "jamas",
    "mintio",
    "sabia",
    "habia",
    "extrano",
    "sono",
    "llam",
    "puerta",
    "carta",
    "mensaje",
    "foto",
    "ruido",
];

fn first_sentence(text: &str) -> (String, String) {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !(l.starts_with('[') && l.ends_with(']')))
        .collect();
    let joined = lines.join(" ");
    let mut first = String::new();
    let mut second = String::new();
    let mut in_first = true;
    let chars: Vec<char> = joined.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        let target = if in_first { &mut first } else { &mut second };
        target.push(*c);
        if matches!(c, '.' | '?' | '!' | '…')
            && chars
                .get(i + 1)
                .is_none_or(|n| n.is_whitespace() || "»\"”)".contains(*n))
        {
            if in_first {
                in_first = false;
            } else {
                break;
            }
        }
    }
    (first.trim().to_string(), second.trim().to_string())
}

fn starts_with_opening(folded_text: &str) -> Option<&'static str> {
    let t = folded_text.trim_start_matches(|c: char| !c.is_alphanumeric());
    FORBIDDEN_OPENINGS.iter().copied().find(|p| {
        t.starts_with(p)
            && (p.ends_with("id")
                || t[p.len()..]
                    .chars()
                    .next()
                    .is_none_or(|c| !c.is_alphabetic()))
    })
}

fn has_hook_signal(sentences: &str) -> bool {
    let folded = fold(sentences);
    sentences.contains('?')
        || sentences.chars().any(|c| c.is_ascii_digit())
        || TENSION_ROOTS.iter().any(|root| {
            folded
                .split(|c: char| !c.is_alphabetic())
                .any(|w| w.starts_with(root))
        })
}

// ---------- idioma ----------

const SPANISH_FUNCTION_WORDS: &[&str] = &[
    "el", "la", "los", "las", "un", "una", "de", "del", "que", "y", "en", "a", "con", "por",
    "para", "se", "su", "sus", "lo", "al", "no", "es", "era", "le", "les", "me", "mi", "te", "ya",
    "pero", "como", "mas", "si", "este", "esta", "eso", "o", "sin", "sobre", "entre",
];

const ENGLISH_FUNCTION_WORDS: &[&str] = &[
    "the", "a", "an", "of", "to", "and", "or", "in", "on", "at", "with", "for", "from", "as",
    "but", "if", "is", "are", "was", "were", "he", "she", "it", "they", "we", "you", "her", "his",
    "their", "its", "not", "then", "that", "this", "when", "before", "after",
];

// ---------- validador principal ----------

/// Valida un guion contra la duración objetivo. `suggested_name` es un nombre dado en la idea.
pub fn check_script(text: &str, duration_s: f32, suggested_name: Option<&str>) -> ScriptFindings {
    check_script_with_band(text, words_band(duration_s), suggested_name)
}

pub fn check_script_with_band(
    text: &str,
    band: WordsBand,
    suggested_name: Option<&str>,
) -> ScriptFindings {
    check_script_with_language(text, band, suggested_name, "es")
}

pub fn check_script_with_language(
    text: &str,
    band: WordsBand,
    suggested_name: Option<&str>,
    language: &str,
) -> ScriptFindings {
    let mut out = ScriptFindings::default();
    let narration = strip_sound_annotations(text);
    let words = count_words(&narration) as u32;
    out.measured.words = words;
    out.measured.band = Some(band);

    // Longitud
    if words < band.hard_min {
        out.errors.push(Finding::new(
            "script_length_short",
            format!(
                "el guion tiene {words} palabras. Añade unas {} palabras hasta llegar a {} (banda {}–{}). Desarrolla con una acción, su motivo o su consecuencia. Conserva el desenlace y evita repetir la premisa",
                band.target - words, band.target, band.min, band.max
            ),
        ));
    } else if words > band.hard_max {
        out.errors.push(Finding::new(
            "script_length_long",
            format!(
                "el guion tiene {words} palabras y debe tener entre {} y {}: recorta lo accesorio y conserva el final",
                band.min, band.max
            ),
        ));
    } else if words < band.min || words > band.max {
        out.warnings.push(Finding::new(
            "script_length_out_of_band",
            format!(
                "el guion tiene {words} palabras; lo ideal es entre {} y {}",
                band.min, band.max
            ),
        ));
    }

    // Cierre no truncado
    let trimmed = narration.trim_end();
    if !trimmed.ends_with(['.', '?', '!', '…', '»', '"', '”']) {
        out.errors.push(Finding::new(
            "truncado",
            "el guion no termina en una oración completa: cierra la historia con una frase final",
        ));
    } else if narration
        .split("\n\n")
        .last()
        .is_some_and(|p| count_words(p) < 4)
        && words >= 40
    {
        out.warnings.push(Finding::new(
            "cierre_corto",
            "el último párrafo es muy corto",
        ));
    }

    // Protagonista: entre los nombres con suficientes menciones, el que se presenta primero (o el
    // que da la idea). Así un personaje secundario más mencionado no desplaza al protagonista.
    let candidates = name_candidates(&narration);
    let total_tokens = tokenize(&narration).len().max(1) as u32;
    let min_mentions = if words < 90 { 2 } else { 3 };
    let qualified: Vec<&NameCandidate> = candidates
        .iter()
        .filter(|c| c.count >= min_mentions)
        .collect();
    let protagonist = suggested_name
        .and_then(|name| {
            qualified
                .iter()
                .find(|c| fold(&c.name) == fold(name.trim()))
                .copied()
        })
        .or_else(|| {
            qualified
                .iter()
                .min_by(|a, b| a.first_word.cmp(&b.first_word).then(b.count.cmp(&a.count)))
                .copied()
        })
        .cloned();
    match &protagonist {
        Some(p) => {
            if p.first_word > 40 {
                out.errors.push(Finding::new(
                    "sin_protagonista_nombrado",
                    format!(
                        "el protagonista «{}» aparece por primera vez en la palabra {}: nómbralo en las primeras 30 palabras",
                        p.name, p.first_word
                    ),
                ));
            } else if p.first_word > 30 {
                out.warnings.push(Finding::new(
                    "script_no_protagonist",
                    format!("el protagonista «{}» entra tarde (palabra {})", p.name, p.first_word),
                ));
            }
            if p.last_word * 4 < total_tokens * 3 {
                out.warnings.push(Finding::new(
                    "protagonista_ausente_final",
                    format!("«{}» no aparece en el último cuarto del guion", p.name),
                ));
            }
        }
        None => out.errors.push(Finding::new(
            "sin_protagonista_nombrado",
            format!(
                "falta un protagonista con nombre propio que se nombre al menos {min_mentions} veces (el primer nombre en las primeras 30 palabras)"
            ),
        )),
    }
    let recurring: Vec<&NameCandidate> = candidates.iter().filter(|c| c.count >= 2).collect();
    for (i, a) in recurring.iter().enumerate() {
        for b in &recurring[i + 1..] {
            let (fa, fb) = (fold(&a.name), fold(&b.name));
            let prefix = |s: &str| s.chars().take(3).collect::<String>();
            if prefix(&fa) == prefix(&fb) && edit_distance_one(&fa, &fb) {
                out.warnings.push(Finding::new(
                    "nombre_variante",
                    format!(
                        "«{}» y «{}» parecen el mismo nombre escrito distinto",
                        a.name, b.name
                    ),
                ));
            }
        }
    }

    // Gancho
    let (first, second) = first_sentence(&narration);
    let first_words = count_words(&first) as u32;
    out.measured.first_sentence_words = first_words;
    if let Some(opening) = starts_with_opening(&fold(&first)) {
        out.errors.push(Finding::new(
            "gancho_prohibido",
            format!("el guion abre con «{opening}…»: empieza con una pregunta, un peligro o una sorpresa"),
        ));
    }
    // Una primera frase larga solo avisa (medido: reescribir por esto empeoraba el protagonista).
    if first_words > 22 || (first_words < 4 && words > 0) {
        out.warnings.push(Finding::new(
            "script_hook_weak",
            format!("la primera frase tiene {first_words} palabras: debe tener entre 8 y 22"),
        ));
    }
    if !has_hook_signal(&format!("{first} {second}")) {
        out.warnings.push(Finding::new(
            "script_hook_weak",
            "la primera frase no plantea una pregunta, un peligro ni una sorpresa",
        ));
    }

    // Metatexto y formato
    for line in text.lines() {
        let t = line.trim();
        let f = fold(t);
        let meta = t.starts_with(['#', '•'])
            || t.starts_with("- ")
            || t.starts_with("* ")
            || t.starts_with("**")
            || f.starts_with("nota:")
            || f.starts_with("nota ")
            || f.starts_with("revision")
            || f.starts_with("cambios")
            || f.starts_with("guion:")
            || f.starts_with("titulo:")
            || f.contains("he cambiado")
            || f.contains("he reescrito");
        if meta {
            out.errors.push(Finding::new(
                "metatexto",
                format!(
                    "quita el texto que no se narra: «{}»",
                    t.chars().take(50).collect::<String>()
                ),
            ));
            break;
        }
    }
    if text.lines().any(|l| {
        let t = l.trim();
        t.contains('[') && !(t.starts_with('[') && t.ends_with(']'))
    }) {
        // Aviso, no error: el programa quita los corchetes antes de narrar (medido: reescribir por
        // esto costaba una ronda del escritor sin mejorar la historia).
        out.warnings.push(Finding::new(
            "corchetes_en_linea",
            "los efectos de sonido entre corchetes van en su propia línea, nunca dentro de una frase",
        ));
    }

    // La proporción de palabras funcionales es un aviso, no una prueba de idioma.
    let language = language.split(['-', '_']).next().unwrap_or_default();
    let pattern = match language {
        "es" => Some((
            SPANISH_FUNCTION_WORDS,
            25,
            "el texto no parece estar en español",
        )),
        "en" => Some((
            ENGLISH_FUNCTION_WORDS,
            18,
            "the text does not appear to be in English",
        )),
        _ => None,
    };
    let all = tokenize(&narration);
    if let Some((function_words, minimum, message)) = pattern
        && all.len() >= 20
    {
        let function = all
            .iter()
            .filter(|t| function_words.contains(&t.folded.as_str()))
            .count();
        if function * 100 < all.len() * minimum {
            out.warnings.push(Finding::new("idioma", message));
        }
    }

    out.measured.candidates = candidates.into_iter().take(5).collect();
    out.measured.protagonist = protagonist;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "¿Quién dejó la linterna encendida en el faro vacío? Marta lo supo en cuanto subió la escalera de caracol, porque ella era la única guardiana de la isla Norte. \
        Marta tocó el cristal todavía caliente y sintió miedo, porque alguien había entrado esa noche. Tomás, el pescador, le había advertido que no subiera sola, pero ella nunca pedía ayuda. \
        En la cima encontró una carta sin firma y una puerta que daba al acantilado. Marta decidió abrirla y el viento le apagó la linterna. \
        Entonces oyó la voz de Tomás gritando desde el muelle, y comprendió que el intruso era su propio miedo. Bajó despacio, encendió el faro con las manos temblando y esa noche ningún barco se perdió.";

    #[test]
    fn band_uses_the_single_pace_constant() {
        let b = words_band(60.0);
        assert_eq!(b.target, (60.0 * WORDS_PER_SECOND).round() as u32);
        assert_eq!((b.target, b.min, b.max), (162, 138, 186));
        assert_eq!((b.hard_min, b.hard_max), (113, 211));
        let short = words_band(10.0);
        assert_eq!((short.hard_min, short.hard_max), (15, 39));
    }

    #[test]
    fn narrative_depth_uses_ordered_targets_inside_the_duration_budget() {
        use crate::StoryDepth::{High, Low, Medium};

        for seconds in [10.0, 30.0, 60.0, 180.0] {
            let nominal = words_band(seconds);
            let [brief, balanced, deep] =
                [Low, Medium, High].map(|depth| story_words_band(seconds, Some(depth)));
            assert_eq!(story_words_band(seconds, None), nominal);
            assert!(brief.target < balanced.target && balanced.target < deep.target);
            for band in [brief, balanced, deep] {
                assert_eq!(band.hard_min, band.min);
                assert_eq!(band.hard_max, nominal.hard_max);
                assert!(
                    band.min <= band.target && band.target <= band.max && band.max <= band.hard_max
                );
            }
        }
    }

    #[test]
    fn thirty_second_story_of_330_words_is_a_length_error() {
        let text = format!(
            "{GOOD} {}",
            "Marta caminó despacio por el faro. ".repeat(40)
        );
        assert!(count_words(&text) > 300);
        let f = check_script(&text, 30.0, None);
        assert!(f.has_code("script_length_long"), "{f:?}");
        assert!(f.errors.iter().any(|e| e.message.contains("entre 69 y 93")));
    }

    #[test]
    fn a_well_formed_story_passes() {
        let f = check_script(GOOD, 60.0, None);
        assert!(f.errors.is_empty(), "{:?}", f.errors);
        assert_eq!(f.measured.protagonist.as_ref().unwrap().name, "Marta");
    }

    #[test]
    fn once_upon_a_time_is_a_hook_error() {
        let text = GOOD.replace(
            "¿Quién dejó la linterna encendida en el faro vacío?",
            "Había una vez un faro en una isla lejana",
        );
        let f = check_script(&text, 60.0, None);
        assert!(f.has_code("gancho_prohibido"), "{f:?}");
    }

    #[test]
    fn a_story_without_a_proper_name_has_no_protagonist() {
        let text = "¿Qué ocultaba el desván de la casa vieja? La niña subió despacio y encontró una caja \
            llena de cartas. La niña leyó la primera y sintió miedo, porque nadie le había contado esa historia. \
            Al final guardó la caja y bajó a cenar con una sonrisa extraña. Nunca volvió a preguntar por el desván.";
        let f = check_script(text, 30.0, None);
        assert!(f.has_code("sin_protagonista_nombrado"), "{f:?}");
    }

    #[test]
    fn a_late_protagonist_is_an_error_and_a_given_name_is_preferred() {
        let filler = "El viento sopla sobre la costa y la noche cae despacio sobre el mar y los barcos que vuelven ".repeat(3);
        let text = format!(
            "¿Qué pasó esa noche? {filler}. Entonces Marta abrió la puerta. Marta miró. Marta corrió."
        );
        let f = check_script(&text, 60.0, None);
        assert!(f.has_code("sin_protagonista_nombrado"), "{f:?}");
        // La sugerida por la idea gana si cumple las menciones; si no, manda quien se presenta primero.
        let g = check_script(GOOD, 60.0, Some("marta"));
        assert_eq!(g.measured.protagonist.as_ref().unwrap().name, "Marta");
        let text = format!(
            "Lía abrió la puerta del faro. Lía subió, y Lía miró el mar. {}",
            "Luego Tomás gritó y Tomás corrió y Tomás cayó, y el viento sopló sobre la costa y la noche cayó despacio sobre el mar. ".repeat(3)
        );
        let h = check_script(&text, 60.0, None);
        assert_eq!(h.measured.protagonist.as_ref().unwrap().name, "Lía");
    }

    #[test]
    fn marta_and_martha_warn_about_a_variant() {
        let text = format!("{GOOD} Luego Martha sonrió y Martha se fue.");
        let f = check_script(&text, 60.0, None);
        assert!(f.has_code("nombre_variante"), "{f:?}");
    }

    #[test]
    fn an_unfinished_story_is_truncated() {
        let text = GOOD.trim_end_matches('.').to_string() + " y al fin";
        let f = check_script(&text, 60.0, None);
        assert!(f.has_code("truncado"), "{f:?}");
    }

    #[test]
    fn meta_text_and_inline_sound_notes_are_errors() {
        let f = check_script(
            &format!("{GOOD}\n\nNota: he cambiado el final."),
            60.0,
            None,
        );
        assert!(f.has_code("metatexto"), "{f:?}");
        let g = check_script(
            &GOOD.replace("Marta tocó", "[sonido: viento] Marta tocó"),
            60.0,
            None,
        );
        assert!(g.has_code("corchetes_en_linea"), "{g:?}");
        let ok = check_script(&format!("[sonido: viento]\n{GOOD}"), 60.0, None);
        assert!(!ok.has_code("corchetes_en_linea") && !ok.has_code("metatexto"));
    }

    #[test]
    fn candidates_ignore_sentence_starters_and_months() {
        let c = name_candidates(
            "Entonces llegó. Entonces cayó. Entonces corrió. En Marzo vio a Lía. Lía rió.",
        );
        let names: Vec<&str> = c.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["Lía"]);
    }

    #[test]
    fn name_matching_ignores_accents_and_case() {
        assert_eq!(
            count_name("TOMÁS dijo: tomas el camino. Tomás rio.", "Tomás"),
            3
        );
        assert!(name_in_text(
            "Subió al faro blanco.",
            "Faro de la isla Norte"
        ));
        assert!(!name_in_text("Subió a la torre.", "Faro de la isla Norte"));
    }

    #[test]
    fn english_project_checks_english_instead_of_spanish() {
        let english = "When Nora found the compass, she followed the river and opened a box. In the box was a map with a note that told her to look for the bridge.";
        let band = words_band(30.0);
        assert!(
            !check_script_with_language(english, band, Some("Nora"), "en-US").has_code("idioma")
        );
        assert!(check_script_with_language(GOOD, band, Some("Marta"), "en").has_code("idioma"));
    }

    #[test]
    fn non_spanish_text_warns() {
        let text = "Where was Marta going that night? Marta walked along the river and Marta thought about the letter she had found behind the old clock in the empty house on the hill.";
        let f = check_script(text, 30.0, None);
        assert!(f.has_code("idioma"), "{f:?}");
    }
}
