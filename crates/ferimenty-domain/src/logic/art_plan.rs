//! Plan visual de una IA de pago: antes de dibujar, la IA escribe por escena QUÉ se debe ver, dónde, con qué plano,
//! quién actúa y qué se mueve. Es lo que hacía el director del modelo pequeño y evita lo que pasa cuando una IA dibuja
//! sin pensar: la misma composición (un busto tras un mostrador) en todas las escenas mientras el guion cuenta acción.
//!
//! Reglas deterministas y baratas (sin llamar a ningún modelo). Por escena: describe una acción, tiene lugar, luz,
//! al menos dos cosas que se mueven, y dice en qué se distingue de la anterior. Del conjunto: variedad de planos, no
//! todo bustos, y la acción pide cuerpo.

use crate::ValidationIssue;
use serde::{Deserialize, Serialize};

/// Tipo de plano de la escena.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum PlanShot {
    /// Lugar entero con las figuras pequeñas dentro.
    Wide,
    /// De la cintura para arriba, dos o tres figuras.
    Medium,
    /// Figuras de pies a cabeza actuando.
    FullBody,
    /// Un objeto o una mano (una jeringa, una carta, un reloj).
    Detail,
    /// Desde arriba.
    TopDown,
    /// Desde abajo: poder, amenaza.
    LowAngle,
    /// Lo que ve un personaje.
    Subjective,
}

/// Cuánto del cuerpo se ve.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum PlanBody {
    Full,
    Half,
    Bust,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct PlanCharacter {
    pub who: String,
    /// Qué hace con el cuerpo (corre hacia la cámara, se sienta, señala, cae…).
    pub pose: String,
    pub body: PlanBody,
    #[serde(default)]
    pub expression: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct PlanMotion {
    /// Pieza que se mueve (un personaje, un objeto, el fondo).
    pub piece: String,
    /// Cómo se mueve y cuándo (entra corriendo por la izquierda al empezar, las cartas se reparten una a una…).
    pub action: String,
}

/// La intención visual de una escena.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct SceneBrief {
    pub scene_id: String,
    /// Qué ocurre y qué se debe VER (no lo que se dice): una frase con verbo.
    pub what_happens: String,
    pub place: String,
    pub shot: PlanShot,
    #[serde(default)]
    pub characters: Vec<PlanCharacter>,
    #[serde(default)]
    pub objects: Vec<String>,
    pub motion: Vec<PlanMotion>,
    /// Emoción y luz de la escena.
    pub mood_and_light: String,
    /// En qué se distingue de la escena anterior (plano, lugar, composición). Obligatorio desde la segunda.
    #[serde(default)]
    pub different_from_previous: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metaphor: Option<String>,
    /// Si la escena es un momento imprescindible o mítico de algo real (la pelea del club, la alfombra roja): lleva más
    /// detalle y más peso. Nombre del momento.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_moment: Option<String>,
    /// La escena es la segunda toma de una misma idea (antes y después, abierta y cerrada, contraste): puede repetir
    /// plano y lugar de la anterior, pero tiene que decir qué cambió.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub before_after: bool,
}

fn issue(scene: &str, path: &str, message: impl Into<String>, hint: &str) -> ValidationIssue {
    ValidationIssue {
        code: "plan_rejected".into(),
        path: format!("/plans/{scene}{path}"),
        message: message.into(),
        hint: Some(hint.into()),
        fix: None,
    }
}

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Palabras que piden un cuerpo en acción (el cuerpo, no solo la cara).
const ACTION_STEMS: &[&str] = &[
    "corr", "camin", "entra", "sale", "persig", "salt", "golpe", "cae", "caí", "sient", "abre",
    "abri", "cruz", "lanz", "reparte", "entreg", "empuj", "huy", "huir", "baila", "pelea", "lucha",
    "levant", "señala", "abraz", "sube", "baja", "arrastr", "dispar", "juega", "juegan", "toma",
    "agarra", "recoge", "escapa", "vuela", "nada", "trepa",
];

/// Sombras y símbolos en lugar de personajes: lo que NO se acepta para quien actúa.
const STAND_INS: &[&str] = &[
    "sombra",
    "silueta",
    "siluet",
    "contraluz sin rostro",
    "símbolo",
    "simbolo",
    "sin rostro",
    "sin cara",
    "figura abstracta",
];

fn stands_in(text: &str) -> bool {
    let t = text.to_lowercase();
    STAND_INS.iter().any(|w| t.contains(w))
}

/// Palabras que no identifican un lugar: la hora, interior o exterior y los conectores.
const PLACE_NOISE: &[&str] = &[
    "interior",
    "exterior",
    "noche",
    "nocturno",
    "nocturna",
    "dia",
    "día",
    "tarde",
    "mañana",
    "amanecer",
    "atardecer",
    "medio",
    "plano",
    "general",
    "cerca",
    "lejos",
    "dentro",
    "fuera",
    "luz",
    "con",
    "sin",
    "del",
    "las",
    "los",
    "una",
    "para",
    "desde",
    "hacia",
    "donde",
];

fn place_words(place: &str) -> std::collections::BTreeSet<String> {
    place
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 4 && !PLACE_NOISE.contains(w))
        .map(str::to_string)
        .collect()
}

/// ¿Son el mismo lugar dos descripciones? (comparten la mitad de las palabras que lo identifican; la hora y
/// «interior» o «exterior» no cuentan).
pub fn same_place(a: &str, b: &str) -> bool {
    let (a, b) = (place_words(a), place_words(b));
    if a.is_empty() || b.is_empty() {
        return a == b;
    }
    let common = a.intersection(&b).count();
    common * 2 >= a.len().min(b.len())
}

/// Agrupa descripciones de lugar: devuelve cuántas escenas tiene cada lugar distinto, de mayor a menor.
pub fn place_clusters<'a>(places: impl Iterator<Item = &'a str>) -> Vec<(String, usize)> {
    let mut clusters: Vec<(String, usize)> = Vec::new();
    for p in places {
        match clusters.iter_mut().find(|(rep, _)| same_place(rep, p)) {
            Some((_, n)) => *n += 1,
            None => clusters.push((p.to_string(), 1)),
        }
    }
    clusters.sort_by_key(|c| std::cmp::Reverse(c.1));
    clusters
}

/// Minúsculas y sin acentos, para comparar palabras de la narración con las del plan.
pub(crate) fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            other => other,
        })
        .collect()
}

/// Una acción que la narración puede contar y lo que la imagen debe MOSTRAR de ella.
pub(crate) struct NarratedAction {
    /// Raíces que, en la narración, anuncian la acción.
    pub(crate) says: &'static [&'static str],
    /// Raíces que el plan de la escena debe contener (qué hace quien actúa).
    pub(crate) shows: &'static [&'static str],
    /// Para una muerte: cómo queda quien la sufre.
    pub(crate) aftermath: &'static [&'static str],
    /// Qué describir en el plan.
    pub(crate) hint: &'static str,
    /// Una metáfora visual NO exime (violencia o muerte que cuenta la historia: se muestra, estilizada pero literal).
    pub(crate) literal: bool,
}

const NARRATED: &[NarratedAction] = &[
    NarratedAction {
        says: &[
            "mata",
            "mato",
            "matar",
            "asesin",
            "ejecuta",
            "degolla",
            "estrangul",
            "asfixi",
            "ahoga",
            "dispara a",
            "disparando",
            "le dispara",
            "disparo",
        ],
        shows: &[
            "mata",
            "asfixi",
            "estrangul",
            "ahoga",
            "hunde",
            "atraviesa",
            "aplasta",
            "arranca",
            "desgarr",
            "dispar",
            "apunala",
            "clava",
            "golpea",
            "aprieta",
            "ahorca",
            "muerde",
            "empuja",
        ],
        aftermath: &[
            "cae",
            "desplom",
            "yace",
            "muert",
            "cadaver",
            "inerte",
            "sin vida",
            "inmovil",
            "tendid",
            "sin aliento",
        ],
        hint: "di quién hace qué a quién (con el contacto: la mano, el arma, el cuello) y cómo queda la víctima (cae, yace inmóvil); estilizado, sin gore gratuito, pero literal como en la película",
        literal: true,
    },
    NarratedAction {
        says: &["arranca", "desgarr", "destroz", "devora", "desfigura"],
        shows: &[
            "arranca",
            "desgarr",
            "destroz",
            "devora",
            "desfigura",
            "mandibula",
            "jirones",
            "herida",
            "cicatri",
        ],
        aftermath: &[],
        hint: "muestra el daño sobre el cuerpo o el rostro, no solo la reacción",
        literal: true,
    },
    NarratedAction {
        says: &[
            "golpea", "pega", "punetazo", "patada", "forcejea", "forcejeo", "pelea",
        ],
        shows: &[
            "golpe", "pega", "punetazo", "patada", "forceje", "pelea", "agarra", "empuja",
            "impacta", "puno",
        ],
        aftermath: &[],
        hint: "muestra el contacto entre los cuerpos (el puño, el agarre, el empujón), no a dos personas de pie con el brazo estirado",
        literal: true,
    },
    NarratedAction {
        says: &["muerde", "mordi", "mordisco"],
        shows: &["muerd", "mord", "dientes", "colmillos"],
        aftermath: &[],
        hint: "muestra la mordida sobre el brazo o el cuerpo",
        literal: false,
    },
    NarratedAction {
        says: &["beso", "besa", "besan"],
        shows: &["beso", "besa", "labios"],
        aftermath: &[],
        hint: "muestra el beso (rostros cercanos, ladeados)",
        literal: false,
    },
    NarratedAction {
        says: &["abraza", "abrazo"],
        shows: &["abraza", "abrazo", "brazos alrededor"],
        aftermath: &[],
        hint: "muestra los brazos rodeando al otro cuerpo",
        literal: false,
    },
    NarratedAction {
        says: &[
            "derrite",
            "derretir",
            "se desliza",
            "deshace",
            "se deforma",
            "ceder",
        ],
        shows: &[
            "derrit", "desliz", "chorre", "cera", "gotea", "deshac", "deform", "cede", "escurre",
        ],
        aftermath: &[],
        hint: "muestra la piel o el cuerpo cambiando de forma, con la parte afectada visible",
        literal: false,
    },
    NarratedAction {
        says: &["atropella", "atropellan"],
        shows: &["atropell", "coche", "auto", "embist", "golpea", "choca"],
        aftermath: &[],
        hint: "muestra el vehículo y el impacto",
        literal: false,
    },
    NarratedAction {
        says: &["inyecta", "inyectar", "jeringa"],
        shows: &["inyect", "jeringa", "aguja"],
        aftermath: &[],
        hint: "muestra la jeringa y el brazo o cuerpo donde entra",
        literal: false,
    },
    NarratedAction {
        says: &["aplaud", "baila"],
        shows: &["aplaud", "palmas", "baila", "baile", "ritmo"],
        aftermath: &[],
        hint: "muestra el gesto con el cuerpo (manos, brazos, pasos)",
        literal: false,
    },
];

/// Las acciones que cuenta la narración (y la palabra que la anuncia).
pub(crate) fn narrated_actions(narration: &str) -> Vec<(&'static str, &'static NarratedAction)> {
    let said = fold(narration);
    NARRATED
        .iter()
        .filter_map(|a| a.says.iter().find(|w| said.contains(*w)).map(|w| (*w, a)))
        .collect()
}

/// La frase de cuatro palabras que más escenas comparten (con al menos una palabra de cinco letras): plantilla.
pub(crate) fn repeated_phrase(texts: &[String], min_scenes: usize) -> Option<(String, usize)> {
    let mut grams: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for text in texts {
        let words: Vec<String> = fold(text)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect();
        let mut own = std::collections::BTreeSet::new();
        for w in words.windows(4) {
            if w.iter().any(|x| x.chars().count() >= 5) {
                own.insert(w.join(" "));
            }
        }
        for g in own {
            *grams.entry(g).or_default() += 1;
        }
    }
    grams
        .into_iter()
        .filter(|(_, c)| *c >= min_scenes)
        .max_by_key(|(_, c)| *c)
}

/// ¿La imagen planeada muestra lo que dice la narración de esta escena? Evita «Frank cae mientras forcejea» donde el
/// texto cuenta que Matt le arranca la mandíbula y lo mata.
pub fn check_narration(narration: &str, brief: &SceneBrief) -> Vec<ValidationIssue> {
    let said = fold(narration);
    let mut shown = fold(&brief.what_happens);
    for c in &brief.characters {
        shown.push(' ');
        shown.push_str(&fold(&c.pose));
    }
    for m in &brief.motion {
        shown.push(' ');
        shown.push_str(&fold(&m.action));
    }
    for o in &brief.objects {
        shown.push(' ');
        shown.push_str(&fold(o));
    }
    let metaphor = brief
        .metaphor
        .as_deref()
        .is_some_and(|m| m.trim().chars().count() >= 20);
    let mut out = Vec::new();
    for a in NARRATED {
        let Some(word) = a.says.iter().find(|w| said.contains(*w)) else {
            continue;
        };
        if metaphor && !a.literal {
            continue;
        }
        let shows = a.shows.iter().any(|w| shown.contains(w));
        let after = a.aftermath.is_empty() || a.aftermath.iter().any(|w| shown.contains(w));
        if !shows || !after {
            out.push(issue(
                &brief.scene_id,
                "/what_happens",
                format!(
                    "la narración dice «{word}…» y el plan de la escena no lo muestra{}",
                    if shows {
                        " (falta cómo queda la víctima)"
                    } else {
                        ""
                    }
                ),
                a.hint,
            ));
        }
    }
    out
}

/// Reglas de UNA escena. `previous` es la anterior en el orden del video (si la hay).
pub fn check_brief(brief: &SceneBrief, previous: Option<&SceneBrief>) -> Vec<ValidationIssue> {
    let s = brief.scene_id.as_str();
    let mut errors = Vec::new();
    for (i, c) in brief.characters.iter().enumerate() {
        if stands_in(&c.pose) || stands_in(&c.expression) || stands_in(&c.who) {
            errors.push(issue(
                s,
                &format!("/characters/{i}"),
                format!("«{}» aparece como sombra, silueta o símbolo", c.who),
                "quien actúa se dibuja con cuerpo, rostro, ropa y expresión (según la ficha verificada); las sombras solo van como efecto de luz",
            ));
        }
    }
    if words(&brief.what_happens) < 6 || brief.what_happens.chars().count() > 400 {
        errors.push(issue(
            s,
            "/what_happens",
            "what_happens debe ser una frase de 6 a 60 palabras que diga qué ocurre y qué se VE",
            "describe la acción con un verbo («Matt corre hacia la salida mientras el barro le cubre un brazo»), no el tema",
        ));
    }
    if brief.place.trim().chars().count() < 3 {
        errors.push(issue(
            s,
            "/place",
            "falta el lugar",
            "di dónde ocurre (interior o exterior, rasgos del sitio)",
        ));
    }
    if brief.mood_and_light.trim().chars().count() < 3 {
        errors.push(issue(
            s,
            "/mood_and_light",
            "falta la emoción y la luz",
            "p. ej. «tensión, luz roja de emergencia»",
        ));
    }
    let moving: Vec<_> = brief
        .motion
        .iter()
        .filter(|m| m.piece.trim().len() >= 2 && words(&m.action) >= 2)
        .collect();
    if moving.len() < 2 {
        errors.push(issue(
            s,
            "/motion",
            "hacen falta al menos dos piezas que se mueven, cada una con piece y action",
            "p. ej. {piece:\"diablo\", action:\"entra por la izquierda con rebote al empezar\"} y {piece:\"nubes\", action:\"cruzan lento todo el tiempo\"}",
        ));
    }
    let text = brief.what_happens.to_lowercase();
    let acts = ACTION_STEMS.iter().any(|stem| text.contains(stem));
    if acts
        && !brief.characters.is_empty()
        && brief.characters.iter().all(|c| c.body == PlanBody::Bust)
    {
        errors.push(issue(
            s,
            "/characters",
            "la escena cuenta una acción pero todos los personajes están en busto",
            "una acción se ve con el cuerpo: pon body=full o half en quien actúa (y un plano medium, full_body o wide)",
        ));
    }
    if (brief.shot == PlanShot::FullBody
        && brief.characters.iter().any(|c| c.body != PlanBody::Full))
        || (brief.shot == PlanShot::Wide
            && brief.characters.iter().any(|c| c.body == PlanBody::Bust))
    {
        errors.push(issue(
            s,
            "/characters",
            "full_body exige figuras enteras y wide no admite personajes en busto",
            "en un plano general o de cuerpo completo las figuras se ven enteras (body=full)",
        ));
    }
    // Lo genérico no cuenta: cada escena se describe con sus propias palabras y con lo que hay en ella.
    let norm = |t: &str| {
        t.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let what = norm(&brief.what_happens);
    for (n, c) in brief.characters.iter().enumerate() {
        if norm(&c.pose) == what || words(&c.pose) < 3 {
            errors.push(issue(
                s,
                &format!("/characters/{n}/pose"),
                "la pose de cada personaje debe decir qué hace su cuerpo, con sus propias palabras (no repetir la frase de la escena)",
                "p. ej. «corre encorvado, un brazo cubriéndose la cara» o «retrocede un paso con las palmas arriba»",
            ));
        }
    }
    if brief.objects.iter().filter(|o| o.trim().len() >= 3).count() == 0 {
        errors.push(issue(
            s,
            "/objects",
            "faltan los objetos o rasgos del lugar que cuentan la historia",
            "nombra al menos uno: la jeringa, el cartel de neón, la cámara de cine, los contenedores…",
        ));
    }
    if brief.motion.iter().any(|m| norm(&m.action) == what) {
        errors.push(issue(
            s,
            "/motion",
            "una acción de movimiento repite la frase de la escena",
            "di cómo se mueve la pieza (entra por la izquierda corriendo, cae despacio, parpadea)",
        ));
    }
    let crowd_ok = matches!(brief.shot, PlanShot::Wide | PlanShot::TopDown);
    if brief.characters.len() > 4 && !crowd_ok {
        errors.push(issue(
            s,
            "/characters",
            "demasiados personajes para este plano: se amontonan",
            "usa wide o top_down para una multitud, o deja como máximo 4 personajes principales en esta escena",
        ));
    }
    if let Some(moment) = brief.key_moment.as_deref().filter(|m| !m.trim().is_empty()) {
        let rich = matches!(
            brief.shot,
            PlanShot::Wide
                | PlanShot::FullBody
                | PlanShot::LowAngle
                | PlanShot::Subjective
                | PlanShot::TopDown
        );
        if !rich
            || brief.motion.len() < 3
            || brief.objects.len() < 3
            || words(&brief.mood_and_light) < 4
        {
            errors.push(issue(
                s,
                "/key_moment",
                format!("«{moment}» es un momento imprescindible y necesita más detalle"),
                "plano wide, full_body, low_angle, subjective o top_down; al menos 3 piezas que se mueven, 3 objetos o rasgos del lugar y una luz descrita con 4 palabras o más",
            ));
        }
    }
    if let Some(prev) = previous {
        if words(&brief.different_from_previous) < 4 {
            errors.push(issue(
                s,
                "/different_from_previous",
                "di en qué se distingue de la escena anterior",
                "cambia plano, lugar o composición y descríbelo en una frase",
            ));
        }
        if !brief.before_after
            && prev.shot == brief.shot
            && prev.place.trim().eq_ignore_ascii_case(brief.place.trim())
        {
            errors.push(issue(
                s,
                "/shot",
                "mismo plano y mismo lugar que la escena anterior",
                "cambia el plano (wide, medium, full_body, detail, top_down, low_angle, subjective) o el lugar; si es la segunda toma de un antes y después, marca before_after: true",
            ));
        }
    }
    errors
}

/// Reglas del conjunto, cuando ya están planeadas todas las escenas (en el orden del video). Devuelve problemas en
/// palabras; vacío = el plan tiene la variedad que necesita un video.
pub fn check_plan(ordered: &[&SceneBrief]) -> Vec<String> {
    let mut problems = Vec::new();
    let n = ordered.len();
    if n < 4 {
        return problems;
    }
    // Texto de relleno repetido entre escenas (poses o movimientos copiados).
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let norm = |t: &str| {
        t.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    for b in ordered {
        let mut own = std::collections::BTreeSet::new();
        for c in &b.characters {
            own.insert(norm(&c.pose));
        }
        for m in &b.motion {
            own.insert(norm(&m.action));
        }
        for t in own {
            *seen.entry(t).or_default() += 1;
        }
    }
    if let Some((text, count)) = seen
        .iter()
        .filter(|(_, c)| **c >= 3)
        .max_by_key(|(_, c)| **c)
    {
        let short: String = text.chars().take(60).collect();
        problems.push(format!(
            "el texto «{short}» se repite en {count} escenas: describe cada escena con sus propias palabras"
        ));
    }
    // Frases de plantilla: la misma de cuatro palabras en muchas escenas (con una palabra cambiada cada vez).
    if n >= 12 {
        let mut grams: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        for b in ordered {
            let mut text = format!("{} {}", b.what_happens, b.different_from_previous);
            for c in &b.characters {
                text.push(' ');
                text.push_str(&c.pose);
            }
            for m in &b.motion {
                text.push(' ');
                text.push_str(&m.action);
            }
            let words: Vec<String> = fold(&text)
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .map(str::to_string)
                .collect();
            let mut own = std::collections::BTreeSet::new();
            for w in words.windows(4) {
                if w.iter().any(|x| x.chars().count() >= 5) {
                    own.insert(w.join(" "));
                }
            }
            for g in own {
                *grams.entry(g).or_default() += 1;
            }
        }
        let limit = (n * 3 / 10).max(6);
        if let Some((gram, count)) = grams
            .iter()
            .filter(|(_, c)| **c >= limit)
            .max_by_key(|(_, c)| **c)
        {
            problems.push(format!(
                "la frase «{gram}» aparece en {count} de {n} escenas: es una plantilla con palabras cambiadas; escribe cada escena con sus propias palabras, pensando qué ocurre en ese momento de la historia y cómo se ve"
            ));
        }
    }
    let mut run = 1;
    for w in ordered.windows(2) {
        run = if w[0].shot == w[1].shot { run + 1 } else { 1 };
        if run > 2 {
            problems.push(format!(
                "tres escenas seguidas con el mismo plano en {} (cambia el de una de ellas)",
                w[1].scene_id
            ));
            break;
        }
    }
    let share = |pred: &dyn Fn(&SceneBrief) -> bool| {
        ordered.iter().filter(|b| pred(b)).count() as f32 / n as f32
    };
    for shot in [
        PlanShot::Wide,
        PlanShot::Medium,
        PlanShot::FullBody,
        PlanShot::Detail,
        PlanShot::TopDown,
        PlanShot::LowAngle,
        PlanShot::Subjective,
    ] {
        if share(&|b| b.shot == shot) > 0.4 {
            problems.push(format!(
                "más del 40 % de las escenas usan el mismo plano ({shot:?}): varía el encuadre"
            ));
        }
    }
    let bust = share(&|b| {
        !b.characters.is_empty() && b.characters.iter().all(|c| c.body == PlanBody::Bust)
    });
    if bust > 0.3 {
        problems.push(format!(
            "{:.0} % de las escenas son solo bustos: mínimo la mitad de las escenas con acción deben mostrar el cuerpo",
            bust * 100.0
        ));
    }
    if n >= 12 {
        // Un video con pocos lugares repite el mismo fondo escena tras escena.
        let clusters = place_clusters(ordered.iter().map(|b| b.place.as_str()));
        let need = n.div_ceil(10);
        if clusters.len() < need {
            problems.push(format!(
                "solo {} lugares distintos para {n} escenas (mínimo {need}): cada lugar de la historia lleva su propio fondo; busca dónde ocurre cada hecho y varía",
                clusters.len()
            ));
        }
        let cap = (n / 4).max(8);
        if let Some((place, count)) = clusters.first().filter(|(_, c)| *c > cap) {
            problems.push(format!(
                "el lugar «{place}» ocupa {count} de {n} escenas (máximo {cap}): reparte la acción en otros lugares o cambia el fondo del que se repite"
            ));
        }
    }
    if n >= 8 {
        if share(&|b| matches!(b.shot, PlanShot::Wide | PlanShot::FullBody)) < 0.15 {
            problems.push(
                "faltan planos generales o de cuerpo completo (al menos el 15 % de las escenas)"
                    .into(),
            );
        }
        if !ordered.iter().any(|b| b.shot == PlanShot::Detail) {
            problems.push(
                "falta al menos un plano detalle (un objeto o una mano que cuente algo)".into(),
            );
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brief(id: &str, shot: PlanShot, place: &str, body: PlanBody) -> SceneBrief {
        SceneBrief {
            scene_id: id.into(),
            what_happens: "Matt corre hacia la salida mientras el barro le cubre un brazo".into(),
            place: place.into(),
            shot,
            characters: vec![PlanCharacter {
                who: "Matt".into(),
                pose: format!("corre hacia la cámara en {id}"),
                body,
                expression: "pánico".into(),
            }],
            objects: vec![format!("linterna rota de {id}")],
            motion: vec![
                PlanMotion {
                    piece: "matt".into(),
                    action: format!("entra corriendo por la izquierda en {id}"),
                },
                PlanMotion {
                    piece: "humo".into(),
                    action: format!("sube lento en {id}"),
                },
            ],
            mood_and_light: "tensión, luz roja de emergencia".into(),
            different_from_previous: "pasa del interior al exterior con plano general".into(),
            metaphor: None,
            key_moment: None,
            before_after: false,
        }
    }

    #[test]
    fn characters_cannot_be_shadows_or_silhouettes() {
        let mut b = brief("e1", PlanShot::Wide, "alfombra roja", PlanBody::Full);
        assert!(check_brief(&b, None).is_empty());
        b.characters[0].pose = "una silueta oscura camina entre la multitud".into();
        let errors = check_brief(&b, None);
        assert!(
            errors.iter().any(|e| e.path.ends_with("/characters/0")),
            "{errors:?}"
        );
    }

    #[test]
    fn boilerplate_poses_missing_objects_and_overcrowding_are_rejected() {
        let mut b = brief("s01", PlanShot::Medium, "pasillo", PlanBody::Full);
        b.characters[0].pose = b.what_happens.clone();
        b.objects.clear();
        b.characters = (0..5).map(|_| b.characters[0].clone()).collect();
        let paths: Vec<String> = check_brief(&b, None).into_iter().map(|i| i.path).collect();
        for p in ["/pose", "/objects", "/characters"] {
            assert!(paths.iter().any(|x| x.contains(p)), "{p}: {paths:?}");
        }
    }

    #[test]
    fn a_key_moment_needs_more_detail() {
        let mut b = brief("s01", PlanShot::Medium, "club", PlanBody::Full);
        b.key_moment = Some("la pelea del club".into());
        assert!(
            check_brief(&b, None)
                .iter()
                .any(|i| i.path.ends_with("/key_moment"))
        );
        b.shot = PlanShot::Wide;
        b.motion.push(PlanMotion {
            piece: "multitud".into(),
            action: "se abre en círculo alrededor".into(),
        });
        b.objects = vec![
            "barra".into(),
            "luces de neón".into(),
            "mesas volcadas".into(),
        ];
        b.mood_and_light = "caos, luz roja y humo".into();
        assert!(
            check_brief(&b, None).is_empty(),
            "{:?}",
            check_brief(&b, None)
        );
    }

    #[test]
    fn copied_boilerplate_across_scenes_is_a_plan_problem() {
        let mut v: Vec<SceneBrief> = (0..6)
            .map(|i| {
                brief(
                    &format!("s{i:02}"),
                    [PlanShot::Wide, PlanShot::Medium, PlanShot::FullBody][i % 3],
                    &format!("lugar {i}"),
                    PlanBody::Full,
                )
            })
            .collect();
        for b in &mut v {
            b.motion[1].action = "luz y reflejos se desplazan por el escenario".into();
        }
        let refs: Vec<&SceneBrief> = v.iter().collect();
        assert!(
            check_plan(&refs).iter().any(|p| p.contains("se repite")),
            "{:?}",
            check_plan(&refs)
        );
    }

    #[test]
    fn a_scene_that_shows_an_action_with_the_body_passes() {
        assert!(
            check_brief(
                &brief("s01", PlanShot::FullBody, "pasillo", PlanBody::Full),
                None
            )
            .is_empty()
        );
    }

    #[test]
    fn an_action_told_with_busts_is_rejected_and_so_is_a_wide_shot_of_busts() {
        let e = check_brief(
            &brief("s02", PlanShot::Medium, "pasillo", PlanBody::Bust),
            None,
        );
        assert!(e.iter().any(|i| i.path.ends_with("/characters")), "{e:?}");
        let e = check_brief(
            &brief("s02", PlanShot::Wide, "pasillo", PlanBody::Bust),
            None,
        );
        assert!(e.iter().any(|i| i.message.contains("wide")), "{e:?}");
    }

    #[test]
    fn it_needs_two_moving_pieces_a_place_and_what_changes() {
        let mut b = brief("s02", PlanShot::Medium, "pasillo", PlanBody::Full);
        b.motion.truncate(1);
        b.place = String::new();
        b.different_from_previous = "igual".into();
        let prev = brief("s01", PlanShot::Medium, "", PlanBody::Full);
        let paths: Vec<String> = check_brief(&b, Some(&prev))
            .into_iter()
            .map(|i| i.path)
            .collect();
        for p in ["/motion", "/place", "/different_from_previous"] {
            assert!(paths.iter().any(|x| x.ends_with(p)), "{p}: {paths:?}");
        }
    }

    #[test]
    fn a_before_after_pair_may_repeat_shot_and_place() {
        let prev = brief("s01", PlanShot::Medium, "Sala", PlanBody::Full);
        let mut b = brief("s02", PlanShot::Medium, "sala", PlanBody::Full);
        b.before_after = true;
        b.different_from_previous = "misma puerta, ahora cerrada".into();
        assert!(check_brief(&b, Some(&prev)).is_empty());
    }

    #[test]
    fn the_same_shot_in_the_same_place_twice_in_a_row_is_rejected() {
        let prev = brief("s01", PlanShot::Medium, "Sala", PlanBody::Full);
        let b = brief("s02", PlanShot::Medium, "sala", PlanBody::Full);
        assert!(
            check_brief(&b, Some(&prev))
                .iter()
                .any(|i| i.path.ends_with("/shot"))
        );
    }

    #[test]
    fn the_same_place_is_recognised_across_hour_and_phrasing_and_few_places_are_reported() {
        assert!(same_place(
            "Oficina de Szabo, interior noche",
            "oficina de Szabo de día"
        ));
        assert!(!same_place("Oficina de Szabo", "Alfombra roja del estreno"));
        let shots = [
            PlanShot::Wide,
            PlanShot::Medium,
            PlanShot::FullBody,
            PlanShot::Detail,
        ];
        let mk = |places: &dyn Fn(usize) -> String| -> Vec<SceneBrief> {
            (0..20)
                .map(|i| brief(&format!("e{i}"), shots[i % 4], &places(i), PlanBody::Full))
                .collect()
        };
        let one = mk(&|_| "oficina de cristal con vista a la ciudad".into());
        let refs: Vec<&SceneBrief> = one.iter().collect();
        let text = check_plan(&refs).join(" | ");
        assert!(
            text.contains("lugares distintos") && text.contains("ocupa"),
            "{text}"
        );
        let many = mk(&|i| format!("escenario{} unico{}", i / 2, i / 2));
        let refs: Vec<&SceneBrief> = many.iter().collect();
        let text = check_plan(&refs).join(" | ");
        assert!(
            !text.contains("lugares distintos") && !text.contains("ocupa"),
            "{text}"
        );
    }

    #[test]
    fn disparan_as_in_emotions_trigger_changes_is_not_a_shooting() {
        let mut b = brief("s28", PlanShot::FullBody, "laboratorio", PlanBody::Full);
        b.what_happens = "Caitlyn anota mientras Matt cambia de cara a mitad del cuerpo".into();
        assert!(
            check_narration(
                "Caitlyn estudia cómo sus emociones disparan los cambios.",
                &b
            )
            .is_empty()
        );
        assert!(!check_narration("Szabo resuelve la duda disparándoles a ambos.", &b).is_empty());
    }

    #[test]
    fn the_plan_must_show_what_the_narration_says() {
        let mut b = brief("s32", PlanShot::Medium, "oficina", PlanBody::Full);
        b.what_happens = "Frank cae mientras forcejea con Matt en la oficina".into();
        b.characters[0].pose = "se abalanza sobre el administrador".into();
        let narration = "En el forcejeo Matt pierde el control. Le arranca la mandíbula a Frank sin querer y lo mata.";
        let errs = check_narration(narration, &b);
        assert!(!errs.is_empty(), "{errs:?}");
        b.what_happens =
            "Matt hunde su mano de barro en la cara de Frank y le arranca la mandíbula".into();
        b.characters[0].pose = "empuja a Frank contra el escritorio y lo desgarra".into();
        b.motion[1].action = "Frank se desploma sobre la alfombra, inmóvil".into();
        assert!(
            check_narration(narration, &b).is_empty(),
            "{:?}",
            check_narration(narration, &b)
        );
        // Una metáfora no exime de mostrar una muerte, pero sí de un beso.
        b.what_happens = "Matt y Caitlyn comparten un silencio frente a la ventana".into();
        b.characters[0].pose = "mira por la ventana".into();
        b.motion[1].action = "cae la lluvia".into();
        assert!(!check_narration("Llegan a besarse, pero Caitlyn se aparta.", &b).is_empty());
        b.metaphor = Some("dos sombras que se acercan en el cristal empañado".into());
        assert!(check_narration("Llegan a besarse, pero Caitlyn se aparta.", &b).is_empty());
        assert!(!check_narration("Matt lo mata sin remedio.", &b).is_empty());
    }

    #[test]
    fn a_template_phrase_repeated_in_many_scenes_is_a_plan_problem() {
        let shots = [
            PlanShot::Wide,
            PlanShot::Medium,
            PlanShot::FullBody,
            PlanShot::Detail,
        ];
        let many: Vec<SceneBrief> = (0..20)
            .map(|i| {
                let mut b = brief(
                    &format!("e{i}"),
                    shots[i % 4],
                    &format!("lugar{i} unico{i}"),
                    PlanBody::Full,
                );
                b.different_from_previous =
                    format!("Cambia el foco hacia personaje{i} en espacio{i}");
                b.what_happens =
                    format!("Personaje{i} cruza la calle{i} despacio mientras observa");
                b
            })
            .collect();
        let refs: Vec<&SceneBrief> = many.iter().collect();
        let text = check_plan(&refs).join(" | ");
        assert!(text.contains("es una plantilla"), "{text}");
    }

    #[test]
    fn a_plan_of_all_busts_with_one_shot_has_problems_and_a_varied_one_does_not() {
        let same: Vec<SceneBrief> = (0..10)
            .map(|i| {
                brief(
                    &format!("s{i:02}"),
                    PlanShot::Medium,
                    "mostrador",
                    PlanBody::Bust,
                )
            })
            .collect();
        let refs: Vec<&SceneBrief> = same.iter().collect();
        let problems = check_plan(&refs);
        assert!(problems.len() >= 3, "{problems:?}");
        let shots = [
            PlanShot::Wide,
            PlanShot::Medium,
            PlanShot::FullBody,
            PlanShot::Detail,
            PlanShot::LowAngle,
            PlanShot::Medium,
            PlanShot::TopDown,
            PlanShot::FullBody,
            PlanShot::Subjective,
            PlanShot::Wide,
        ];
        let varied: Vec<SceneBrief> = shots
            .iter()
            .enumerate()
            .map(|(i, s)| {
                brief(
                    &format!("s{i:02}"),
                    *s,
                    &format!("lugar {i}"),
                    PlanBody::Full,
                )
            })
            .collect();
        let refs: Vec<&SceneBrief> = varied.iter().collect();
        assert!(check_plan(&refs).is_empty(), "{:?}", check_plan(&refs));
    }
}
