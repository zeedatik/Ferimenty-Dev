//! Validadores deterministas del guion (contrato v8): longitud por banda, cierre, protagonista
//! nombrado, gancho, metatexto e idioma. Funciones puras, sin E/S ni LLM. Todo ignora mayúsculas y
//! tildes y usa límites de palabra. Los números son valores de partida calibrados con las corridas
//! de `bench/twil/ronda5/`.

use crate::logic::llm_text::strip_sound_annotations;
use crate::logic::timeline::{BRIEF_BELOW_SEG, WORDS_PER_SECOND, count_words};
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
    /// Video breve: no se exige protagonista con nombre ni arco (`BRIEF_BELOW_SEG`).
    #[serde(default)]
    pub brief: bool,
}

pub fn words_band(duration_s: f32) -> WordsBand {
    band_for(duration_s, duration_s < BRIEF_BELOW_SEG)
}

fn band_for(duration_s: f32, brief: bool) -> WordsBand {
    let target = (duration_s * WORDS_PER_SECOND).round().max(1.0);
    let (min, max, hard_min, hard_max) = if duration_s <= 15.0 {
        // Márgenes proporcionales: unas palabras de más doblan un video de 5 s. El mínimo deja
        // al menos tres palabras para cada una de las tres imágenes.
        (
            (target * 0.80).floor().max(9.0),
            (target * 1.20).ceil(),
            (target * 0.65).floor().max(6.0),
            (target * 1.35).ceil(),
        )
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
        brief,
    }
}

pub fn story_words_band(duration_s: f32, depth: Option<crate::StoryDepth>) -> WordsBand {
    graded(words_band(duration_s), depth)
}

/// Banda de un video que DURA `final_s` segundos con la voz acelerada `pace` veces: hay que escribir
/// las palabras de `final_s * pace` segundos de voz. Lo breve se decide por la duración final.
pub fn paced_words_band(final_s: f32, pace: f32, depth: Option<crate::StoryDepth>) -> WordsBand {
    graded(band_for(final_s * pace, final_s < BRIEF_BELOW_SEG), depth)
}

pub fn project_words_band(p: &crate::Project) -> WordsBand {
    paced_words_band(
        p.duracion_objetivo_seg,
        p.ajustes.video_pace(),
        p.ajustes.profundidad_historia,
    )
}

fn graded(nominal: WordsBand, depth: Option<crate::StoryDepth>) -> WordsBand {
    // En un video breve no hay sitio para graduar la profundidad del relato.
    let Some(depth) = depth.filter(|_| !nominal.brief) else {
        return nominal;
    };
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
        brief: false,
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
                "el guion tiene {words} palabras y debe tener entre {} y {}: sobran al menos {}. Quita frases completas, las que repiten o solo adornan; conserva quién hace qué y el final; no reescribas ni añadas frases",
                band.min,
                band.max,
                words.saturating_sub(band.max)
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
        _ if band.brief => {}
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
    if !band.brief && (first_words > 22 || (first_words < 4 && words > 0)) {
        out.warnings.push(Finding::new(
            "script_hook_weak",
            format!("la primera frase tiene {first_words} palabras: debe tener entre 8 y 22"),
        ));
    }
    if !band.brief && !has_hook_signal(&format!("{first} {second}")) {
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

// ---------- recorte de red de seguridad ----------

/// Palabras de la idea que no identifican de qué trata.
const IDEA_FILLER: &[&str] = &[
    "about",
    "algo",
    "cada",
    "como",
    "cuando",
    "cuenta",
    "desde",
    "documental",
    "donde",
    "entre",
    "esta",
    "este",
    "from",
    "hace",
    "hacia",
    "hasta",
    "historia",
    "para",
    "pero",
    "porque",
    "sobre",
    "that",
    "this",
    "tiene",
    "video",
    "with",
];

/// Abreviaturas cuyo punto no cierra una frase.
const ABBREVIATIONS: &[&str] = &[
    "dr", "dra", "etc", "mr", "mrs", "sr", "sra", "srta", "st", "ud", "uds",
];

/// Frases completas de un párrafo, sin el resto que no termina en puntuación.
fn sentences(paragraph: &str) -> Vec<String> {
    split_sentences(paragraph).0
}

/// Frases completas y, aparte, el resto sin puntuación final. No se corta dentro de una cita.
pub(crate) fn split_sentences(paragraph: &str) -> (Vec<String>, String) {
    let chars: Vec<char> = paragraph.chars().collect();
    let mut out = Vec::new();
    let (mut start, mut i) = (0, 0);
    let (mut angled, mut open) = (0i32, false);
    let quote = |c: char, angled: &mut i32, open: &mut bool| match c {
        '«' | '“' => *angled += 1,
        '»' | '”' => *angled -= 1,
        '"' => *open = !*open,
        _ => {}
    };
    while i < chars.len() {
        let c = chars[i];
        quote(c, &mut angled, &mut open);
        i += 1;
        if !matches!(c, '.' | '?' | '!' | '…') {
            continue;
        }
        while i < chars.len() && matches!(chars[i], '.' | '?' | '!' | '…' | '»' | '”' | '"' | ')')
        {
            quote(chars[i], &mut angled, &mut open);
            i += 1;
        }
        if angled > 0 || open || chars.get(i).is_some_and(|n| !n.is_whitespace()) {
            continue;
        }
        if chars[i..]
            .iter()
            .find(|n| !n.is_whitespace())
            .is_some_and(|n| n.is_lowercase())
        {
            continue;
        }
        let sentence: String = chars[start..i].iter().collect();
        let last = sentence.split_whitespace().next_back().unwrap_or_default();
        if c == '.' && ABBREVIATIONS.contains(&fold(last.trim_end_matches('.')).as_str()) {
            continue;
        }
        out.push(sentence.split_whitespace().collect::<Vec<_>>().join(" "));
        start = i;
    }
    let rest: String = chars[start..].iter().collect();
    (out, rest.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn words_of(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(fold)
        .collect()
}

/// Acorta un guion que pasa el límite duro conservando frases completas, sin reescribir nada.
/// Primero las que nombran lo que pide la idea y después las del principio; en un video no breve se
/// reserva además la frase de cierre. `None` si no hace falta o si no se puede recortar sin perder
/// el sujeto o buena parte de lo que pide la idea (entonces solo cabe avisar).
pub fn trim_to_band(text: &str, idea: &str, band: WordsBand) -> Option<String> {
    let narration = strip_sound_annotations(text);
    let limit = band.hard_max as usize;
    if count_words(&narration) <= limit {
        return None;
    }
    let mut all: Vec<(usize, String)> = Vec::new();
    for (paragraph, block) in narration.split("\n\n").enumerate() {
        all.extend(sentences(block).into_iter().map(|s| (paragraph, s)));
    }
    let mut stems: Vec<String> = Vec::new();
    for word in words_of(idea) {
        let length = word.chars().count();
        if length < 4 || IDEA_FILLER.contains(&word.as_str()) {
            continue;
        }
        let stem: String = word.chars().take((length - 1).min(5)).collect();
        if !stems.contains(&stem) {
            stems.push(stem);
        }
    }
    let covers: Vec<Vec<usize>> = all
        .iter()
        .map(|(_, sentence)| {
            let words = words_of(sentence);
            (0..stems.len())
                .filter(|&k| words.iter().any(|w| w.starts_with(&stems[k])))
                .collect()
        })
        .collect();
    let mut coverable: Vec<usize> = covers.iter().flatten().copied().collect();
    coverable.sort_unstable();
    coverable.dedup();
    // El primer dato de la idea que el guion nombra hace de sujeto.
    let subject = coverable.first().copied();

    let lengths: Vec<usize> = all.iter().map(|(_, s)| count_words(s)).collect();
    let mut taken = vec![false; all.len()];
    let mut used = 0;
    let mut covered: Vec<usize> = Vec::new();
    let take = |i: usize, used: &mut usize, covered: &mut Vec<usize>| {
        *used += lengths[i];
        for &k in &covers[i] {
            if !covered.contains(&k) {
                covered.push(k);
            }
        }
    };
    if !band.brief {
        let last = all.len().checked_sub(1)?;
        if lengths[last] > limit {
            return None;
        }
        take(last, &mut used, &mut covered);
        taken[last] = true;
    }
    loop {
        let gain = |i: usize| covers[i].iter().filter(|k| !covered.contains(k)).count();
        let next = (0..all.len())
            .filter(|&i| !taken[i] && used + lengths[i] <= limit && gain(i) > 0)
            .max_by_key(|&i| (gain(i), std::cmp::Reverse(i)));
        let Some(i) = next else { break };
        take(i, &mut used, &mut covered);
        taken[i] = true;
    }
    for i in 0..all.len() {
        if taken[i] {
            continue;
        }
        if used + lengths[i] > limit {
            break;
        }
        take(i, &mut used, &mut covered);
        taken[i] = true;
    }

    if used == 0
        || used < (band.hard_min as usize * 2 / 3).max(3)
        || subject.is_some_and(|k| !covered.contains(&k))
        || covered.len() * 2 < coverable.len()
    {
        return None;
    }
    let mut out = String::new();
    let mut previous = None;
    for ((paragraph, sentence), _) in all.iter().zip(taken).filter(|(_, taken)| *taken) {
        if let Some(previous) = previous {
            out.push_str(if previous == paragraph { " " } else { "\n\n" });
        }
        out.push_str(sentence);
        previous = Some(paragraph);
    }
    Some(out)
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
        assert_eq!((short.hard_min, short.hard_max), (17, 37));
    }

    #[test]
    fn brief_bands_fit_the_duration_and_long_ones_do_not_change() {
        for (seconds, expected) in [
            (5.0, (14, 11, 17, 9, 19)),
            (8.0, (22, 17, 27, 14, 30)),
            (10.0, (27, 21, 33, 17, 37)),
            (20.0, (54, 46, 62, 38, 70)),
            (30.0, (81, 69, 93, 57, 105)),
            (60.0, (162, 138, 186, 113, 211)),
        ] {
            let b = words_band(seconds);
            assert_eq!(
                (b.target, b.min, b.max, b.hard_min, b.hard_max),
                expected,
                "{seconds}"
            );
            assert_eq!(b.brief, seconds < 30.0);
        }
    }

    #[test]
    fn the_band_compensates_the_pace_and_brief_follows_the_final_duration() {
        use crate::logic::timeline::{BASE_VIDEO_PACE, MAX_USER_SPEED, video_pace};
        assert_eq!(video_pace(None), 1.0);
        assert_eq!(video_pace(Some(1.0)), BASE_VIDEO_PACE);
        assert!((video_pace(Some(1.2)) - 1.38).abs() < 1e-6);
        assert!(video_pace(Some(MAX_USER_SPEED)) <= 1.5);
        // Un 1,35 guardado antes se limita al máximo actual.
        assert_eq!(video_pace(Some(1.35)), video_pace(Some(MAX_USER_SPEED)));
        assert_eq!(paced_words_band(60.0, 1.0, None), words_band(60.0));
        for (seconds, expected) in [(5.0, 16), (8.0, 25), (10.0, 31), (60.0, 186)] {
            let b = paced_words_band(seconds, video_pace(Some(1.0)), None);
            assert_eq!(b.target, expected, "{seconds}");
            assert_eq!(b.brief, seconds < 30.0);
            let spoken = b.target as f32 / WORDS_PER_SECOND / BASE_VIDEO_PACE;
            assert!((spoken - seconds).abs() < 0.3, "{seconds}: {spoken}");
        }
        assert!(paced_words_band(25.0, BASE_VIDEO_PACE, None).brief);
        let front = include_str!("../../../../front/js/nucleo/densidad.js");
        assert!(front.contains(&format!("RITMO_BASE = {BASE_VIDEO_PACE};")));
    }

    #[test]
    fn a_brief_script_needs_no_named_protagonist_nor_arc() {
        let text =
            "Una gota cae en el agua. Los círculos llegan hasta la orilla y mueven una hoja.";
        let f = check_script(text, 5.0, None);
        assert!(f.errors.is_empty() && f.warnings.is_empty(), "{f:?}");
        let long = check_script(&text.repeat(5), 30.0, None);
        assert!(long.has_code("sin_protagonista_nombrado"));
    }

    #[test]
    fn a_long_brief_script_keeps_whole_sentences_about_the_idea() {
        let band = words_band(5.0);
        let text = "Amanece en el puerto. El globo rojo sube sobre los barcos amarrados.  \nLa gente mira hacia arriba. Nadie dice nada. El viento sopla fuerte. Las gaviotas se apartan. Todo queda quieto otra vez.";
        let out = trim_to_band(text, "un globo rojo sobre el puerto", band).unwrap();
        assert!(
            out.starts_with("Amanece en el puerto. El globo rojo sube"),
            "{out}"
        );
        assert!(count_words(&out) <= band.hard_max as usize && out.ends_with('.'));
        // La frase del sujeto se conserva aunque llegue tarde.
        let late = "La tarde cae despacio sobre los tejados del barrio viejo. Las ventanas se encienden una detrás de otra sin prisa. Un globo rojo sube.";
        let out = trim_to_band(late, "un globo rojo", band).unwrap();
        assert!(out.ends_with("Un globo rojo sube."), "{out}");
    }

    #[test]
    fn trimming_refuses_to_cut_a_sentence_or_lose_the_subject() {
        let band = words_band(5.0);
        let one = "El globo rojo sube ".repeat(8) + "y se pierde.";
        assert!(trim_to_band(&one, "un globo rojo", band).is_none());
        let subject_in_giant = format!("Amanece en el puerto sin ruido. {one}");
        assert!(trim_to_band(&subject_in_giant, "un globo rojo", band).is_none());
        assert!(trim_to_band("Un globo sube.", "un globo", band).is_none());
    }

    #[test]
    fn a_long_story_over_the_hard_limit_keeps_its_ending() {
        let band = words_band(30.0);
        let middle = "Después camina un poco más por la orilla mojada. ".repeat(20);
        let text = format!("Nora encuentra una llave.\n\n{middle}\n\nAl final abre la puerta.");
        let out = trim_to_band(&text, "Nora y una llave", band).unwrap();
        assert!(out.starts_with("Nora encuentra") && out.ends_with("Al final abre la puerta."));
        assert!(count_words(&out) <= band.hard_max as usize && out.contains("\n\n"));
    }

    #[test]
    fn sentences_respect_quotes_and_abbreviations() {
        assert_eq!(
            sentences("El Sr. Paz dijo «Ven. Ya.» y salió. Mide 3.5 metros. Sin final"),
            ["El Sr. Paz dijo «Ven. Ya.» y salió.", "Mide 3.5 metros."]
        );
    }

    #[test]
    fn narrative_depth_uses_ordered_targets_inside_the_duration_budget() {
        use crate::StoryDepth::{High, Low, Medium};

        for seconds in [30.0, 60.0, 180.0] {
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
