//! ¿Un guion muy breve cuenta la idea tal como se pidió? Sin modelo: los sustantivos, números y
//! colores de la idea deben estar, y no debe entrar una cosa, un personaje ni una cantidad nuevos.
//! Heurística solo para español y deliberadamente tolerante: adjetivos y adverbios no cuentan.

use crate::logic::llm_text::strip_sound_annotations;
use crate::logic::script_checks::{fold, split_sentences};
use crate::logic::timeline::count_words;

/// Lo que separa un guion de su idea.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct IdeaGap {
    pub missing: Vec<String>,
    pub added: Vec<String>,
}

impl IdeaGap {
    pub fn is_empty(&self) -> bool {
        self.missing.is_empty() && self.added.is_empty()
    }
}

const DETERMINERS: &[&str] = &[
    "al", "alguna", "algun", "cada", "del", "el", "esa", "esas", "ese", "esos", "esta", "estas",
    "este", "estos", "la", "las", "los", "mi", "mis", "muchas", "muchos", "otra", "otro", "su",
    "sus", "tu", "un", "una", "unas", "unos", "varias", "varios",
];
/// Tras estas palabras, «la», «los» y «las» suelen ser el pronombre de un verbo.
const BEFORE_CLITIC: &[&str] = &[
    "despues", "ella", "ellas", "ellos", "entonces", "luego", "me", "nadie", "no", "que", "quien",
    "se", "te", "y", "ya",
];
const PREPOSITIONS: &[&str] = &["a", "con", "de", "en", "hacia", "sin", "sobre"];
const PRENOMINAL: &[&str] = &[
    "bella", "bello", "buen", "buena", "corta", "corto", "enorme", "gigante", "gran", "grande",
    "hermosa", "hermoso", "inmensa", "inmenso", "larga", "largo", "linda", "lindo", "mal", "mala",
    "misma", "mismo", "nueva", "nuevo", "otra", "otro", "pequena", "pequeno", "pobre", "primer",
    "primera", "propia", "propio", "simple", "sola", "solo", "ultima", "ultimo", "vieja", "viejo",
];
const FUNCTION_WORDS: &[&str] = &[
    "a", "alli", "aqui", "como", "cuando", "donde", "e", "el", "ella", "lo", "mas", "menos", "muy",
    "ni", "no", "o", "pero", "por", "que", "se", "si", "tan", "todo", "u", "y", "ya",
];
/// Frases hechas y palabras sobre el propio video: no son elementos de la historia.
const NOT_ELEMENTS: &[&str] = &[
    "animacion",
    "cerca",
    "cuento",
    "debajo",
    "dentro",
    "documental",
    "encima",
    "escena",
    "fuera",
    "historia",
    "idea",
    "lejos",
    "pronto",
    "repente",
    "video",
];
/// Partes del cuerpo, ambiente y abstracciones que un guion puede nombrar sin inventar nada.
const AMBIENT: &[&str] = &[
    "abajo",
    "aire",
    "alegria",
    "altura",
    "arriba",
    "boca",
    "borde",
    "brazo",
    "cabeza",
    "calma",
    "camino",
    "cara",
    "centro",
    "cielo",
    "cuerpo",
    "dedo",
    "dia",
    "fin",
    "final",
    "fondo",
    "forma",
    "gesto",
    "golpe",
    "instante",
    "lado",
    "lugar",
    "luz",
    "manana",
    "manera",
    "mano",
    "medio",
    "mirada",
    "momento",
    "movimiento",
    "noche",
    "ojo",
    "orilla",
    "parte",
    "paso",
    "peso",
    "pie",
    "poco",
    "principio",
    "punto",
    "rato",
    "resultado",
    "ritmo",
    "ruido",
    "silencio",
    "sitio",
    "sombra",
    "sonido",
    "sonrisa",
    "sorpresa",
    "suelo",
    "tamano",
    "tarde",
    "tiempo",
    "vez",
    "vuelta",
];
const SYNONYMS: &[&[&str]] = &[
    &["auto", "automovil", "carro", "coche"],
    &["camioneta", "furgoneta"],
    &["chico", "nene", "nino"],
    &["chica", "nena", "nina"],
    &["cachorro", "can", "perro"],
    &["felino", "gato", "minino"],
    &["casa", "hogar"],
    &["bici", "bicicleta"],
    &["barco", "bote", "nave"],
    &["balon", "bola", "pelota"],
    &["hombre", "senor"],
    &["mujer", "senora"],
    &["camino", "sendero"],
    &["mar", "oceano"],
    &["bolsa", "bolso"],
    &["pastel", "tarta", "torta"],
];
const COLORS: &[&[&str]] = &[
    &["rojo"],
    &["azul"],
    &["verde"],
    &["amarillo"],
    &["negro"],
    &["blanco"],
    &["gris"],
    &["naranja", "anaranjado"],
    &["morado", "violeta", "purpura", "lila"],
    &["rosa", "rosado"],
    &["marron", "cafe"],
    &["celeste"],
    &["turquesa"],
    &["dorado"],
    &["plateado"],
    &["beige"],
];
/// Nombres de pila corrientes: abriendo una frase no se distinguen de otra palabra por la
/// mayúscula. Sin los que también son palabras (rosa, sol, luz, paz, flor, pilar, alba).
const NAMES: &[&str] = &[
    "adrian",
    "agustin",
    "alberto",
    "alejandra",
    "alejandro",
    "alex",
    "alicia",
    "alma",
    "alonso",
    "alvaro",
    "ana",
    "andrea",
    "andres",
    "angel",
    "angela",
    "antonio",
    "ariana",
    "bruno",
    "camila",
    "carla",
    "carlos",
    "carmen",
    "carolina",
    "cecilia",
    "cesar",
    "clara",
    "claudia",
    "cristian",
    "cristina",
    "daniel",
    "daniela",
    "david",
    "diana",
    "diego",
    "eduardo",
    "elena",
    "elisa",
    "emilia",
    "emiliano",
    "emilio",
    "emma",
    "enrique",
    "ernesto",
    "esteban",
    "eva",
    "fabian",
    "felipe",
    "fernanda",
    "fernando",
    "francisco",
    "gabriel",
    "gabriela",
    "gerardo",
    "gloria",
    "gonzalo",
    "guillermo",
    "gustavo",
    "hector",
    "hugo",
    "ignacio",
    "ines",
    "irene",
    "isabel",
    "ivan",
    "javier",
    "jimena",
    "joaquin",
    "jorge",
    "jose",
    "josefina",
    "juan",
    "juana",
    "julia",
    "julian",
    "julieta",
    "julio",
    "laura",
    "leo",
    "leonardo",
    "leticia",
    "lia",
    "liam",
    "lina",
    "lola",
    "lorena",
    "lucas",
    "lucia",
    "luciana",
    "luis",
    "luisa",
    "manuel",
    "marcela",
    "marco",
    "marcos",
    "maria",
    "mariana",
    "mario",
    "marta",
    "martin",
    "martina",
    "mateo",
    "matias",
    "mauricio",
    "max",
    "mia",
    "miguel",
    "monica",
    "natalia",
    "nicolas",
    "noa",
    "nora",
    "olga",
    "olivia",
    "omar",
    "oscar",
    "pablo",
    "paola",
    "patricia",
    "paula",
    "pedro",
    "rafael",
    "ramiro",
    "ramon",
    "raquel",
    "raul",
    "regina",
    "renata",
    "ricardo",
    "roberto",
    "rodrigo",
    "rosaura",
    "ruben",
    "samuel",
    "sandra",
    "santiago",
    "sara",
    "sebastian",
    "sergio",
    "silvia",
    "sofia",
    "susana",
    "teresa",
    "tomas",
    "valentina",
    "valeria",
    "vanesa",
    "veronica",
    "vicente",
    "victor",
    "victoria",
    "ximena",
];
/// Comienzos de las palabras que dicen que algo cambia de estado. Cada grupo es un mismo hecho:
/// el guion solo puede contarlo si la idea lo trae.
const CHANGES: &[&[&str]] = &[
    &["roto", "rota", "rompe", "rompi", "romp", "quebr", "anicos"],
    &["desinfl", "pincha"],
    &["explot", "explos", "revient", "revent", "estall"],
    &["moja", "empap"],
    &["quema", "arde", "ardio", "incendi"],
    &["derrit", "derret"],
    &["apaga"],
    &["enciend", "encend"],
    &["cae", "cay", "caid", "caig"],
    &["vuelc", "volc"],
    &["pierde", "pierden", "perdi", "extravi"],
    &["desaparec", "desaparez"],
    &["muere", "mueren", "muerto", "muerta", "murio", "morir"],
    &["herid", "lastim"],
    &["danad", "danan", "estrope", "averi"],
    &["agriet", "grieta", "rajad", "rasga", "rasgo"],
    &["mancha", "ensuci"],
    &["aplast"],
    &["hunde", "hundi"],
    &["marchit"],
    &["congel"],
    &["derram"],
];

/// Lo que pasa solo a partir de algo que la idea ya cuenta (causa, consecuencias). Son comienzos de
/// palabra; los de menos de cuatro letras en la causa exigen la palabra entera. Ante la duda se
/// conserva: borrar la consecuencia deja la acción sin verse.
const CONSEQUENCES: &[(&[&str], &[&str])] = &[
    (
        &[
            "sol", "calor", "horno", "vela", "calient", "derrit", "derret",
        ],
        &[
            "derrit", "derret", "gota", "gote", "charco", "vapor", "humo", "quema", "arde",
        ],
    ),
    (
        &["choc", "golpe", "estrell", "atropell"],
        &[
            "abolla", "agriet", "anicos", "aplast", "cae", "cay", "chispa", "danad", "danan",
            "estall", "explot", "grieta", "humo", "polvo", "quebr", "romp", "rota", "roto",
            "vuelc", "volc",
        ],
    ),
    (
        &[
            "arroja", "caer", "cae", "cay", "empuj", "lanza", "resbal", "salta", "suelta", "tira",
            "tropie", "tropez",
        ],
        &[
            "anicos", "aplast", "cae", "cay", "derram", "mancha", "pierde", "polvo", "romp",
            "rota", "roto", "salpic", "vuelc", "volc",
        ],
    ),
    (
        &[
            "agua", "charco", "ducha", "lava", "lluvia", "llueve", "mar", "nada", "ola", "rio",
            "riega", "salpic",
        ],
        &[
            "apaga", "burbuja", "cae", "cay", "charco", "empap", "gota", "gote", "hunde", "hundi",
            "moja", "onda", "ola", "salpic",
        ],
    ),
    (
        &[
            "cerilla", "chimenea", "cocin", "fogata", "fuego", "hoguera", "hornea", "incend",
            "llama", "motor", "quem", "vela",
        ],
        &[
            "apaga", "arde", "ceniza", "chispa", "encend", "enciend", "humo", "llama", "quema",
            "vapor",
        ],
    ),
    (
        &["frio", "helad", "hielo", "nieva", "nieve"],
        &[
            "charco", "congel", "derrit", "derret", "gota", "gote", "vaho",
        ],
    ),
    (
        &["sopla", "tormenta", "viento"],
        &[
            "apaga", "cae", "cay", "polvo", "romp", "rota", "roto", "vuela", "vuelc", "volc",
        ],
    ),
    (
        &["aguja", "alfiler", "clavo", "espina", "pincha"],
        &[
            "desinfl", "estall", "explot", "revent", "revient", "romp", "rota", "roto",
        ],
    ),
    (&["infla"], &["estall", "explot", "revent", "revient"]),
    (
        &["corta", "cuchillo", "hacha", "sierra", "tijera"],
        &["cae", "cay", "romp", "rota", "roto"],
    ),
    (
        &["llena", "pinta", "sirve", "vierte"],
        &["derram", "gota", "gote", "mancha", "moja"],
    ),
    (
        &["cafe", "herv", "hierv", "sopa"],
        &["burbuja", "humo", "vapor"],
    ),
    (
        &["corre", "frena", "galop", "pedale", "rueda"],
        &["chispa", "huella", "humo", "polvo"],
    ),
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
    ("quince", 15),
    ("veinte", 20),
    ("treinta", 30),
    ("cincuenta", 50),
    ("cien", 100),
    ("mil", 1000),
];

struct Word {
    shown: String,
    folded: String,
    first: bool,
}

fn words(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut first = true;
    for c in text.chars().chain([' ']) {
        if c.is_alphanumeric() {
            current.push(c);
            continue;
        }
        if !current.is_empty() {
            out.push(Word {
                // Las listas van sin eñe.
                folded: fold(&current).replace('ñ', "n"),
                shown: std::mem::take(&mut current),
                first,
            });
            first = false;
        }
        if matches!(c, '.' | '?' | '!' | '…' | '¿' | '¡' | '\n') {
            first = true;
        }
    }
    out
}

fn number(word: &str) -> Option<u32> {
    word.parse()
        .ok()
        .or_else(|| NUMBERS.iter().find(|(w, _)| *w == word).map(|(_, n)| *n))
}

fn color(word: &str) -> Option<usize> {
    let forms = forms(word);
    COLORS.iter().position(|group| {
        group.iter().any(|c| {
            forms.iter().any(|f| {
                f.as_str() == *c
                    || f.strip_suffix('a')
                        .is_some_and(|stem| c.strip_suffix('o') == Some(stem))
            })
        })
    })
}

/// Singulares y diminutivos posibles de una palabra ya sin tildes.
fn forms(word: &str) -> Vec<String> {
    let mut out = vec![word.to_string()];
    if let Some(stem) = word.strip_suffix("ces") {
        out.push(format!("{stem}z"));
    }
    for suffix in ["es", "s"] {
        if let Some(stem) = word.strip_suffix(suffix)
            && stem.len() >= 2
        {
            out.push(stem.to_string());
        }
    }
    for singular in out.clone() {
        for suffix in [
            "ecito", "ecita", "cito", "cita", "ito", "ita", "illo", "illa",
        ] {
            let Some(stem) = singular.strip_suffix(suffix).filter(|s| s.len() >= 2) else {
                continue;
            };
            let mut stems = vec![stem.to_string()];
            // vaquita → vaca, amiguito → amigo, pececito → pez.
            for (from, to) in [("qu", "c"), ("gu", "g"), ("c", "z")] {
                if let Some(start) = stem.strip_suffix(from) {
                    stems.push(format!("{start}{to}"));
                }
            }
            for stem in stems {
                out.extend(["", "o", "a", "e"].map(|end| format!("{stem}{end}")));
            }
        }
    }
    out
}

fn same(a: &str, b: &str) -> bool {
    let (a, b) = (forms(a), forms(b));
    a.iter().any(|x| b.contains(x))
        || SYNONYMS.iter().any(|group| {
            a.iter().any(|x| group.contains(&x.as_str()))
                && b.iter().any(|x| group.contains(&x.as_str()))
        })
}

fn change(word: &str) -> Option<usize> {
    CHANGES
        .iter()
        .position(|group| group.iter().any(|stem| word.starts_with(stem)))
}

/// ¿La palabra es consecuencia natural de algo que la idea cuenta?
fn follows_from(wanted: &[Word], word: &str) -> bool {
    CONSEQUENCES.iter().any(|(causes, effects)| {
        effects.iter().any(|e| word.starts_with(e))
            && causes.iter().any(|c| {
                wanted
                    .iter()
                    .any(|w| w.folded == *c || (c.len() >= 4 && w.folded.starts_with(c)))
            })
    })
}

/// ¿La idea da nombre propio a alguien? Si no, el guion no debe ponerlo.
pub fn has_proper_name(idea: &str) -> bool {
    words(&idea_sentence(idea)).iter().any(|w| {
        NAMES.contains(&w.folded.as_str()) || (!w.first && w.shown.starts_with(char::is_uppercase))
    })
}

/// ¿Algún texto de `told` dice esta palabra de la idea, con otra terminación?
fn says(told: &[Word], wanted: &str) -> bool {
    let stem: String = wanted
        .chars()
        .take((wanted.chars().count() - 1).clamp(3, 5))
        .collect();
    told.iter()
        .any(|t| t.folded.starts_with(&stem) || same(wanted, &t.folded))
}

/// Quita sin modelo las frases que inventan algo. Se prefiere un guion corto a uno inventado, pero
/// solo se entrega si sigue cubriendo la duración (`min_words`), conserva el final y todo lo que
/// contaba de la idea, incluida la acción. `None` si no hay nada que quitar o si no cumple eso: el
/// llamador pide entonces otro intento. Solo para guiones del modelo local en videos muy breves.
pub fn prune_inventions(idea: &str, script: &str, min_words: usize) -> Option<String> {
    let narration = strip_sound_annotations(script);
    let (mut sentences, rest) = split_sentences(&narration);
    if !rest.is_empty() {
        sentences.push(rest);
    }
    let total = sentences.len();
    let ending = sentences.last().cloned()?;
    sentences.retain(|s| check_idea(idea, s).added.is_empty());
    let out = sentences.join(" ");
    if sentences.len() == total
        || sentences.last() != Some(&ending)
        || count_words(&out) < min_words
    {
        return None;
    }
    let (before, after) = (words(&narration), words(&out));
    words(&idea_sentence(idea))
        .iter()
        .filter(|w| w.folded.len() >= 3 && is_noun_candidate(&w.folded))
        .all(|w| !says(&before, &w.folded) || says(&after, &w.folded))
        .then_some(out)
}

fn is_infinitive(word: &str) -> bool {
    word.len() >= 4
        && ["ar", "er", "ir", "arse", "erse", "irse"]
            .iter()
            .any(|e| word.ends_with(e))
}

fn is_noun_candidate(word: &str) -> bool {
    word.len() >= 2
        && !word.ends_with("mente")
        && !FUNCTION_WORDS.contains(&word)
        && !DETERMINERS.contains(&word)
        && !PREPOSITIONS.contains(&word)
        && !NOT_ELEMENTS.contains(&word)
        && number(word).is_none()
}

/// Posiciones de los sustantivos. En la idea (`idea`) se mira también lo que sigue a una
/// preposición y la primera palabra; en el guion solo lo que sigue a un determinante o cantidad,
/// para no tomar por cosas nuevas los giros adverbiales.
fn nouns(list: &[Word], idea: bool) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for i in 0..list.len() {
        let word = list[i].folded.as_str();
        let proper = !list[i].first && list[i].shown.starts_with(char::is_uppercase);
        if proper && is_noun_candidate(word) {
            out.push(i);
        }
        // «Globos rojos…», «Pan y queso…»: sin esas señales la primera palabra puede ser un verbo.
        let opens_with_noun = list.get(i + 1).is_some_and(|next| {
            color(&next.folded).is_some() || matches!(next.folded.as_str(), "de" | "y")
        });
        if idea && i == 0 && opens_with_noun && is_noun_candidate(word) && !is_infinitive(word) {
            out.push(i);
        }
        let clitic = !idea
            && matches!(word, "la" | "las" | "los")
            && i > 0
            && !list[i].first
            && (BEFORE_CLITIC.contains(&list[i - 1].folded.as_str()) || out.contains(&(i - 1)));
        let introduces = (DETERMINERS.contains(&word) && !clitic)
            || number(word).is_some()
            || (idea && PREPOSITIONS.contains(&word));
        if !introduces {
            continue;
        }
        let mut at = i + 1;
        while list
            .get(at + 1)
            .is_some_and(|_| PRENOMINAL.contains(&list[at].folded.as_str()))
        {
            at += 1;
        }
        if let Some(next) = list.get(at)
            && !next.first
            && is_noun_candidate(&next.folded)
            && !(matches!(word, "a" | "al" | "de" | "en" | "sin") && is_infinitive(&next.folded))
        {
            out.push(at);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

pub fn check_idea(idea: &str, script: &str) -> IdeaGap {
    let wanted = words(&idea_sentence(idea));
    let told = words(&strip_sound_annotations(script));
    let mut gap = IdeaGap::default();
    let note = |list: &mut Vec<String>, word: &str| {
        let word = word.to_lowercase();
        if !list.contains(&word) {
            list.push(word);
        }
    };
    let required = nouns(&wanted, true);
    for (i, word) in wanted.iter().enumerate() {
        let present = if let Some(n) = number(&word.folded) {
            told.iter().any(|t| number(&t.folded) == Some(n))
        } else if let Some(c) = color(&word.folded) {
            told.iter().any(|t| color(&t.folded) == Some(c))
        } else if required.contains(&i) {
            told.iter().any(|t| same(&word.folded, &t.folded))
        } else {
            continue;
        };
        if !present {
            note(&mut gap.missing, &word.shown);
        }
    }
    for i in nouns(&told, false) {
        let word = &told[i];
        let ambient = forms(&word.folded)
            .iter()
            .any(|f| AMBIENT.contains(&f.as_str()));
        if !ambient
            && !follows_from(&wanted, &word.folded)
            && color(&word.folded).is_none()
            && !wanted.iter().any(|w| same(&w.folded, &word.folded))
        {
            note(&mut gap.added, &word.shown);
        }
    }
    // Cifras, colores, nombres de pila y cambios de estado que la idea no trae.
    for word in &told {
        let folded = word.folded.as_str();
        let new_number =
            number(folded).is_some_and(|n| !wanted.iter().any(|w| number(&w.folded) == Some(n)));
        let new_color =
            color(folded).is_some_and(|c| !wanted.iter().any(|w| color(&w.folded) == Some(c)));
        let new_name = NAMES.contains(&folded);
        let new_change = change(folded)
            .is_some_and(|c| !wanted.iter().any(|w| change(&w.folded) == Some(c)))
            && !follows_from(&wanted, folded);
        if (new_number || new_color || new_name || new_change)
            && !wanted.iter().any(|w| same(&w.folded, folded))
        {
            note(&mut gap.added, &word.shown);
        }
    }
    gap
}

/// La idea arreglada como frase: sin la orden «haz un video de…», con mayúscula y punto.
fn idea_sentence(idea: &str) -> String {
    let mut text = idea.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = text.to_lowercase();
    for verb in ["haz", "hazme", "crea", "genera", "quiero"] {
        for link in ["de", "sobre", "donde", "en el que", "que muestre"] {
            let order = format!("{verb} un video {link} ");
            if lower.starts_with(&order) {
                text = text.chars().skip(order.chars().count()).collect();
            }
        }
    }
    let text = text.trim().trim_end_matches([',', ';', ':']).trim();
    let mut chars = text.chars();
    let Some(head) = chars.next() else {
        return String::new();
    };
    // Tras «¿» o «¡» la mayúscula va en la letra.
    let mut out: String = if matches!(head, '¿' | '¡') {
        let rest: String = chars.collect();
        let mut rest = rest.chars();
        std::iter::once(head)
            .chain(rest.next().into_iter().flat_map(char::to_uppercase))
            .chain(rest)
            .collect()
    } else {
        head.to_uppercase().chain(chars).collect()
    };
    if !out.ends_with(['.', '?', '!', '…']) {
        out.push('.');
    }
    out
}

/// Respaldo cuando el modelo no respeta la idea: la propia idea como frase y, si caben, las frases
/// del guion que no inventan nada ni la repiten. Como máximo tres frases.
pub fn faithful_fallback(idea: &str, script: &str, max_words: usize) -> String {
    let mut out = idea_sentence(idea);
    let mut count = 1;
    let narration = strip_sound_annotations(script);
    for sentence in split_sentences(&narration).0 {
        let gap = check_idea(idea, &sentence);
        let told = words(&sentence);
        let repeats = nouns(&told, false)
            .iter()
            .any(|&i| words(idea).iter().any(|w| same(&w.folded, &told[i].folded)));
        if count < 3
            && gap.added.is_empty()
            && !repeats
            && count_words(&out) + count_words(&sentence) <= max_words
        {
            out.push(' ');
            out.push_str(&sentence);
            count += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plurals_diminutives_synonyms_and_modifiers_are_accepted() {
        for (idea, script) in [
            (
                "dos gatos negros duermen en un coche",
                "Dos gatitos negros duermen tranquilamente en el auto.",
            ),
            (
                "una niña con un globo rojo en el puerto",
                "La pequeña niña sostiene con cuidado su gran globo rojo. Está en el puerto.",
            ),
            (
                "3 vacas cruzan el río",
                "Tres vaquitas cruzan el río despacio, una vez más.",
            ),
        ] {
            let gap = check_idea(idea, script);
            assert!(gap.is_empty(), "{idea}: {gap:?}");
        }
    }

    #[test]
    fn omissions_and_inventions_are_reported() {
        let gap = check_idea(
            "dos patos amarillos nadan en una fuente",
            "Un pato sale de una caja. El jardinero lo mira.",
        );
        assert_eq!(gap.missing, ["dos", "amarillos", "fuente"], "{gap:?}");
        assert_eq!(gap.added, ["caja", "jardinero"], "{gap:?}");
        // Un pronombre ante el verbo no es una cosa nueva.
        let gap = check_idea(
            "un sastre cose una capa",
            "El sastre la cose. Luego la dobla: una capa.",
        );
        assert!(gap.added.is_empty(), "{gap:?}");
    }

    #[test]
    fn new_names_colors_numbers_and_damage_are_inventions() {
        for (idea, script, added) in [
            (
                "alguien infla un colchón",
                "Sergio infla un colchón.",
                "sergio",
            ),
            (
                "una abuela riega macetas",
                "La abuela riega macetas moradas.",
                "moradas",
            ),
            ("los tambores suenan", "Cuatro tambores suenan.", "cuatro"),
            (
                "un mantel en la mesa",
                "El mantel está en la mesa, manchado.",
                "manchado",
            ),
        ] {
            assert_eq!(check_idea(idea, script).added, [added], "{script}");
        }
        assert!(
            check_idea("Ramiro pinta una reja verde", "Ramiro pinta la reja verde.").is_empty()
        );
        assert!(check_idea("una jarra se rompe", "La jarra queda rota.").is_empty());
        assert!(has_proper_name("Teresa riega") && !has_proper_name("alguien riega"));
    }

    #[test]
    fn natural_consequences_are_not_inventions() {
        for (idea, script) in [
            (
                "un helado al sol",
                "El helado al sol se derrite y gotea en un charco.",
            ),
            ("dos carritos chocan", "Dos carritos chocan y sueltan humo."),
            (
                "alguien pincha una pelota",
                "Alguien pincha la pelota y se desinfla.",
            ),
            (
                "la lluvia sobre una fogata",
                "La lluvia cae sobre la fogata y la apaga.",
            ),
            (
                "un gato empuja una taza",
                "El gato empuja la taza, que cae y queda rota.",
            ),
        ] {
            assert!(
                check_idea(idea, script).added.is_empty(),
                "{idea}: {:?}",
                check_idea(idea, script)
            );
        }
        // Sin causa en la idea, el cambio sí es un invento.
        assert_eq!(
            check_idea("un niño suelta un globo", "El globo se desinfla.").added,
            ["desinfla"]
        );
    }

    #[test]
    fn invented_sentences_are_removed_only_if_the_rest_still_works() {
        let idea = "un abuelo lanza un avión de papel";
        let script = "El abuelo lanza el avión de papel. Suena una campana. El avión de papel planea muy lejos.";
        assert_eq!(
            prune_inventions(idea, script, 9).as_deref(),
            Some("El abuelo lanza el avión de papel. El avión de papel planea muy lejos.")
        );
        for bad in [
            // Quedaría corto para la duración.
            "El abuelo lanza el avión de papel. Suena una campana. Vuela.",
            // Se perdería el final.
            "El abuelo lanza el avión de papel con mucha fuerza. Llega un perro.",
            // Se perdería la acción.
            "El abuelo lanza una piedra. El avión de papel está en la mesa del abuelo.",
            // Nada que quitar.
            "El abuelo lanza el avión de papel.",
        ] {
            assert!(prune_inventions(idea, bad, 9).is_none(), "{bad}");
        }
    }

    #[test]
    fn the_fallback_is_the_idea_itself_plus_what_is_valid() {
        let out = faithful_fallback(
            "haz un video de un faro que parpadea",
            "Un barco se acerca. Parpadea sin parar.",
            18,
        );
        assert_eq!(out, "Un faro que parpadea. Parpadea sin parar.");
        assert_eq!(
            idea_sentence("¿llueve hacia arriba?"),
            "¿Llueve hacia arriba?"
        );
    }
}
