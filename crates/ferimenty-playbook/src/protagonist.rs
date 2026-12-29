//! ¿El plano trata de una cosa o de una persona? Reglas de gramática y vocabulario general en
//! español; ante la duda no se decide y se conserva lo propuesto.

use crate::AssetCatalog;
use crate::brief::fold;
use crate::icons::Library;
use crate::objects;
use crate::species::{is_determiner, is_object, species_word};
use ferimenty_domain::Movement;
use ferimenty_domain::SubjectKind;
use ferimenty_domain::logic::lang;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Protagonist {
    Thing,
    Person,
    Unknown,
}

// Nombres genéricos de persona, parentesco y oficio.
const PEOPLE: &[&str] = &[
    "persona",
    "gente",
    "buzo",
    "buceador",
    "buceadora",
    "humano",
    "humana",
    "hombre",
    "mujer",
    "nino",
    "nina",
    "bebe",
    "chico",
    "chica",
    "joven",
    "anciano",
    "anciana",
    "senor",
    "senora",
    "muchacho",
    "muchacha",
    "padre",
    "madre",
    "papa",
    "mama",
    "hijo",
    "hija",
    "hermano",
    "hermana",
    "abuelo",
    "abuela",
    "tio",
    "tia",
    "primo",
    "prima",
    "amigo",
    "amiga",
    "vecino",
    "vecina",
    "novio",
    "novia",
    "esposo",
    "esposa",
    "familia",
    "rey",
    "reina",
    "principe",
    "princesa",
    "doctor",
    "doctora",
    "medico",
    "medica",
    "enfermero",
    "enfermera",
    "maestro",
    "maestra",
    "profesor",
    "profesora",
    "alumno",
    "alumna",
    "estudiante",
    "policia",
    "bombero",
    "bombera",
    "soldado",
    "piloto",
    "capitan",
    "marinero",
    "pescador",
    "pescadora",
    "granjero",
    "granjera",
    "campesino",
    "campesina",
    "cocinero",
    "cocinera",
    "panadero",
    "panadera",
    "carpintero",
    "carpintera",
    "jardinero",
    "jardinera",
    "cartero",
    "conductor",
    "conductora",
    "vendedor",
    "vendedora",
    "artista",
    "pintor",
    "pintora",
    "musico",
    "cientifico",
    "cientifica",
    "astronauta",
    "ingeniero",
    "ingeniera",
    "obrero",
    "obrera",
    "sabio",
    "sabia",
    "ladron",
    "ladrona",
    "guardia",
    "jefe",
    "jefa",
    "trabajador",
    "trabajadora",
    "ciclista",
    "corredor",
    "corredora",
    "jugador",
    "jugadora",
    "viajero",
    "viajera",
    "mago",
    "maga",
];
const PRONOUNS: &[&str] = &[
    "yo", "me", "te", "mi", "mis", "nos", "nosotros", "nosotras", "usted", "ustedes", "ella",
    "ellos", "ellas", "alguien", "nadie", "quien", "le", "les",
];
const ENGLISH_PEOPLE: &[&str] = &[
    "man", "woman", "boy", "girl", "person", "child", "kid", "lady", "guy", "men", "women",
];
const PERSON_ICONS: &[&str] = &[
    "ic-man",
    "ic-woman",
    "ic-user",
    "ic-users",
    "ic-friends",
    "ic-child",
];
// Con estas palabras una frase puede empezar sin nombrar a nadie.
const STARTERS: &[&str] = &[
    "su",
    "sus",
    "lo",
    "cada",
    "todo",
    "toda",
    "todos",
    "todas",
    "otro",
    "otra",
    "dos",
    "tres",
    "cuatro",
    "cinco",
    "seis",
    "siete",
    "ocho",
    "nueve",
    "diez",
    "muchos",
    "muchas",
    "varios",
    "varias",
    "en",
    "sobre",
    "bajo",
    "desde",
    "hasta",
    "con",
    "sin",
    "por",
    "para",
    "tras",
    "entre",
    "contra",
    "junto",
    "de",
    "cuando",
    "mientras",
    "hay",
    "luego",
    "entonces",
    "despues",
    "finalmente",
    "pronto",
    "ahora",
    "alli",
    "poco",
    "primero",
    "lentamente",
    "suavemente",
    "despacio",
    "arriba",
    "abajo",
    "afuera",
    "adentro",
    "dentro",
    "fuera",
    "y",
    "pero",
    "no",
];
const NOT_FIRST_PERSON: &[&str] = &[
    "qué", "porqué", "así", "aquí", "allí", "ahí", "café", "puré", "triste",
];
// Tras estas preposiciones, una mayúscula suele ser un lugar.
const BEFORE_PLACE: &[&str] = &["en", "desde", "hasta", "hacia"];

/// Cómo está escrito `word`: `None` si nunca aparece o alguna vez va en minúscula; si no, si
/// alguna vez va en mitad de la frase.
fn capitalized(text: &str, word: &str) -> Option<bool> {
    let key = word.to_lowercase();
    let mut inside = None;
    for words in sentences(text) {
        for (i, said) in words.iter().enumerate() {
            if said.to_lowercase() != key {
                continue;
            }
            if !said.chars().next().is_some_and(char::is_uppercase) {
                return None;
            }
            inside = Some(inside == Some(true) || i > 0);
        }
    }
    inside
}

/// ¿`word` se escribe siempre como nombre propio y alguna vez en mitad de la frase? («a Rosa»).
pub fn is_proper_name(text: &str, word: &str) -> bool {
    capitalized(text, word) == Some(true)
}

/// ¿Aparece y siempre con mayúscula? Basta cuando el director ya dice que es una persona.
pub fn written_as_name(text: &str, word: &str) -> bool {
    capitalized(text, word).is_some()
}

/// ¿La glosa en inglés del director dice que es una persona?
pub fn english_person(gloss: &str) -> bool {
    gloss.split_whitespace().next_back().is_some_and(|head| {
        matches!(
            head.to_ascii_lowercase().as_str(),
            "man" | "woman" | "boy" | "girl" | "person" | "child" | "lady" | "gentleman"
        )
    })
}

fn sentences(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.split(['.', '!', '?', '¡', '¿', ';', ':', '…', '«', '»', '"', '—'])
        .map(|sentence| {
            sentence
                .split(|c: char| !c.is_alphanumeric())
                .filter(|word| !word.is_empty())
                .collect::<Vec<_>>()
        })
        .filter(|words| !words.is_empty())
}

fn plain(word: &str) -> String {
    fold(&word.to_lowercase())
}

/// La palabra y sus formas en singular.
fn singulars(word: &str) -> impl Iterator<Item = &str> {
    [Some(word), word.strip_suffix('s'), word.strip_suffix("es")]
        .into_iter()
        .flatten()
}

/// ¿La palabra nombra a una persona o su oficio?
pub fn names_a_person(word: &str) -> bool {
    person_noun(&plain(word))
}

fn person_noun(word: &str) -> bool {
    singulars(word).any(|w| PEOPLE.contains(&w))
}

fn first_or_second_person(word: &str, previous: Option<&str>) -> bool {
    let lower = word.to_lowercase();
    if NOT_FIRST_PERSON.contains(&lower.as_str()) || previous.is_some_and(is_determiner) {
        return false;
    }
    let long = lower.chars().count();
    (long >= 3 && (lower.ends_with('é') || lower.ends_with('í')))
        || (long >= 5
            && ["aste", "iste", "amos", "emos"]
                .iter()
                .any(|end| lower.ends_with(end)))
}

/// El núcleo de una frase nominal, sin determinantes.
fn head(name: &str) -> Option<String> {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(plain)
        .find(|word| !is_determiner(word))
}

/// El nombre resuelve a un objeto o un lugar del catálogo, no a un ser.
pub fn is_object_name(name: &str, context: &str) -> bool {
    let Some(head) = head(name) else {
        return false;
    };
    let words: Vec<String> = name.split_whitespace().map(plain).collect();
    if person_noun(&head)
        || (singulars(&head).any(|w| species_word(w).is_some()) && !is_object(&words))
    {
        return false;
    }
    if let objects::Match::Found(id) = objects::find(name, context) {
        return objects::sheet(id).is_some_and(|sheet| sheet.categoria != "animales");
    }
    let catalog = AssetCatalog::embedded();
    let named = |id: &str, label: &str| {
        singulars(&head).any(|w| w == id || w == fold(&label.to_lowercase()))
    };
    catalog.props.iter().any(|(id, def)| named(id, &def.label))
        || catalog
            .backdrops
            .iter()
            .any(|(id, def)| named(id, &def.label))
        || singulars(&head).any(|w| {
            Library::embedded()
                .literal_id(w)
                .is_some_and(|id| !PERSON_ICONS.contains(&id.as_str()))
        })
}

// Lo que suele seguir a un verbo que abre la frase, y no a un nombre propio.
const AFTER_VERB: &[&str] = &[
    "juntos", "juntas", "lejos", "cerca", "rapido", "despacio", "tarde", "arriba", "abajo",
    "afuera", "adentro", "solo", "sola", "muy", "mas",
];
const ADVERBS: &[&str] = &[
    "luego",
    "entonces",
    "despues",
    "finalmente",
    "pronto",
    "ahora",
    "y",
    "pero",
];
const PREPOSITIONS: &[&str] = &[
    "a", "al", "del", "de", "en", "sobre", "bajo", "desde", "hasta", "con", "sin", "por", "para",
    "tras", "entre", "contra", "junto", "hacia",
];

/// La palabra en `at` es un verbo sin sujeto dicho («Sale volando», «Choca contra…») y no un
/// nombre propio: lo que la sigue es un complemento.
fn silent_verb(words: &[&str], at: usize) -> bool {
    let word = plain(words[at]);
    if is_determiner(&word) || STARTERS.contains(&word.as_str()) || person_noun(&word) {
        return false;
    }
    let Some(next) = words.get(at + 1) else {
        return true;
    };
    let lower = next.to_lowercase();
    let next = plain(next);
    if next == "y" {
        return words
            .get(at + 2)
            .is_some_and(|w| w.chars().next().is_some_and(char::is_lowercase));
    }
    if matches!(next.as_str(), "se" | "no" | "su" | "sus") {
        return false;
    }
    is_determiner(&next)
        || STARTERS.contains(&next.as_str())
        || AFTER_VERB.contains(&next.as_str())
        || PREPOSITIONS.contains(&next.as_str())
        || ["ando", "iendo", "mente"]
            .iter()
            .any(|end| lower.ends_with(end))
        // «Salen apretados»: plural con su complemento en plural.
        || (word.ends_with('n') && (next.ends_with("os") || next.ends_with("as")))
}

/// «Esa noche», «una vez»: cuándo, no quién. Solo se salta si después va la negación o «se».
fn time_phrase(words: &[&str], at: usize) -> bool {
    let is = |i: usize, set: &[&str]| {
        words
            .get(i)
            .is_some_and(|w| set.contains(&plain(w).as_str()))
    };
    is(
        at,
        &[
            "esa", "esta", "aquella", "cada", "una", "toda", "ese", "aquel", "un",
        ],
    ) && is(
        at + 1,
        &["noche", "manana", "tarde", "dia", "madrugada", "vez"],
    ) && is(at + 2, &["no", "ya", "se", "tampoco"])
}

fn leading_adverbs(words: &[&str]) -> usize {
    let mut at = 0;
    while at < words.len() {
        let word = plain(words[at]);
        if time_phrase(words, at) {
            at += 2;
        } else if ADVERBS.contains(&word.as_str())
            || matches!(word.as_str(), "no" | "ya" | "tampoco")
        {
            at += 1;
        } else if word == "de" && words.get(at + 1).is_some_and(|w| plain(w) == "pronto") {
            at += 2;
        } else {
            break;
        }
    }
    at
}

// «Un video sobre…», «Quiero un cuento de…»: el sujeto es lo que sigue.
const WORKS: &[&str] = &[
    "video",
    "historia",
    "cuento",
    "corto",
    "animacion",
    "relato",
    "clip",
    "pelicula",
];
const REQUESTS: &[&str] = &[
    "quiero", "haz", "hazme", "crea", "necesito", "dame", "genera",
];

fn formula_len(words: &[&str]) -> usize {
    let Some(work) = words
        .iter()
        .position(|w| WORKS.contains(&plain(w).as_str()))
    else {
        return 0;
    };
    let asks = words[..work].iter().all(|w| {
        let w = plain(w);
        is_determiner(&w) || REQUESTS.contains(&w.as_str())
    });
    if !asks {
        return 0;
    }
    let after = |marks: &[&str]| {
        (work + 1..words.len().min(work + 7)).find(|&i| marks.contains(&plain(words[i]).as_str()))
    };
    match after(&["sobre", "acerca"]).or_else(|| after(&["de"])) {
        Some(i) if plain(words[i]) == "acerca" => (i + 2).min(words.len()),
        Some(i) => i + 1,
        None => 0,
    }
}

/// Palabra que no puede ser verbo ni un nombre: artículo, preposición, oficio…
fn grammatical(word: &str) -> bool {
    is_determiner(word)
        || STARTERS.contains(&word)
        || PREPOSITIONS.contains(&word)
        || ADVERBS.contains(&word)
        || person_noun(word)
        // «¿Quién dejó…?» pregunta; no es el nombre de nadie.
        || matches!(
            word,
            "quien" | "quienes" | "cual" | "cuales" | "cuanto" | "cuantos" | "cuanta" | "cuantas"
        )
}

/// Verbo conjugado en 3.ª persona cuya raíz es la acción de la toma o un movimiento conocido.
fn known_verb(word: &str, cues: &Cues) -> bool {
    let lower = word.to_lowercase();
    let folded = plain(word);
    if grammatical(&folded) {
        return false;
    }
    let stem = ["ieron", "aron", "an", "en", "a", "e"]
        .iter()
        .find_map(|end| folded.strip_suffix(end))
        .or_else(|| {
            lower
                .ends_with('ó')
                .then(|| folded.trim_end_matches('o').trim_end_matches('i'))
        });
    stem.is_some_and(|stem| {
        (stem.len() >= 3 && cues.verb.iter().any(|v| v.starts_with(stem)))
            || Movement::from_text(word).is_some()
    })
}

// Verbos que abren una frase sin sujeto y llevan detrás un atributo, no otro verbo.
const LINKING: &[&str] = &[
    "sigue",
    "queda",
    "esta",
    "vuelve",
    "parece",
    "empieza",
    "comienza",
    "termina",
    "acaba",
    "permanece",
    "continua",
];

/// «Teresa abre la puerta»: una mayúscula seguida de un verbo conjugado es alguien nuevo, aunque la
/// historia viniera de una cosa y no esté en el reparto.
fn name_then_verb(words: &[&str], text: &str, cues: &Cues) -> bool {
    let Some(first) = words.first() else {
        return false;
    };
    let name = plain(first);
    if !first.chars().next().is_some_and(char::is_uppercase)
        || name.len() < 3
        || name == "se"
        || grammatical(&name)
        || LINKING.contains(&name.as_str())
        || known_verb(first, cues)
        || Movement::from_text(first).is_some()
        || text.contains(&format!("{first},"))
    {
        return false;
    }
    let reflexive = words.get(1).is_some_and(|w| plain(w) == "se");
    let at = if reflexive || words.get(1).is_some_and(|w| plain(w) == "no") {
        2
    } else {
        1
    };
    let Some(verb) = words.get(at) else {
        return false;
    };
    let lower = verb.to_lowercase();
    let folded = plain(verb);
    let conjugated = !grammatical(&folded)
        && !AFTER_VERB.contains(&folded.as_str())
        && !["ada", "ida", "ando", "iendo", "mente"]
            .iter()
            .any(|end| folded.ends_with(end))
        && (lower.ends_with('ó')
            || ["a", "e", "an", "en"]
                .iter()
                .any(|end| folded.ends_with(end)));
    let complement = words.get(at + 1).map(|w| plain(w));
    conjugated
        && complement.map_or(reflexive, |w| {
            is_determiner(&w) || PREPOSITIONS.contains(&w.as_str())
        })
}

/// La frase empieza por su verbo: calla el sujeto.
fn opens_with_verb(words: &[&str], cues: &Cues) -> bool {
    let at = leading_adverbs(words);
    words.get(at).is_some_and(|w| {
        let folded = plain(w);
        !cues.names.contains(&folded)
            && (folded == "se"
                || known_verb(w, cues)
                || silent_verb(words, at)
                || (cues.continuation && !grammatical(&folded) && !is_object_name(w, "")))
    })
}

/// Lo que se sabe de la historia para leer la primera palabra de una frase: la mayúscula sola no
/// prueba que sea un nombre.
#[derive(Default)]
pub struct Cues {
    /// Nombres propios del reparto, de la memoria o escritos con mayúscula en mitad de frase.
    names: BTreeSet<String>,
    verb: Vec<String>,
    /// Una cosa como antecedente y nadie en la historia: lo dudoso continúa la toma.
    continuation: bool,
    /// La idea o alguna narración señala a una persona.
    pub people: bool,
}

impl Cues {
    /// `cast` son pares (nombre, descripción); `earlier` empieza por la idea y llega hasta la toma
    /// anterior; `story` es la idea y todas las narraciones; `verb`, la acción de esta toma.
    pub fn new<'a>(
        cast: impl Iterator<Item = (&'a str, &'a str)>,
        earlier: &[&str],
        story: &[&str],
        verb: &str,
    ) -> Self {
        let joined = story.join(" ");
        let mut names = BTreeSet::new();
        for (name, description) in cast {
            if !is_thing_character(&joined, name, description) && !is_place_name(name, story) {
                names.extend(
                    name.split_whitespace()
                        .filter(|w| w.chars().next().is_some_and(char::is_uppercase))
                        .map(plain)
                        .filter(|w| !is_determiner(w)),
                );
            }
        }
        for words in story.iter().flat_map(|text| sentences(text)) {
            for i in formula_len(&words).max(1)..words.len() {
                let folded = plain(words[i]);
                if words[i].chars().next().is_some_and(char::is_uppercase)
                    && !BEFORE_PLACE.contains(&plain(words[i - 1]).as_str())
                    && !grammatical(&folded)
                    && !is_place_name(&folded, story)
                {
                    names.insert(folded);
                }
            }
        }
        let mut cues = Self {
            names,
            verb: verb.split_whitespace().map(plain).collect(),
            continuation: true,
            people: false,
        };
        cues.people = story.iter().any(|text| said(text, None, false, &cues));
        cues.continuation = !cues.people
            && earlier
                .iter()
                .any(|text| lead_with(text, &cues) == Lead::Thing);
        cues
    }
}

/// Señales dichas en la voz: oficio o parentesco, pronombre, 1.ª o 2.ª persona y nombre propio.
/// Con `names_only` solo cuentan las que nombran a alguien.
fn said(text: &str, subject: Option<&str>, names_only: bool, cues: &Cues) -> bool {
    sentences(text).any(|words| {
        words
            .iter()
            .enumerate()
            .skip(formula_len(&words))
            .any(|(i, word)| {
                let folded = plain(word);
                let previous = i.checked_sub(1).map(|j| plain(words[j]));
                let previous = previous.as_deref();
                let lower = word.to_lowercase();
                let capital = word.chars().next().is_some_and(char::is_uppercase);
                // «Globos suben»: un plural, o el propio sujeto, que abre la frase sin artículo.
                let bare_thing = i == 0
                    && (folded.ends_with('s') || subject.is_some_and(|s| s == folded))
                    && is_object_name(&folded, text);
                let known = cues.names.contains(&folded);
                let proper = if i == 0 {
                    known
                        || name_then_verb(&words, text, cues)
                        || (capital
                        && !bare_thing
                        && !grammatical(&folded)
                        && folded != "se"
                        && !known_verb(word, cues)
                        && !cues.continuation
                        // Seguida de coma, la primera palabra no es un verbo.
                        && (!silent_verb(&words, 0) || text.contains(&format!("{word},"))))
                } else {
                    capital && (known || !previous.is_some_and(|p| BEFORE_PLACE.contains(&p)))
                };
                (proper && !is_place_name(&folded, &[text]))
                    || person_noun(&folded)
                    || (!names_only
                        && (PRONOUNS.contains(&folded.as_str())
                            || lower == "él"
                            || lower == "tú"
                            || (!bare_thing && first_or_second_person(word, previous))))
            })
    })
}

fn signal(text: &str, subject: Option<&str>) -> bool {
    let cues = Cues::default();
    // Un sujeto callado solo señala a alguien cuando no hay nada antes: en la primera frase.
    said(text, subject, false, &cues)
        || sentences(text)
            .next()
            .is_some_and(|w| opens_with_verb(&w[formula_len(&w)..], &cues))
}

// Palabras muy frecuentes que no son español.
const FOREIGN: &[&str] = &[
    "the", "and", "of", "with", "his", "her", "une", "les", "est", "avec", "uma", "nao", "gli",
    "della", "der", "die", "und", "ist", "ein",
];

/// El texto está en un idioma sin léxico aquí: no se quita a nadie de lo propuesto.
fn foreign(text: &str) -> bool {
    match lang::detect(text) {
        Some("es") => false,
        Some(_) => true,
        None => text
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| FOREIGN.contains(&plain(w).as_str())),
    }
}

/// Hay señal de una persona en un texto que se lee solo.
pub fn has_person(text: &str) -> bool {
    foreign(text) || signal(text, None)
}

// Describen la relación del sujeto («dos amigos de cuatro patas»): no prueban que haya gente.
const RELATIONAL: &[&str] = &[
    "amigo",
    "amiga",
    "companero",
    "companera",
    "pareja",
    "socio",
    "socia",
];
const MINE: &[&str] = &[
    "mi", "mis", "tu", "tus", "nuestro", "nuestra", "nuestros", "nuestras",
];

/// ¿«amigo», «compañera», «pareja»…?
pub fn is_relational(word: &str) -> bool {
    let word = plain(word);
    singulars(&word).any(|w| RELATIONAL.contains(&w))
}

fn animal(word: &str) -> bool {
    let word = plain(word);
    if grammatical(&word) {
        return false;
    }
    singulars(&word).any(|w| {
        matches!(species_word(w), Some(ferimenty_domain::Species::Creature))
            || matches!(objects::find(w, ""), objects::Match::Found(id)
                if objects::sheet(id).is_some_and(|s| s.categoria == "animales"))
    })
}

/// Alguna frase tiene a un animal como sujeto («La vaca y el cerdo caminan»).
pub fn animal_leads(texts: &[&str]) -> bool {
    texts.iter().flat_map(|t| sentences(t)).any(|words| {
        words
            .iter()
            .skip(formula_len(&words))
            .find(|w| {
                let w = plain(w);
                !is_determiner(&w) && !STARTERS.contains(&w.as_str())
            })
            .is_some_and(|w| animal(w))
    })
}

/// «Amigo» y los suyos describen a un animal o una cosa y no a alguien más. `others` dice si la
/// historia ya nombra a una persona de otro modo; `texts` empieza por la idea.
fn describes_subject(noun: &str, texts: &[&str], others: bool) -> bool {
    let (mut mine, mut summary, mut voiced) = (false, false, false);
    for (n, text) in texts.iter().enumerate() {
        for words in sentences(text) {
            for i in 0..words.len() {
                if !singulars(&plain(words[i])).any(|w| w == noun) {
                    continue;
                }
                // «su amigo el gato», «la pareja de patos».
                let next = words[i + 1..].iter().take(2).find(|w| {
                    let w = plain(w);
                    !is_determiner(&w) && w != "de"
                });
                if next.is_some_and(|w| animal(w)) {
                    return true;
                }
                voiced |= n > 0;
                mine |= i > 0 && MINE.contains(&plain(words[i - 1]).as_str());
                // «La niña y su perro, dos amigos»: reúne a los ya dichos.
                summary |= (plain(words[i]).ends_with('s') || noun == "pareja")
                    && words[..i].iter().any(|w| animal(w));
            }
        }
    }
    if others {
        return summary;
    }
    if mine {
        return false;
    }
    let things = texts.iter().skip(1).any(|t| lead(t) == Lead::Thing);
    summary || animal_leads(texts) || (things && !voiced)
}

/// Las personas que la idea y la voz nombran, hasta dos; un plural son dos. `known` son los
/// nombres del reparto o la memoria y `subjects`, los sujetos que el director marcó como persona.
/// No depende de que haya reparto: un guion corto puede llegar sin él.
pub fn people_named(texts: &[&str], known: &[&str], subjects: &[&str]) -> Vec<String> {
    let known: Vec<String> = known.iter().filter_map(|n| head(n)).collect();
    let joined = texts.join(" ");
    let mut found: Vec<(String, bool)> = Vec::new();
    let mut add = |word: &str, plural: bool| {
        let key = singulars(word).find(|w| PEOPLE.contains(w)).unwrap_or(word);
        // «el niño» y «el chico» son el mismo.
        let key = match key {
            "chico" | "muchacho" | "nene" => "nino",
            "chica" | "muchacha" | "nena" => "nina",
            other => other,
        }
        .to_string();
        match found.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 |= plural,
            None => found.push((key, plural)),
        }
    };
    let many = |word: &str| {
        matches!(word, "gente" | "familia") || (word.ends_with('s') && !PEOPLE.contains(&word))
    };
    // «Andrea, un señor»: el nombre y lo que se dice de él son una persona, también en las frases
    // donde vuelve a salir solo.
    let described: Vec<String> = texts
        .iter()
        .flat_map(|text| {
            sentences(text).flat_map(move |words| {
                (0..words.len().saturating_sub(2))
                    .filter(|&i| {
                        words[i].chars().next().is_some_and(char::is_uppercase)
                            && text.contains(&format!("{},", words[i]))
                            && is_determiner(&plain(words[i + 1]))
                            && person_noun(&plain(words[i + 2]))
                    })
                    .map(|i| plain(words[i]))
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    for text in texts {
        for words in sentences(text) {
            let skip = formula_len(&words);
            for i in skip..words.len() {
                let word = words[i];
                let folded = plain(word);
                let capital = word.chars().next().is_some_and(char::is_uppercase);
                if person_noun(&folded) {
                    add(&folded, many(&folded));
                    continue;
                }
                if !capital || grammatical(&folded) {
                    continue;
                }
                let before = i.checked_sub(1).map(|j| plain(words[j]));
                let proper = if i == 0 {
                    // «Teresa abre…»: no es un objeto y lo que sigue es su verbo.
                    !is_object_name(&folded, &joined)
                        && words.get(1).is_some_and(|next| {
                            let next_folded = plain(next);
                            !grammatical(&next_folded)
                                && ["a", "e", "an", "en", "ó"]
                                    .iter()
                                    .any(|end| next.to_lowercase().ends_with(end))
                        })
                } else {
                    !before.is_some_and(|p| BEFORE_PLACE.contains(&p.as_str()))
                };
                // El sujeto del director puede llegar en minúsculas.
                let confirmed = known.contains(&folded)
                    || (proper && subjects.iter().any(|s| plain(s) == folded))
                    || (i == 0 && acts_on(&words, texts))
                    // «Teresa mira el mar», con Teresa ya dicha en la idea.
                    || (i == 0
                        && idea_names(texts[0], &folded)
                        && may_be_name(&folded, texts)
                        && does_as_person(&words[1..]));
                // «el pescador Tomás», «Leo, un niño»: nombre y oficio son la misma persona.
                let same = before_person(&words, i)
                    || (text.contains(&format!("{word},"))
                        && words.get(i + 1).is_some_and(|w| is_determiner(&plain(w)))
                        && words.get(i + 2).is_some_and(|w| person_noun(&plain(w))));
                if confirmed
                    && !same
                    && !described.contains(&folded)
                    && !is_place(&folded, texts)
                    && !is_place_name(&folded, texts)
                {
                    add(&folded, false);
                }
            }
        }
    }
    // Un oficio que no está en ninguna lista: lo confirma el director y no es una cosa.
    for subject in subjects {
        let Some(noun) = head(subject) else {
            continue;
        };
        let said = texts
            .iter()
            .flat_map(|t| sentences(t))
            .any(|words| words.iter().any(|w| plain(w) == noun));
        // Solo lo que tiene forma de oficio: un fenómeno o un aparato no son alguien. Las otras
        // terminaciones («generador», «radiante») son también de máquinas: piden además que
        // haga algo propio de una persona.
        let ends = |list: &[&str]| singulars(&noun).any(|w| list.iter().any(|e| w.ends_with(e)));
        let acts = texts.iter().flat_map(|t| sentences(t)).any(|words| {
            words
                .windows(2)
                .any(|w| plain(w[0]) == noun && listed(HUMAN_ACTS, &plain(w[1])))
        });
        let trade = ends(&["ero", "era", "ista"])
            || acts && ends(&["or", "ora", "ante", "ente", "ario", "aria", "stre"]);
        if said
            && trade
            && !is_object_name(subject, &joined)
            && objects::creature(subject).is_none()
        {
            add(&noun, many(&noun));
        }
    }
    if found.is_empty()
        && let Some(name) = silent_protagonist(texts, &known)
    {
        found.push((name, false));
    }
    let others = found.iter().any(|(word, _)| !is_relational(word));
    found.retain(|(word, _)| !is_relational(word) || !describes_subject(word, texts, others));
    found
        .into_iter()
        .flat_map(|(word, plural)| std::iter::repeat_n(word, if plural { 2 } else { 1 }))
        .take(2)
        .collect()
}

fn before_person(words: &[&str], at: usize) -> bool {
    at.checked_sub(1).is_some_and(|j| {
        let word = plain(words[j]);
        person_noun(&word) || matches!(word.as_str(), "llamado" | "llamada")
    })
}

// Astros y continentes; no los que también son nombres corrientes de persona.
const WORLDS: &[&str] = &[
    "marte",
    "venus",
    "jupiter",
    "saturno",
    "mercurio",
    "neptuno",
    "urano",
    "pluton",
    "titan",
    "ganimedes",
    "encelado",
    "ceres",
    "africa",
    "asia",
    "europa",
    "antartida",
    "oceania",
];
// «El suelo rojo de X», «el planeta X»: X es el sitio.
const GROUND: &[&str] = &[
    "planeta",
    "presa",
    "lago",
    "volcan",
    "glaciar",
    "bahia",
    "cascada",
    "catarata",
    "suelo",
    "superficie",
    "arena",
    "desierto",
    "crater",
    "cratere",
    "duna",
    "orbita",
];

/// El nombre es de un sitio (un astro, un continente, «la superficie de X»): no es nadie.
pub fn is_place_name(name: &str, texts: &[&str]) -> bool {
    let name = plain(name);
    if WORLDS.contains(&name.as_str()) {
        return true;
    }
    let ground = |word: &str| singulars(&plain(word)).any(|w| GROUND.contains(&w));
    texts.iter().flat_map(|t| sentences(t)).any(|words| {
        (1..words.len()).any(|i| {
            plain(words[i]) == name
                && (plain(words[i - 1]) == "planeta"
                    || plain(words[i - 1]) == "de"
                        && words[i.saturating_sub(3)..i - 1].iter().any(|w| ground(w)))
        })
    })
}

// Lo que se hace con las manos (presente y pasado, sin tildes).
const BODY_ACTS: &str = "amarra amarro ata ato desata desato carga cargo descarga descargo \
    empuja empujo jala jalo arrastra arrastro levanta levanto abre abrio cierra cerro lleva llevo \
    sostiene sostuvo sujeta sujeto agarra agarro abraza abrazo recoge recogio coge cogio guarda \
    guardo coloca coloco apila apilo lava lavo limpia limpio pinta pinto corta corto riega rego \
    barre barrio cose cosio teje tejio clava clavo cava cavo repara reparo peina peino";
// Terminaciones de nombres abstractos: «Electricidad», «Evolución».
const ABSTRACT: &[&str] = &["dad", "cion", "sion", "miento", "ismo"];

/// «Teodoro amarra dos barriles»: quien abre la frase hace algo con el cuerpo sobre una cosa que
/// se puede dibujar. Es la segunda señal que pide una mayúscula inicial; ante la duda, nadie.
fn acts_on(words: &[&str], texts: &[&str]) -> bool {
    let [first, verb, rest @ ..] = words else {
        return false;
    };
    let name = plain(first);
    let drawable = || {
        rest.iter().take(5).any(|word| {
            let word = plain(word);
            !grammatical(&word)
                && singulars(&word)
                    .any(|w| matches!(objects::find(w, ""), objects::Match::Found(_)))
        })
    };
    let act = plain(verb);
    listed(BODY_ACTS, &act)
        && first.chars().next().is_some_and(char::is_uppercase)
        && may_be_name(&name, texts)
        && drawable()
}

fn listed(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|w| w == word)
}

/// Puede ser el nombre de alguien: ni palabra común, ni cosa, animal o abstracción.
fn may_be_name(name: &str, texts: &[&str]) -> bool {
    // Lo que también se escribe en minúscula o con artículo es un nombre común.
    let common = texts.iter().flat_map(|t| sentences(t)).any(|words| {
        words.iter().enumerate().any(|(i, word)| {
            plain(word) == name
                && (word.chars().next().is_some_and(char::is_lowercase)
                    || i > 0 && is_determiner(&plain(words[i - 1])))
        })
    });
    name.len() >= 3
        && !grammatical(name)
        && !ABSTRACT.iter().any(|end| name.ends_with(end))
        && species_word(name).is_none()
        && !animal(name)
        && objects::creature(name).is_none()
        && !is_object_name(name, "")
        && !is_place_name(name, texts)
        && !common
}

// Lo que hace una persona sin manejar nada (presente y pasado, sin tildes).
const HUMAN_ACTS: &str = "mira miro duerme durmio camina camino corre corrio espera espero piensa \
    penso sonrie sonrio llora lloro lee leyo escribe escribio sienta sento levanta levanto \
    despierta desperto descansa descanso";

/// El verbo con que empieza `words`, saltando «no», «ya» y «se», es algo que hace una persona.
fn does_as_person(words: &[&str]) -> bool {
    words
        .iter()
        .map(|w| plain(w))
        .find(|w| !matches!(w.as_str(), "no" | "ya" | "se"))
        .is_some_and(|w| listed(HUMAN_ACTS, &w) || listed(BODY_ACTS, &w))
}

/// La idea dice ese nombre con mayúscula.
fn idea_names(idea: &str, name: &str) -> bool {
    sentences(idea).any(|words| {
        words
            .iter()
            .any(|w| plain(w) == name && w.chars().next().is_some_and(char::is_uppercase))
    })
}

/// Con el sujeto callado, quién es: el nombre que dice la idea o el del reparto.
fn silent_protagonist(texts: &[&str], known: &[String]) -> Option<String> {
    let [idea, voice @ ..] = texts else {
        return None;
    };
    let acts = voice
        .iter()
        .flat_map(|t| sentences(t))
        .any(|words| does_as_person(&words[leading_adverbs(&words)..]));
    // Tras una cosa o un animal como sujeto, el verbo callado sigue hablando de ellos.
    if !acts || animal_leads(texts) || voice.iter().any(|t| lead(t) == Lead::Thing) {
        return None;
    }
    let from_idea = sentences(idea).find_map(|words| {
        (formula_len(&words).max(1)..words.len())
            .find(|&i| {
                words[i].chars().next().is_some_and(char::is_uppercase)
                    && !BEFORE_PLACE.contains(&plain(words[i - 1]).as_str())
                    && may_be_name(&plain(words[i]), texts)
            })
            .map(|i| plain(words[i]))
    });
    from_idea.or_else(|| known.iter().find(|n| may_be_name(n, texts)).cloned())
}

/// Se habla de él como de un sitio: «en X», «hacia X», «el planeta X».
fn is_place(name: &str, texts: &[&str]) -> bool {
    const PLACES: &[&str] = &[
        "en", "desde", "hacia", "por", "planeta", "ciudad", "pueblo", "isla", "rio", "monte",
        "calle", "pais", "estrella", "luna", "puerto", "valle",
    ];
    texts.iter().flat_map(|t| sentences(t)).any(|words| {
        words
            .windows(2)
            .any(|w| plain(w[1]) == name && PLACES.contains(&plain(w[0]).as_str()))
    })
}

/// Pronombres y 1.ª o 2.ª persona: alguien aludido sin nombre. La mayúscula no cuenta.
/// En una historia de animales (`third` falso) «le» o «ellos» hablan de ellos.
pub fn alludes(text: &str, third: bool) -> bool {
    sentences(text).any(|words| {
        words
            .iter()
            .enumerate()
            .skip(formula_len(&words))
            .any(|(i, word)| {
                let lower = word.to_lowercase();
                let previous = i.checked_sub(1).map(|j| plain(words[j]));
                let folded = plain(word);
                let theirs = matches!(folded.as_str(), "ella" | "ellos" | "ellas" | "le" | "les");
                (PRONOUNS.contains(&folded.as_str()) && (third || !theirs))
                    || (third && lower == "él")
                    || lower == "tú"
                    || first_or_second_person(word, previous.as_deref())
            })
    })
}

// Hablar, cantar, explicar o presentar (sin tildes).
const SPEECH: &str = "habla hablan hablo hablando dice dicen dijo diciendo canta cantan canto \
    cantando explica explican explico explicando presenta presentan presento presentando narra \
    narran narrando grita gritan grito gritando susurra susurro pregunta preguntan pregunto \
    responde respondio contesta contesto saluda saludan saludo anuncia anuncio conversan \
    charlan says said sings explains talks speaks";
const PRESENTERS: &str = "presentador presentadora cantante locutor locutora reportero \
    reportera presenter";

/// ¿Alguien habla, canta, explica o presenta en pantalla? La voz en off no cuenta.
pub fn says_speaking(text: &str) -> bool {
    let listed = |list: &str, word: &str| list.split_whitespace().any(|w| w == word);
    sentences(text).any(|words| {
        let words: Vec<String> = words.iter().map(|w| plain(w)).collect();
        let to_camera = words.windows(2).any(|w| w == ["a", "camara"])
            || words.windows(2).any(|w| w == ["en", "pantalla"])
                && words.iter().any(|w| w == "narrador" || w == "narradora");
        to_camera
            || words.iter().enumerate().any(|(i, word)| {
                let before = i.checked_sub(1).map(|j| words[j].as_str());
                if listed(PRESENTERS, word) {
                    return true;
                }
                // «La pregunta», «el canto»: nombres, no actos. Ni habla un animal o una cosa.
                listed(SPEECH, word)
                    && !before.is_some_and(is_determiner)
                    && !before.is_some_and(|w| animal(w) || is_object_name(w, ""))
            })
    })
}

/// Hay una señal firme de alguien: nombrado, aludido en primera persona o por pronombre, o un
/// nombre que hace algo propio de una persona.
pub fn someone_in(text: &str) -> bool {
    let acting_name = sentences(text).any(|words| {
        words.first().is_some_and(|first| {
            first.chars().next().is_some_and(char::is_uppercase)
                && may_be_name(&plain(first), &[text])
                && does_as_person(&words[1..])
        })
    });
    acting_name
        || !people_named(&[text], &[], &[]).is_empty()
        || alludes(text, !animal_leads(&[text]))
}

/// La voz señala a alguien de forma explícita; un sujeto callado no cuenta.
pub fn says_person(text: &str) -> bool {
    said(text, None, false, &Cues::default())
}

/// La voz nombra a alguien (nombre, oficio o parentesco), no solo lo alude.
pub fn names_someone(text: &str, cues: &Cues) -> bool {
    said(text, None, true, cues)
}

/// De quién habla el comienzo de una toma.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lead {
    Person,
    /// Una cosa del catálogo como sujeto.
    Thing,
    /// Otro sujeto dicho (un oficio desconocido, un animal, algo sin catálogo).
    Other,
    /// Sujeto callado o un trozo sin verbo: continúa la toma anterior.
    Silent,
}

pub fn lead(text: &str) -> Lead {
    lead_with(text, &Cues::default())
}

pub fn lead_with(text: &str, cues: &Cues) -> Lead {
    if said(text, None, false, cues) {
        return Lead::Person;
    }
    let Some(words) = sentences(text).next() else {
        return Lead::Silent;
    };
    let words = &words[formula_len(&words)..];
    if opens_with_verb(words, cues) {
        return Lead::Silent;
    }
    let at = leading_adverbs(words);
    let Some(first) = words.get(at).map(|w| plain(w)) else {
        return Lead::Silent;
    };
    let noun_phrase = |from: usize| {
        let content = (from..words.len()).find(|&i| {
            let word = plain(words[i]);
            !is_determiner(&word) && !STARTERS.contains(&word.as_str())
        });
        // Con un adjetivo delante («un viejo reloj») el nombre es la palabra siguiente.
        let thing = content.is_some_and(|i| {
            (i..words.len().min(i + 2)).any(|end| is_object_name(words[end], text))
        });
        if thing { Lead::Thing } else { Lead::Other }
    };
    if PREPOSITIONS.contains(&first.as_str()) {
        // «En la repisa un vaso cae»: hay sujeto si un artículo no sigue a una preposición.
        let subject = (at + 1..words.len()).find(|&i| {
            let word = plain(words[i]);
            word == "hay"
                || (is_determiner(&word)
                    && !matches!(word.as_str(), "al" | "del")
                    && !PREPOSITIONS.contains(&plain(words[i - 1]).as_str()))
        });
        return subject.map_or(Lead::Silent, noun_phrase);
    }
    noun_phrase(at)
}

/// Lo que hereda una toma que calla su sujeto: el de la última toma anterior que lo dijo. La idea
/// del usuario va primero en `earlier`. `None` si la toma dice su sujeto.
pub fn inherited<'a>(earlier: impl Iterator<Item = &'a str>, narration: &str) -> Option<Lead> {
    inherited_with(earlier, narration, &Cues::default())
}

pub fn inherited_with<'a>(
    earlier: impl Iterator<Item = &'a str>,
    narration: &str,
    cues: &Cues,
) -> Option<Lead> {
    if lead_with(narration, cues) != Lead::Silent {
        return None;
    }
    earlier
        .map(|text| lead_with(text, cues))
        .filter(|l| *l != Lead::Silent)
        .last()
}

/// Quién sufre la acción de una frase: lo que se levanta, se lanza o se empuja.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Patient {
    pub noun: String,
    pub person: bool,
}

pub fn patient(noun: &str) -> Patient {
    let words: Vec<&str> = noun.split_whitespace().collect();
    Patient {
        noun: noun.to_owned(),
        person: words.iter().any(|w| person_noun(&plain(w)))
            || words
                .first()
                .is_some_and(|w| w.starts_with(char::is_uppercase))
                && !is_object_name(noun, noun),
    }
}

/// Lo que le pasa a uno sin decidirlo (raíces): caer, rodar, flotar, romperse…
const UNDERGONE: &[&str] = &[
    "cae",
    "cay",
    "rued",
    "rod",
    "flot",
    "rebot",
    "gir",
    "desliz",
    "hund",
    "romp",
    "estrell",
    "choc",
    "aterriz",
    "desaparec",
    "balance",
    "tambal",
    "derram",
    "explot",
    "estall",
    "revient",
    "volc",
    "vuelc",
    "vuel",
    "vol",
];
const STATE_VERBS: &[&str] = &[
    "queda", "quedan", "quedo", "quedaron", "termina", "terminan", "termino", "acaba", "acaban",
    "acabo",
];
const ENDINGS: &[&str] = &[
    "", "a", "an", "n", "o", "e", "en", "io", "ieron", "aron", "r", "ar", "er", "ir", "ando",
    "iendo", "yendo", "endo", "ece", "ecen",
];

fn undergone(word: &str) -> bool {
    UNDERGONE.iter().any(|stem| {
        word.strip_prefix(stem)
            .is_some_and(|end| ENDINGS.contains(&end))
    })
}

/// ¿La frase calla su sujeto y cuenta algo sufrido o un estado? «Sonríe» o «se va» lo decide quien
/// actúa; «queda flotando» o «rueda», no.
pub fn undergoes(narration: &str) -> bool {
    let Some(words) = sentences(narration).next() else {
        return false;
    };
    let words: Vec<String> = words.iter().map(|w| plain(w)).collect();
    let mut at = 0;
    let mut reflexive = false;
    while let Some(word) = words.get(at) {
        match word.as_str() {
            "se" => reflexive = true,
            "y" | "luego" | "despues" | "entonces" | "ahora" | "ya" | "al" | "rato" | "de"
            | "pronto" | "golpe" | "enseguida" | "finalmente" => {}
            _ => break,
        }
        at += 1;
    }
    let Some(verb) = words.get(at).map(String::as_str) else {
        return false;
    };
    let next = words.get(at + 1).map_or("", String::as_str);
    let gerund = next.ends_with("ando") || next.ends_with("endo");
    let end = if matches!(verb, "sale" | "salen" | "salio" | "sigue" | "siguen") {
        // «Sale volando» sí; «sale a la calle» lo decide quien sale.
        let suffered = gerund && undergone(next)
            || matches!(next, "disparado" | "disparada" | "despedido" | "despedida");
        if !suffered {
            return false;
        }
        at + 2
    } else if STATE_VERBS.contains(&verb) {
        // «Se queda mirando» o «queda esperando» los decide quien actúa.
        if (gerund && !undergone(next)) || (reflexive && !gerund) {
            return false;
        }
        at + 1 + usize::from(gerund)
    } else if matches!(verb, "da" | "dan" | "dio") && next == "vueltas" {
        at + 2
    } else if undergone(verb) {
        // «Cae dormido» o «cae en la cuenta» hablan de quien actúa.
        if next.starts_with("dormid") || next.starts_with("rendid") || next == "rodillas" {
            return false;
        }
        if words[at + 1..]
            .iter()
            .any(|w| w == "cuenta" || w == "rodillas")
        {
            return false;
        }
        at + 1
    } else {
        return false;
    };
    // «Rueda la moneda» dice su sujeto.
    !words
        .get(end)
        .is_some_and(|w| matches!(w.as_str(), "el" | "la" | "los" | "las" | "un" | "una"))
}

/// Verbos que mueven a otro (raíces).
const CAUSES: &[&str] = &[
    "lanz", "arroj", "tir", "empuj", "levant", "alz", "sub", "baj", "solt", "suelt", "pate",
    "golpe", "arrastr", "sacud", "volte", "derrib", "tumb", "avent", "impuls", "sopl", "colg",
    "cuelg", "dej", "hac", "hiz",
];

/// El complemento de un verbo que mueve a otro («Ana empuja el carro», «levanta a su hermano»).
pub fn object_of(sentence: &str) -> Option<Patient> {
    let words: Vec<&str> = sentences(sentence).next()?;
    let folded: Vec<String> = words.iter().map(|w| plain(w)).collect();
    let verb = (0..words.len()).find(|&i| {
        let word = folded[i].as_str();
        CAUSES.iter().any(|stem| {
            word.strip_prefix(stem)
                .is_some_and(|end| ENDINGS.contains(&end))
        }) && !(i > 0
            && (is_determiner(&folded[i - 1]) || matches!(folded[i - 1].as_str(), "se" | "de")))
    })?;
    let mut at = verb + 1;
    // «Deja caer», «hace girar».
    if folded
        .get(at)
        .is_some_and(|w| w.ends_with('r') && undergone(w))
    {
        at += 1;
    } else if ["dej", "hac", "hiz"]
        .iter()
        .any(|stem| folded[verb].starts_with(stem))
    {
        return None;
    }
    if folded.get(at).is_some_and(|w| w == "a" || w == "al") {
        at += 1;
    }
    while folded
        .get(at)
        .is_some_and(|w| is_determiner(w) || matches!(w.as_str(), "su" | "sus" | "mi" | "tu"))
    {
        at += 1;
    }
    let word = folded.get(at)?;
    // «Sube por la escalera»: no mueve a nadie.
    if PREPOSITIONS.contains(&word.as_str()) {
        return None;
    }
    let proper = words[at].starts_with(char::is_uppercase);
    Some(Patient {
        noun: if proper {
            words[at].to_owned()
        } else {
            words[at].to_lowercase()
        },
        person: proper || person_noun(word),
    })
}

/// Un personaje propuesto que en realidad es una cosa o un lugar: resuelve a objeto y nada liga
/// ese nombre a una persona, ni su papel descrito ni una mayúscula de nombre propio.
pub fn is_thing_character(story: &str, name: &str, description: &str) -> bool {
    if foreign(story) {
        return false;
    }
    let Some(head) = head(name) else {
        return false;
    };
    let human = description
        .split(|c: char| !c.is_alphanumeric())
        .map(plain)
        .any(|word| person_noun(&word) || ENGLISH_PEOPLE.contains(&word.as_str()));
    // Un reparto con nombre de sitio no respalda a nadie.
    if !human && is_place_name(&head, &[story]) {
        return true;
    }
    let proper = sentences(story).any(|words| {
        words.iter().enumerate().skip(1).any(|(i, word)| {
            plain(word) == head
                && word.chars().next().is_some_and(char::is_uppercase)
                && !BEFORE_PLACE.contains(&plain(words[i - 1]).as_str())
        })
    });
    !human && !proper && is_object_name(name, story)
}

/// La cosa que nombra `subject` aparece en la voz con artículo, o abriendo la frase, y no como
/// objeto de un verbo sin sujeto («se quitó los zapatos»).
fn grounded(narration: &str, subject: &str) -> bool {
    let words: Vec<String> = subject.split_whitespace().map(plain).collect();
    let Some(head) = head(subject) else {
        return false;
    };
    // Un animal o un robot es un actor, no una cosa.
    if person_noun(&head)
        || (singulars(&head).any(|w| species_word(w).is_some()) && !is_object(&words))
    {
        return false;
    }
    sentences(narration).any(|words| {
        words.iter().enumerate().any(|(i, word)| {
            let word = plain(word);
            if !singulars(&word).any(|w| singulars(&head).any(|h| h == w)) {
                return false;
            }
            if i == 0 {
                return true;
            }
            let Some(article) = words[..i]
                .iter()
                .rposition(|w| is_determiner(&plain(w)))
                .filter(|&at| i - at <= 3)
            else {
                return false;
            };
            article
                .checked_sub(1)
                .is_none_or(|at| !words[at].to_lowercase().ends_with('ó'))
        })
    })
}

/// Decide un plano. Es una cosa solo si la voz no señala a ninguna persona y además el director
/// dice que lo es o, sin su opinión, el sujeto está en el catálogo. Si discrepan, duda.
pub fn classify(narration: &str, subject: &str, kind: Option<SubjectKind>) -> Protagonist {
    if foreign(narration) {
        return Protagonist::Unknown;
    }
    let first = head(subject);
    if signal(narration, first.as_deref()) {
        return Protagonist::Person;
    }
    let thing = grounded(narration, subject)
        && match kind {
            Some(kind) => kind == SubjectKind::Cosa,
            None => is_object_name(subject, narration),
        };
    if thing {
        Protagonist::Thing
    } else {
        Protagonist::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_alone_is_not_a_person() {
        for (narration, subject) in [
            (
                "Una cometa amarilla sube sobre el puerto.",
                "cometa amarilla",
            ),
            ("Las canicas ruedan por el pasillo.", "canicas"),
            ("En la repisa, un jarrón se tambalea.", "jarrón"),
        ] {
            assert_eq!(
                classify(narration, subject, Some(SubjectKind::Cosa)),
                Protagonist::Thing,
                "{narration}"
            );
        }
    }

    #[test]
    fn names_trades_and_first_person_are_people() {
        for narration in [
            "Teresa guarda el paraguas.",
            "El panadero abre el horno.",
            "Perdí el tren de las nueve.",
            "La tarde en que me caí de la silla.",
            "Abrió la ventana.",
        ] {
            assert!(has_person(narration), "{narration}");
        }
        assert!(!has_person("Un ascensor baja en Valparaíso."));
    }

    #[test]
    fn doubt_is_not_decided() {
        // El objeto de un verbo sin sujeto, y un animal.
        assert_ne!(
            classify("Al volver, se quitó las botas.", "botas", None),
            Protagonist::Thing
        );
        assert_eq!(
            classify("Un gato duerme en la caja.", "gato", None),
            Protagonist::Unknown
        );
    }

    #[test]
    fn a_trade_missing_from_every_list_is_never_erased() {
        for (narration, trade) in [
            ("El relojero ajusta la rueda.", "relojero"),
            ("El herrero golpea el yunque.", "herrero"),
            ("Un sastre corta la tela.", "sastre"),
            ("El apicultor abre la colmena.", "apicultor"),
            ("La alfarera moldea el barro.", "alfarera"),
        ] {
            for kind in [None, Some(SubjectKind::Persona)] {
                assert_eq!(
                    classify(narration, trade, kind),
                    Protagonist::Unknown,
                    "{narration}"
                );
            }
            assert!(!is_thing_character(narration, trade, ""), "{trade}");
        }
    }

    #[test]
    fn a_silent_subject_is_the_one_before_it() {
        let story = ["Una campana se suelta.", "Baja girando."];
        assert_eq!(lead(story[0]), Lead::Thing);
        for narration in [
            "Rebota contra la acera.",
            "junto a la fuente.",
            "Ruedan juntas.",
        ] {
            assert_eq!(
                inherited(story.iter().copied(), narration),
                Some(Lead::Thing),
                "{narration}"
            );
        }
        assert!(!says_person("Baja girando."));
        let people = ["El cerrajero llega.", "Teresa abre la reja."];
        assert_eq!(
            inherited(people.iter().copied(), "Entra despacio."),
            Some(Lead::Person)
        );
        // Sin antecedente, o con sujeto propio, no se hereda.
        assert_eq!(inherited([].into_iter(), "Baja girando."), None);
        assert_eq!(
            inherited(story.iter().copied(), "En la torre un reloj suena."),
            None
        );
        assert!(
            names_someone("Teresa vuelve.", &Cues::default())
                && !names_someone("Vuelve despacio.", &Cues::default())
        );
    }

    #[test]
    fn a_new_name_with_its_verb_is_a_new_person() {
        let story = ["Un globo se escapa.", "Ernestina abre la reja."];
        let cues = Cues::new([].into_iter(), &story[..1], &story[..1], "");
        assert_eq!(lead_with(story[1], &cues), Lead::Person);
        for voice in [
            "Sigue igual.",
            "Queda quieta en la rama.",
            "Rebota contra la acera.",
            "Baja girando.",
        ] {
            assert_eq!(lead_with(voice, &cues), Lead::Silent, "{voice}");
        }
    }

    #[test]
    fn a_capital_at_the_start_proves_nothing() {
        let idea = "Un video sobre un globo que se escapa.";
        assert_eq!(lead(idea), Lead::Thing);
        let story = [idea, "Sigue igual."];
        let cues = Cues::new([].into_iter(), &story[..1], &story, "");
        assert_eq!(
            inherited_with(story[..1].iter().copied(), "Sigue igual.", &cues),
            Some(Lead::Thing)
        );
        let story = ["Un reloj se para.", "Marta en la cocina.", "Rosa se asoma."];
        let cast = [
            ("Marta", "mujer de pelo corto"),
            ("Rosa", "mujer mayor con gafas"),
        ];
        let cues = Cues::new(cast.into_iter(), &story[..1], &story, "asomarse");
        assert_eq!(lead_with(story[1], &cues), Lead::Person);
        assert_eq!(lead_with(story[2], &cues), Lead::Person);
    }

    #[test]
    fn another_language_removes_nobody() {
        let story = "The baker opens the oven with a smile.";
        assert!(has_person(story));
        assert!(!is_thing_character(story, "oven", ""));
        assert_eq!(classify(story, "oven", None), Protagonist::Unknown);
    }

    #[test]
    fn a_time_phrase_is_not_the_subject() {
        assert!(has_person("Esa mañana no desayuna."));
        assert_eq!(lead("Una vez ya no vuelve."), Lead::Silent);
        assert!(!has_person("Esa campana no suena."));
    }

    #[test]
    fn whoever_is_named_is_counted_without_a_cast() {
        let count = |texts: &[&str], subjects: &[&str]| people_named(texts, &[], subjects).len();
        assert_eq!(count(&["La niña sostiene una linterna."], &[]), 1);
        assert_eq!(count(&["Los pescadores recogen la red."], &[]), 2);
        assert_eq!(count(&["Un vidriero halla una brújula."], &["vidriero"]), 1);
        assert_eq!(count(&["Las horas pasan lentas."], &[]), 0);
        assert_eq!(count(&["Un video sobre el paso del tiempo."], &[]), 0);
        assert!(!has_person("Un video sobre el paso del tiempo."));
    }

    #[test]
    fn places_and_things_with_capitals_are_nobody() {
        assert!(people_named(&["Una sonda baja en Ganimedes."], &[], &[]).is_empty());
        assert!(people_named(&["Titán brilla despacio."], &[], &["sonda"]).is_empty());
        let one = people_named(&["Un niño llamado Bruno silba."], &["Bruno"], &[]);
        assert_eq!(one.len(), 1);
        assert!(!alludes("Ganimedes gira.", true));
    }

    #[test]
    fn the_two_signals_must_agree() {
        let voice = "Un globo sube sobre el puerto.";
        assert_eq!(
            classify(voice, "globo", Some(SubjectKind::Cosa)),
            Protagonist::Thing
        );
        assert_eq!(
            classify(voice, "globo", Some(SubjectKind::Persona)),
            Protagonist::Unknown
        );
        assert_eq!(
            classify("Globos suben.", "globos", None),
            Protagonist::Thing
        );
        // En una historia con gente, el objeto descrito como personaje sigue siendo objeto.
        let story = "Teresa suelta un globo.";
        assert!(is_thing_character(story, "globo", "a red balloon"));
        assert!(!is_thing_character(story, "teresa", ""));
    }

    #[test]
    fn relational_words_describe_animals_and_things() {
        let count = |texts: &[&str], subjects: &[&str]| people_named(texts, &[], subjects).len();
        for texts in [
            ["Dos amigos inseparables", "La oveja y el pato descansan."],
            ["La mejor pareja del corral", "El burro y el gallo cantan."],
            [
                "Compañeros de viaje",
                "El gato duerme junto a su compañero.",
            ],
            ["Una tarde tranquila", "El pato nada con su amigo el pez."],
            ["Dos viejos amigos", "La silla espera junto a la ventana."],
        ] {
            assert_eq!(count(&texts, &["compañero"]), 0, "{texts:?}");
        }
        assert_eq!(count(&["El paseo", "Dos amigos pasean un perro."], &[]), 2);
        assert_eq!(count(&["El paseo", "Mi amigo baña al perro."], &[]), 1);
        assert_eq!(
            count(&["El paseo", "La abuela y su gato, dos amigos."], &[]),
            1
        );
        assert!(!alludes("El gallo le canta.", false));
        assert!(alludes("El gallo me despierta.", false));
    }

    #[test]
    fn a_place_is_nobody_and_who_acts_on_something_is_somebody() {
        let story = "La sonda recorre la superficie gris de Encelado.";
        assert!(is_thing_character(story, "encelado", "probe"));
        assert!(!has_person(story));
        assert!(people_named(&[story], &["Encelado"], &[]).is_empty());
        for text in [
            "Ramiro ata tres barriles a una balsa.",
            "Nicanor empuja la carretilla.",
            "Petra cerró la ventana.",
        ] {
            assert_eq!(people_named(&[text], &[], &[]).len(), 1, "{text}");
        }
        for text in [
            "Mercurio gira alrededor del sol.",
            "Cae nieve sobre el tejado.",
            "Empuja una caja.",
            "Internet cambió el mundo.",
            "Roma conquistó la península.",
            "Gravedad atrae los planetas.",
            "Electricidad abre la puerta.",
            "Viento mueve las hojas y el viento sopla.",
        ] {
            assert!(people_named(&[text], &[], &[]).is_empty(), "{text}");
        }
    }

    #[test]
    fn only_who_the_story_says_speaks_moves_the_mouth() {
        for text in [
            "Una maestra explica las fracciones.",
            "Ramiro canta en el patio.",
            "Un video con un presentador sobre volcanes.",
            "La abuela mira a cámara.",
        ] {
            assert!(says_speaking(text), "{text}");
        }
        for text in [
            "Una niña mira el mar.",
            "El pájaro canta al amanecer.",
            "La pregunta sigue abierta.",
            "El cartero empuja la puerta.",
        ] {
            assert!(!says_speaking(text), "{text}");
        }
    }

    #[test]
    fn a_silent_subject_keeps_the_protagonist_the_story_already_has() {
        let named = |texts: &[&str], known: &[&str]| people_named(texts, known, &[]).len();
        assert_eq!(named(&["La tarde de Teresa", "Mira el mar."], &[]), 1);
        assert_eq!(named(&["Teresa y el mar", "Teresa mira el mar."], &[]), 1);
        assert_eq!(
            named(&["Una noche larga", "Esa noche no duerme."], &["Teresa"]),
            1
        );
        assert_eq!(named(&["Una noche larga", "Esa noche no duerme."], &[]), 0);
        assert_eq!(named(&["El faro apagado", "Mira el mar."], &[]), 0);
    }

    #[test]
    fn a_described_name_is_one_person_in_every_sentence() {
        let told = ["Andrea, un señor calvo, cocina", "Andrea prepara la sopa."];
        assert_eq!(super::people_named(&told, &[], &[]).len(), 1);
    }
}

#[cfg(test)]
mod patient_tests {
    use super::{object_of, undergoes};

    #[test]
    fn suffered_is_told_apart_from_decided() {
        for text in [
            "Queda flotando.",
            "Luego cae al agua.",
            "Rueda cuesta abajo.",
            "Sale disparado.",
            "Termina en el suelo.",
            "Se rompe.",
            "Da vueltas.",
        ] {
            assert!(undergoes(text), "{text}");
        }
        for text in [
            "Sonríe.",
            "Se va.",
            "Sale a la calle.",
            "Se queda mirando.",
            "Cae dormido.",
            "Rueda la moneda.",
            "La caja cae.",
        ] {
            assert!(!undergoes(text), "{text}");
        }
    }

    #[test]
    fn the_object_of_the_previous_sentence() {
        for (text, noun) in [
            ("Iván empuja el carro.", Some("carro")),
            ("Iván levanta a su hermana.", Some("hermana")),
            ("Iván deja caer la llave.", Some("llave")),
            ("Iván sube por la escalera.", None),
            ("Iván se levanta.", None),
        ] {
            assert_eq!(object_of(text).map(|p| p.noun).as_deref(), noun, "{text}");
        }
    }
}
