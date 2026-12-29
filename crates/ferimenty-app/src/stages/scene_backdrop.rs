//! Elección local del escenario. [`resolve`] es el único sitio que decide el fondo de un plano
//! automático: lo demás (autor, director, puesta en escena) solo propone.
use ferimenty_domain::{ActionSource, SceneDirection};
use ferimenty_scene::AssetCatalog;

fn place_words(text: &str) -> String {
    let folded = ferimenty_playbook::brief::fold(&text.to_lowercase());
    let words = folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    format!(" {} ", words.join(" "))
}

/// El agua por sí sola no sitúa la escena. Distinguir las pistas de inmersión de
/// las de superficie antes de aceptar el escenario sugerido por el director.
fn natural_backdrop(words: &str) -> Option<&'static str> {
    let has = |terms: &[&str]| {
        terms
            .iter()
            .any(|term| words.contains(&format!(" {term} ")))
    };
    if has(&[
        "acuario",
        "pecera",
        "piscina",
        "pantalla",
        "fotografia",
        "cartel",
        "dibujo de",
        "maqueta",
        "mar de dudas",
        "mar de gente",
        "bosque de edificios",
        "no hay bosque",
        "no es un bosque",
        "no esta en el mar",
        "no esta bajo el agua",
        "no se sumerge",
        "nivel del mar",
    ]) {
        return None;
    }
    let swimmer = has(&[
        "delfin",
        "delfines",
        "ballena",
        "ballenas",
        "tiburon",
        "tiburones",
        "orca",
        "orcas",
        "pulpo",
        "pulpos",
        "buzo",
        "buceador",
        "tortuga marina",
    ]);
    let sea = has(&[
        "mar abierto",
        "alta mar",
        "en el mar",
        "sobre el mar",
        "superficie del mar",
        "oceano",
        "costa marina",
    ]);
    let surface = has(&[
        "sale a la superficie",
        "sube a la superficie",
        "emerge",
        "asoma",
        "sobre el agua",
        "salta fuera del agua",
    ]);
    let deep = has(&[
        "fondo marino",
        "fondo del mar",
        "arrecife",
        "profundidades del oceano",
        "bajo la superficie del mar",
    ]);
    let underwater = has(&[
        "bajo el agua",
        "se sumerge",
        "sumergido",
        "sumergida",
        "bucea",
    ]);
    let forest = has(&["bosque", "bosques", "pinar", "arboleda"]);
    let marine = if surface && (swimmer || sea) {
        Some("mar-abierto")
    } else if deep || (underwater && (swimmer || sea)) {
        Some("bajo-agua")
    } else if sea {
        Some("mar-abierto")
    } else {
        None
    };
    match (forest, marine) {
        (true, None) => Some("bosque"),
        (true, Some(_)) => None,
        (false, scene) => scene,
    }
}

/// ¿La historia se cuenta desde la superficie del mar? Lo hondo, o un buzo o submarino, lo niega.
pub(super) fn at_the_surface(told: &[&str]) -> bool {
    let words: Vec<String> = told
        .iter()
        .flat_map(|t| {
            t.to_lowercase()
                .split(|c: char| !c.is_alphabetic())
                .map(ferimenty_playbook::brief::fold)
                .collect::<Vec<_>>()
        })
        .collect();
    let any = |list: &str| words.iter().any(|w| listed(list, w));
    let deep = words.iter().any(|w| w.starts_with("sumerg"))
        || any("fondo arrecife profundidades buzo buzos buceador submarino bucea bucean")
        || words
            .windows(2)
            .any(|w| w[0] == "bajo" && matches!(w[1].as_str(), "el" | "del"));
    !deep
        && any(
            "roca rocas barco barcos bote velero lancha canoa marinero marineros marinera \
               pescador pescadores pirata piratas capitan orilla",
        )
}

/// Lugares que el sujeto y su acción implican sin nombrarlos.
const IMPLIED: &[(&str, &str, &str)] = &[
    (
        "mar-abierto",
        "barco velero bote lancha canoa buque",
        "navega navegan zarpa zarpan flota flotan",
    ),
    (
        "bajo-agua",
        "pez peces pececito pececitos",
        "nada nadan bucea bucean",
    ),
    (
        "calle",
        "coche auto carro camion autobus taxi moto",
        "avanza avanzan frena frenan arranca arrancan circula circulan",
    ),
    (
        "cocina",
        "",
        "cocina cocinan cocinar guisa guisan hornea hornean",
    ),
    (
        "espacio",
        "astronauta astronautas cohete nave satelite",
        "flota flotan orbita orbitan",
    ),
];

fn implied_backdrop(words: &str) -> Option<&'static str> {
    let said: Vec<&str> = words.split_whitespace().collect();
    let any = |list: &str| said.iter().any(|w| listed(list, w));
    if words.contains(" en el fondo ")
        && any("pez peces pulpo ballena delfin tiburon sirena medusa buzo buceador caballito")
    {
        return Some("bajo-agua");
    }
    if words.contains(" en la luna ") {
        return Some("luna");
    }
    if any("marte") || words.contains(" planeta rojo ") {
        return Some("planeta-rojo");
    }
    if any("planeta jupiter saturno venus mercurio neptuno urano") {
        return Some("espacio");
    }
    IMPLIED.iter().find_map(|(id, subjects, verbs)| {
        let acts = said.iter().enumerate().any(|(i, w)| {
            // «La cocina» es el sitio, no la acción.
            listed(verbs, w) && (i == 0 || !is_article(said[i - 1]))
        });
        let subject = subjects.is_empty() || said.iter().any(|w| listed(subjects, w));
        (acts && subject && AssetCatalog::embedded().backdrops.contains_key(*id)).then_some(*id)
    })
}

/// Fondos en los que no se puede estar sin que el relato lo diga: una propuesta sola no los
/// establece (hace falta la voz, la memoria o la secuencia).
const NEEDS_EVIDENCE: &[&str] = &["interior-cuerpo", "bajo-agua", "mar-abierto", "espacio"];

/// ¿Este fondo solo se pone cuando la voz lo sostiene?
pub(super) fn needs_evidence(id: &str) -> bool {
    NEEDS_EVIDENCE.contains(&id)
}

pub(super) const NAMED: &str = "la narración sitúa aquí la acción";

pub(super) const UNKNOWN_DESTINATION: &str =
    "la narración cuenta un traslado sin un destino reconocible";

/// Alias del catálogo que solos no nombran un sitio («venas», «campo de estudio», «las estrellas»).
const AMBIGUOUS_ALIASES: &[&str] = &[
    "clase",
    "trabajo",
    "polo",
    "camino",
    "cubierta",
    "estancia",
    "sangre",
    "vena",
    "venas",
    "organismo",
    "estudio",
    "estanteria",
    "cuarto",
    "casa",
    "campo",
    "cumbre",
    "planeta",
    "universo",
    "estrellas",
    "edificios",
    "urbano",
    "pueblo",
    "espacio",
];

/// Formas verbales de desplazamiento (plegadas), agrupadas por verbo. Solas no sacan de ningún
/// sitio: hace falta un destino que sea un lugar o una salida explícita.
const TRAVEL_VERBS: &str = "llego llega llegan llegaron llegamos \
    entro entra entran entraron entramos \
    regreso regresa regresan regresaron volvio vuelve vuelven volvieron \
    viajo viaja viajan viajaron partio partieron huyo huyeron mudo mudaron \
    fue fui fueron fuimos voy va vamos van iba iban \
    camino camina caminan caminaron corrio corre corren corrieron \
    salio sale salen salieron subio sube suben subieron bajaron marcho marcha marcharon \
    abandono abandona abandonaron alejo alejaron";

/// Sitios que el catálogo no dibuja: ir a uno sí deja atrás el lugar anterior.
const OTHER_PLACES: &str = "aldea pais isla desierto puerto granja fabrica oficina escuela colegio \
    iglesia castillo cueva valle rio playa aeropuerto mercado tienda hotel museo cine teatro \
    restaurante bar laboratorio almacen sotano bodega villa capital campamento cabana refugio faro";

/// Sujetos que «llegan» o «se van» sin mover a nadie.
const NOT_TRAVELERS: &str = "carta paquete noticia mensaje luz sonido olor ruido voz rumor \
    invierno verano otono primavera viento agua humo sol luna";

/// Sitios propios en los que «en su…» sigue siendo un lugar («en su estación favorita» no lo es).
const OWNED_PLACES: &[&str] = &["habitacion", "cocina", "taller", "biblioteca"];

fn listed(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|known| known == word)
}

/// Dónde venía la historia antes de este plano. Se deriva de los planos anteriores; no se guarda.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum Sequence {
    #[default]
    Start,
    At(String),
    /// Se marchó (de ese lugar, si se sabía) sin un destino que se pueda dibujar.
    Left(Option<String>),
}

#[derive(Clone, Debug, Default)]
pub(super) struct Story {
    pub sequence: Sequence,
    /// Fondos del catálogo que nombra `setting.place` de la memoria.
    pub memory: Vec<String>,
    /// Relato con lugares que persisten; las piezas informativas exigen la voz en cada plano.
    pub narrative: bool,
}

impl Story {
    /// `previous`: narración y fondo final de cada plano anterior, del más antiguo al más reciente.
    pub(super) fn new<'a>(
        memory_place: Option<&str>,
        previous: impl IntoIterator<Item = (String, Option<&'a str>)>,
        narrative: bool,
    ) -> Self {
        let memory = memory_place.map(memory_places).unwrap_or_default();
        let mut sequence = Sequence::Start;
        for (narration, scene) in previous {
            if let Some(scene) = scene {
                sequence = Sequence::At(scene.to_owned());
                continue;
            }
            // Un plano sin fondo (detalle, infografía) no borra el lugar, salvo que la voz se mude.
            match evidence(&narration) {
                Evidence::Place(id) => sequence = Sequence::At(id),
                Evidence::Departed => {
                    sequence = Sequence::Left(match sequence {
                        Sequence::At(id) => Some(id),
                        Sequence::Left(id) => id,
                        Sequence::Start => single(&memory),
                    });
                }
                Evidence::None => {}
            }
        }
        Self {
            sequence,
            memory,
            narrative,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Place {
    pub id: Option<String>,
    pub reason: &'static str,
}

fn place(id: Option<String>, reason: &'static str) -> Place {
    Place { id, reason }
}

/// La decisión del usuario manda y no se reescribe.
pub(super) fn deliberate(direction: Option<&SceneDirection>) -> bool {
    direction.is_some_and(|d| {
        d.user_note.is_some()
            || d.visual_action
                .as_ref()
                .is_some_and(|a| a.source == ActionSource::User)
    })
}

/// El fondo de un plano y su motivo. `proposed` es lo que pusieron el autor, el director o la
/// puesta en escena: nunca basta para cambiar un lugar confirmado.
pub(super) fn resolve(
    story: &Story,
    narration: &str,
    direction: Option<&SceneDirection>,
    proposed: Option<&str>,
) -> Place {
    let proposed = proposed.filter(|id| AssetCatalog::embedded().backdrops.contains_key(*id));
    if deliberate(direction) {
        return place(proposed.map(str::to_owned), "lo decidió el usuario");
    }
    let found = evidence(narration);
    if let Evidence::Place(id) = found {
        return place(Some(id), NAMED);
    }
    if !story.narrative {
        let words = place_words(narration);
        let mentioned = proposed.filter(|id| {
            !NEEDS_EVIDENCE.contains(id)
                && AssetCatalog::embedded()
                    .backdrops
                    .get(*id)
                    .is_some_and(|def| {
                        std::iter::once(&def.label)
                            .chain(&def.aliases)
                            .any(|alias| words.contains(&place_words(alias)))
                    })
        });
        return place(
            mentioned.map(str::to_owned).or_else(|| infer(narration)),
            "es el que menciona la narración",
        );
    }
    if found == Evidence::Departed {
        return place(None, UNKNOWN_DESTINATION);
    }
    let (departed, left) = match &story.sequence {
        Sequence::At(id) => {
            return place(Some(id.clone()), "continúa el lugar de la secuencia");
        }
        Sequence::Start => {
            if let Some(id) = single(&story.memory) {
                return place(Some(id), "es el lugar de la historia");
            }
            (false, None)
        }
        Sequence::Left(id) => (true, id.as_deref()),
    };
    // Todavía no hay lugar confirmado: solo la voz puede establecer el primero.
    let fits = |id: &str| {
        left != Some(id)
            && (departed || story.memory.is_empty() || story.memory.iter().any(|known| known == id))
    };
    match infer(narration).filter(|id| fits(id)) {
        Some(id) => place(Some(id), "es el que menciona la narración"),
        None => place(None, "no hay un lugar confirmado"),
    }
}

/// El escenario que nombra la voz, aunque sea solo de pasada (sirve para establecer el primero).
pub(super) fn infer(narration: &str) -> Option<String> {
    match evidence(narration) {
        Evidence::Place(id) => Some(id),
        _ => {
            let words = place_words(narration);
            natural_backdrop(&words)
                .or_else(|| implied_backdrop(&words))
                .map(str::to_owned)
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Evidence {
    Place(String),
    Departed,
    None,
}

fn single(ids: &[String]) -> Option<String> {
    match ids {
        [id] => Some(id.clone()),
        _ => None,
    }
}

/// El lugar que la idea deja claro: el que implica o, si no, el primero que nombra.
pub(super) fn idea_places(idea: &str) -> Vec<String> {
    if let Some(id) = infer(idea) {
        return vec![id];
    }
    let words = place_words(idea);
    if words.contains(" nivel del mar ") {
        return Vec::new();
    }
    place_names(false)
        .into_iter()
        .filter_map(|(name, id)| {
            let at = words.find(&format!(" {name} "))?;
            Some((at, std::cmp::Reverse(name.len()), id))
        })
        .min()
        .map(|(_, _, id)| id.to_owned())
        .into_iter()
        .collect()
}

fn memory_places(text: &str) -> Vec<String> {
    let words = place_words(text);
    AssetCatalog::embedded()
        .backdrops
        .iter()
        .filter(|(id, _)| !super::scene_check::SKIES.contains(&id.as_str()))
        .filter(|(id, def)| {
            std::iter::once(&def.label)
                .chain(&def.aliases)
                .any(|alias| words.contains(&place_words(alias)))
                || (id.as_str() == "interior-cuerpo" && words.contains(" cuerpo humano "))
        })
        .map(|(id, _)| id.clone())
        .collect()
}

/// Nombres (plegados) con los que un complemento o un destino señalan cada fondo.
fn place_names(travel: bool) -> Vec<(String, &'static str)> {
    let mut names = Vec::new();
    // Los neutros son el recurso sin pista: ninguna palabra los nombra.
    let nameable =
        |id: &str| !id.starts_with("neutro-") && !super::scene_check::SKIES.contains(&id);
    for (id, def) in AssetCatalog::embedded()
        .backdrops
        .iter()
        .filter(|(id, _)| nameable(id))
    {
        for alias in std::iter::once(&def.label).chain(&def.aliases) {
            let name = place_words(alias).trim().to_owned();
            if !AMBIGUOUS_ALIASES.contains(&name.as_str()) {
                names.push((name, id.as_str()));
            }
        }
    }
    if travel {
        names.extend(
            [
                ("casa", "habitacion"),
                ("cuarto", "habitacion"),
                ("pueblo", "ciudad"),
                ("tren", "vagon"),
                ("vagon", "vagon"),
                ("interior del vagon", "vagon"),
                ("mar", "mar-abierto"),
            ]
            .map(|(name, id)| (name.to_owned(), id)),
        );
    }
    names
}

/// Complementos de lugar inequívocos («en la biblioteca», «dentro de su cuerpo»).
fn complements(words: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut add = |phrase: &str, id: &str| {
        for (at, _) in words.match_indices(&format!(" {phrase} ")) {
            let before: Vec<_> = words[..at].split_whitespace().rev().take(3).collect();
            // «como en…», «no está en…», «pensaba en…» o «sintió… dentro de» no sitúan.
            let figurative = before.first().is_some_and(|w| *w == "como")
                || before.iter().any(|w| {
                    matches!(
                        *w,
                        "no" | "pensaba"
                            | "piensa"
                            | "penso"
                            | "pensando"
                            | "sonaba"
                            | "sono"
                            | "recordaba"
                            | "recordo"
                            | "recuerda"
                            | "hablaba"
                            | "hablo"
                            | "sintio"
                            | "sentia"
                            | "siente"
                            | "noto"
                    )
                });
            let mut after = words[at + phrase.len() + 2..].split_whitespace();
            let of = after.next() == Some("de");
            let abstract_space = of && phrase.ends_with("espacio");
            // «en una montaña de papeles» cuenta una cantidad; «de los Andes» nombra un sitio.
            let heap = of
                && (phrase.starts_with("en un") || phrase.starts_with("dentro de un"))
                && after
                    .next()
                    .is_some_and(|w| w.ends_with('s') && !matches!(w, "los" | "las" | "sus"));
            if !figurative && !abstract_space && !heap && !found.iter().any(|f| f == id) {
                found.push(id.to_owned());
            }
        }
    };
    for (name, id) in place_names(false) {
        // El mar tiene sus propias pistas: ver `natural_backdrop`.
        if matches!(id, "mar-abierto" | "bajo-agua") {
            continue;
        }
        if name.starts_with("dentro ") || name.starts_with("ventana ") {
            add(&name, id);
            continue;
        }
        for prefix in [
            "en el",
            "en la",
            "en un",
            "en una",
            "dentro del",
            "dentro de la",
            "dentro de un",
            "dentro de una",
        ] {
            add(&format!("{prefix} {name}"), id);
        }
        for prefix in ["por el", "por la", "junto al", "junto a la"] {
            add(&format!("{prefix} {name}"), id);
        }
        if OWNED_PLACES.contains(&id) {
            add(&format!("en su {name}"), id);
        }
        if matches!(
            name.as_str(),
            "torrente sanguineo" | "calle" | "carretera" | "avenida" | "pasillo" | "bosque"
        ) {
            add(&format!("por el {name}"), id);
            add(&format!("por la {name}"), id);
        }
    }
    // «Casa», «cuarto» o «campo» solos dicen poco; con su preposición sí sitúan.
    for (name, id) in [
        ("cuarto", "habitacion"),
        ("casa", "habitacion"),
        ("campo", "montana"),
        ("pueblo", "ciudad"),
    ] {
        for prefix in [
            "en", "en el", "en la", "en su", "en un", "en una", "por el", "por la", "por su",
        ] {
            let phrase = format!("{prefix} {name}");
            // «El cuarto de hora», «el campo de estudio».
            if !words.contains(&format!(" {phrase} de ")) {
                add(&phrase, id);
            }
        }
    }
    add("en el espacio", "espacio");
    add("en el tren", "vagon");
    add("en el vagon", "vagon");
    add("interior del vagon", "vagon");
    for owner in ["dentro del", "dentro de su", "dentro de tu", "dentro de un"] {
        add(&format!("{owner} cuerpo"), "interior-cuerpo");
        add(&format!("{owner} organismo"), "interior-cuerpo");
    }
    add("dentro de una vena", "interior-cuerpo");
    add("dentro de la vena", "interior-cuerpo");
    found
}

fn is_article(word: &str) -> bool {
    matches!(word, "el" | "la" | "un" | "una" | "su" | "esa" | "ese")
}

/// El nombre de lugar con el que empieza `words`, admitiendo un adjetivo delante
/// («la vieja biblioteca», no «la puerta de la cocina»).
fn place_at<'a>(words: &[&str], names: &'a [(String, &'static str)]) -> Option<Option<&'a str>> {
    let words = match words.first() {
        Some(w) if is_article(w) => &words[1..],
        _ => words,
    };
    let adjective = words.len() > 1 && words[1] != "de";
    let known = names
        .iter()
        .filter(|(name, _)| {
            starts_with_name(words, name) || adjective && starts_with_name(&words[1..], name)
        })
        .max_by_key(|(name, _)| name.len());
    if let Some((_, id)) = known {
        return Some(Some(id));
    }
    let other = words.first().is_some_and(|w| listed(OTHER_PLACES, w))
        || adjective && listed(OTHER_PLACES, words[1]);
    other.then_some(None)
}

/// Traslado de una oración: `Some(Some(id))` con destino, `Some(None)` si sale sin un destino
/// dibujable. Ante la duda, `None`: se conserva el lugar.
fn travel(words: &[&str], names: &[(String, &'static str)]) -> Option<Option<String>> {
    let mut result = None;
    let mut departed = false;
    for (i, &verb) in words.iter().enumerate() {
        if !listed(TRAVEL_VERBS, verb) {
            continue;
        }
        let before = words[..i]
            .iter()
            .rev()
            .find(|w| !matches!(**w, "se" | "me" | "nos" | "ya"))
            .copied()
            .unwrap_or_default();
        // Negado, con un sujeto que no mueve a nadie o el sustantivo («el camino a…»).
        if matches!(before, "no" | "nunca" | "jamas" | "tampoco" | "ni" | "sin")
            || listed(NOT_TRAVELERS, before)
            || verb == "camino" && matches!(before, "el" | "un" | "del" | "de" | "en" | "su")
        {
            continue;
        }
        let rest = &words[i + 1..];
        let reflexive = i > 0 && words[i - 1] == "se";
        let from = matches!(rest.first(), Some(&("de" | "del")))
            && (matches!(rest.get(1), Some(&("alli" | "ahi" | "aqui")))
                || place_at(&rest[1..], names).is_some());
        departed |= match verb {
            "salio" | "sale" | "salen" | "salieron" | "alejo" | "alejaron" => from,
            "abandono" | "abandona" | "abandonaron" => {
                rest.starts_with(&["el", "lugar"]) || place_at(rest, names).is_some()
            }
            "marcho" | "marcha" | "marcharon" => reflexive,
            "fue" | "fueron" => reflexive && (from || matches!(rest.first(), None | Some(&"sin"))),
            _ => false,
        };
        let entering = matches!(verb, "entro" | "entra" | "entran" | "entraron" | "entramos");
        // Un artículo entre el verbo y la preposición es otro sujeto («llega el invierno a…»).
        let object = (0..rest.len().min(3))
            .take_while(|at| !rest[..*at].iter().any(|w| is_article(w)))
            .find_map(|at| {
                let after = &rest[at + 1..];
                let article = after.first().is_some_and(|w| is_article(w) || *w == "casa");
                match rest[at] {
                    "al" => Some(after),
                    "a" | "hasta" | "hacia" if article => Some(after),
                    "hasta" if after.first() == Some(&"al") => Some(&after[1..]),
                    "en" if entering && article => Some(after),
                    _ => None,
                }
            });
        match object.and_then(|object| place_at(object, names)) {
            Some(Some(id)) => result = Some(Some(id.to_owned())),
            Some(None) => departed = true,
            None => {}
        }
    }
    result.or_else(|| departed.then_some(None))
}

fn starts_with_name(words: &[&str], name: &str) -> bool {
    let name: Vec<_> = name.split(' ').collect();
    words.starts_with(&name)
}

/// Lo que la voz demuestra sobre el lugar. Ante la duda, nada.
fn evidence(narration: &str) -> Evidence {
    let names = place_names(true);
    let mut destination = None;
    let mut departed = false;
    let mut located: Vec<String> = Vec::new();
    for clause in narration.split(['.', ',', ';', ':', '!', '?', '¡', '¿']) {
        let words = place_words(clause);
        // Por oración: la negación de una no alcanza a la siguiente.
        for id in complements(&words) {
            if !located.contains(&id) {
                located.push(id);
            }
        }
        match travel(&words.split_whitespace().collect::<Vec<_>>(), &names) {
            Some(Some(id)) => destination = Some(id),
            Some(None) => departed = true,
            None => {}
        }
    }
    if let Some(id) = destination {
        return Evidence::Place(id);
    }
    let words = place_words(narration);
    if located.is_empty()
        && let Some(marine @ ("mar-abierto" | "bajo-agua")) = natural_backdrop(&words)
        && [
            " en el mar ",
            " en el oceano ",
            " en alta mar ",
            " en mar abierto ",
            " sobre el mar ",
            " fondo marino ",
            " fondo del mar ",
            " arrecife ",
            " bajo el agua ",
            " se sumerge ",
            " sumergido ",
            " sumergida ",
            " bucea ",
            " superficie ",
            " sobre el agua ",
            " emerge ",
            " asoma ",
        ]
        .iter()
        .any(|cue| words.contains(cue))
    {
        located.push(marine.to_owned());
    }
    match located.as_slice() {
        [id] => Evidence::Place(id.clone()),
        [] if departed => Evidence::Departed,
        _ => Evidence::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_the_environment_of_the_current_shot() {
        for (voice, scene) in [
            (
                "Un delfín nada de perfil. Su aleta asoma sobre el agua.",
                "mar-abierto",
            ),
            (
                "La ballena azul sube a la superficie y expulsa un chorro.",
                "mar-abierto",
            ),
            ("El buzo se sumerge en el océano.", "bajo-agua"),
            ("Hay corales en el fondo del mar.", "bajo-agua"),
            ("En el pinar caen las primeras hojas.", "bosque"),
            ("En la biblioteca hojeó un libro del océano.", "biblioteca"),
            ("En un taller reparan la rueda.", "taller"),
        ] {
            assert_eq!(infer(voice).as_deref(), Some(scene), "{voice}");
        }
    }

    #[test]
    fn ambiguous_water_objects_and_place_names_are_not_scenery() {
        for voice in [
            "Llenó el vaso de agua.",
            "La ballena de peluche cayó al suelo.",
            "El delfín asoma en una fotografía.",
            "El buzo se sumerge en la piscina.",
            "Una maqueta del bosque.",
            "Marcos mira el marcador.",
            "Un mar de dudas.",
            "Un bosque de edificios.",
            "En el taller y en la cocina.",
            "El nivel del mar aumentó.",
            "La cabaña no está en el mar.",
        ] {
            assert_eq!(infer(voice), None, "{voice}");
        }
    }

    #[test]
    fn only_complements_and_recognized_trips_are_evidence() {
        // Cada frase con su fondo, «-» si no demuestra nada o «x» si sale sin destino.
        for (voice, expected) in [
            ("Un latido le recorría las venas.", "-"),
            ("Sintió un nudo dentro de su cuerpo.", "-"),
            ("El virus se esconde dentro del cuerpo.", "interior-cuerpo"),
            ("Pensaba en la biblioteca de su abuelo.", "-"),
            ("Era su campo de estudio.", "-"),
            ("No dijo nada. En el taller encendió la luz.", "taller"),
            ("Florece en su estación favorita.", "-"),
            ("La llave estaba en una montaña de papeles.", "-"),
            ("Acampó en un bosque de pinos.", "bosque"),
            ("Vivía en la montaña de los Andes.", "montana"),
            (
                "Al caer la tarde llegaron a la vieja biblioteca.",
                "biblioteca",
            ),
            ("Irene regresó a casa.", "habitacion"),
            ("Al caer la tarde llegó a la cafetería.", "cafeteria"),
            ("Salió de la cocina y entró al taller.", "taller"),
            ("Fue a la cocina.", "cocina"),
            ("Caminó hacia la biblioteca.", "biblioteca"),
            ("Fui al taller.", "taller"),
            ("Vamos a la biblioteca.", "biblioteca"),
            ("Ella va a la cafetería.", "cafeteria"),
            ("Se marcharon sin mirar atrás.", "x"),
            ("Se fue.", "x"),
            ("Hugo viajó a una aldea lejana.", "x"),
            ("Salió del taller sin decir nada.", "x"),
            ("Salió de allí.", "x"),
            ("Abandonó la cocina.", "x"),
            ("Rosa volvió a la mesa.", "-"),
            ("Volvió al trabajo.", "-"),
            ("Llegó a la puerta.", "-"),
            ("La luz viaja hasta el ojo.", "-"),
            ("Entró en la conversación.", "-"),
            ("Nunca llegó al parque.", "-"),
            ("No se fue a la cocina.", "-"),
            ("Llega el invierno a la ciudad.", "-"),
            ("La carta llegó a la oficina.", "-"),
            ("Va a cocinar algo.", "-"),
            ("Fue un día raro.", "-"),
            ("El camino a la biblioteca estaba cortado.", "-"),
            ("Llegó la noche.", "-"),
            ("Llegó a la conclusión correcta.", "-"),
            ("Entró en pánico.", "-"),
            ("Volvió a mirar el reloj.", "-"),
            ("El precio subió al doble.", "-"),
            ("Se fue la luz.", "-"),
        ] {
            let expected = match expected {
                "-" => Evidence::None,
                "x" => Evidence::Departed,
                id => Evidence::Place(id.into()),
            };
            assert_eq!(evidence(voice), expected, "{voice}");
        }
    }

    #[test]
    fn after_leaving_only_the_voice_sets_another_place() {
        let story = Story {
            sequence: Sequence::Left(Some("taller".into())),
            memory: vec!["taller".into()],
            narrative: true,
        };
        let proposed = Some("cocina");
        assert_eq!(
            resolve(&story, "Nadie la esperaba.", None, proposed).id,
            None
        );
        let named = resolve(&story, "El parque callaba tras el bosque.", None, proposed);
        assert_eq!(named.id.as_deref(), Some("bosque"));
    }
}
