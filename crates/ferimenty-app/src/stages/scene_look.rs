//! Resuelve una identidad ilustrada estable a partir de la memoria aprobada y del reparto del plano.

use ferimenty_domain::{
    AgeStage, BriefCast, CharacterLook, FacialHair, Garment, HairShape, LookColor, Presentation,
    Project, SceneBrief, SceneDirection, SceneSpec, SkinTone, Staging,
};
use ferimenty_playbook::brief::{directed_symbol, fold};
use ferimenty_playbook::species::{name_key, same_name, species_of};

fn words(text: &str) -> Vec<String> {
    fold(&text.to_lowercase())
        .split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Lo que cuenta la historia sobre quién es `label`: artículo, aposición, concordancia y, si
/// solo hay una persona, «él», «ella» o «un niño». «Lo» y «la» sueltos pueden ser cosas y los
/// plurales son genéricos: no cuentan. Con señales a los dos lados no se decide.
fn told(story: &[&str], label: &str) -> Presentation {
    use ferimenty_playbook::protagonist::{names_a_person, people_named};
    let head = words(label)
        .into_iter()
        .find(|w| !matches!(w.as_str(), "el" | "la" | "un" | "una"))
        .unwrap_or_default();
    let male_article = |w: &str| matches!(w, "el" | "un" | "al" | "del" | "este" | "ese" | "aquel");
    let female_article = |w: &str| matches!(w, "la" | "una" | "esta" | "esa" | "aquella");
    // «El cartero le escribe a Rosa»: quien recibe es otra persona.
    let recipient = story.iter().any(|text| {
        let said = words(text);
        said.windows(2).any(|w| w[0] == "a" && w[1] == head)
    });
    let alone = !recipient && people_named(story, &[], &[]).len() <= 1;
    let (mut female, mut male) = (false, false);
    for text in story {
        for sentence in text.split(['.', '!', '?', ';', ':']) {
            let raw: Vec<String> = sentence
                .split(|c: char| !c.is_alphabetic())
                .filter(|w| !w.is_empty())
                .map(str::to_lowercase)
                .collect();
            let plain: Vec<String> = raw.iter().map(|w| fold(w)).collect();
            let at = |i: usize| plain.get(i).map_or("", String::as_str);
            for i in 0..plain.len() {
                if alone {
                    male |= raw[i] == "él";
                    female |= raw[i] == "ella";
                }
                let noun = at(i);
                let person = names_a_person(noun) && !noun.ends_with('s');
                let before = i.checked_sub(1).map_or("", at);
                // «el maestro», «una piloto»: el artículo de su propio nombre o del único.
                if person && (noun == head || alone) {
                    male |= male_article(before);
                    female |= female_article(before);
                }
                if noun != head || head.is_empty() {
                    continue;
                }
                // «la señora Paz» y «Ramiro, un pescador».
                let title = i.checked_sub(2).map_or("", at);
                if names_a_person(before) {
                    male |= male_article(title);
                    female |= female_article(title);
                }
                if names_a_person(at(i + 2)) {
                    male |= male_article(at(i + 1));
                    female |= female_article(at(i + 1));
                }
                // «Ariel está cansada».
                if matches!(at(i + 1), "esta" | "estaba" | "sigue" | "queda" | "quedo") {
                    let adjective = at(i + 2);
                    male |= ["ado", "ido", "oso"].iter().any(|e| adjective.ends_with(e));
                    female |= ["ada", "ida", "osa"].iter().any(|e| adjective.ends_with(e));
                }
            }
        }
    }
    match (female, male) {
        (true, false) => Presentation::Feminine,
        (false, true) => Presentation::Masculine,
        _ => Presentation::Unspecified,
    }
}

/// La idea y todas las narraciones: el aspecto sale de la historia entera y no cambia de toma.
pub(super) fn story_of(p: &Project) -> Vec<&str> {
    std::iter::once(p.prompt_inicial.as_str())
        .chain(p.beats.iter().map(|b| b.texto_narracion.as_str()))
        .collect()
}

fn presentation(label: &str, traits: &str, told: Presentation) -> Presentation {
    let normalized = fold(&traits.to_lowercase());
    if normalized.contains("no binario") || normalized.contains("no binaria") {
        return Presentation::Unspecified;
    }
    let description = words(traits);
    let named = words(label);
    let female = [
        "mujer",
        "nina",
        "chica",
        "hermana",
        "madre",
        "abuela",
        "hija",
        "senora",
        "ella",
        "femenina",
        "jardinera",
        "doctora",
        "enfermera",
        "repartidora",
        "vecina",
    ];
    let male = [
        "hombre",
        "nino",
        "chico",
        "hermano",
        "padre",
        "abuelo",
        "hijo",
        "senor",
        "masculina",
        "masculino",
        "jardinero",
        "enfermero",
        "repartidor",
        "vecino",
    ];
    let includes =
        |data: &[String], cues: &[&str]| data.iter().any(|word| cues.contains(&word.as_str()));
    if includes(&description, &female) || includes(&named, &female) {
        Presentation::Feminine
    } else if includes(&description, &male) || includes(&named, &male) {
        Presentation::Masculine
    } else if told != Presentation::Unspecified {
        told
    } else {
        // Un nombre propio solo cuenta sin ninguna otra señal y si es inequívoco.
        by_name(label)
    }
}

/// Lo que dice un nombre propio en español: -a y -o casi siempre bastan; se apartan los que
/// usan ambos o van al revés, y de los que acaban en otra letra solo cuentan los muy comunes.
/// Un nombre común («la persona», «un artista») no dice nada aquí.
fn by_name(label: &str) -> Presentation {
    let proper = label.chars().next().is_some_and(char::is_uppercase);
    let Some(name) = words(label).into_iter().next() else {
        return Presentation::Unspecified;
    };
    if !proper || ferimenty_playbook::protagonist::names_a_person(&name) {
        return Presentation::Unspecified;
    }
    match name.as_str() {
        "andrea" | "ariel" | "alex" | "noa" | "sasha" | "luca" | "rene" | "cruz" | "trinidad"
        | "guadalupe" | "rosario" => Presentation::Unspecified,
        "amparo" | "consuelo" | "rocio" | "socorro" | "charo" => Presentation::Feminine,
        "borja" | "joshua" | "bautista" => Presentation::Masculine,
        "ines" | "isabel" | "carmen" | "pilar" | "raquel" | "beatriz" | "mercedes" | "dolores"
        | "soledad" | "luz" | "belen" | "maribel" => Presentation::Feminine,
        "juan" | "carlos" | "tomas" | "martin" | "andres" | "daniel" | "manuel" | "miguel"
        | "javier" | "angel" | "rafael" | "samuel" | "gabriel" | "david" | "luis" | "jose"
        | "jorge" | "felipe" | "enrique" | "ivan" | "victor" | "oscar" | "hector" | "raul"
        | "ruben" | "adrian" | "julian" | "sebastian" => Presentation::Masculine,
        // Los muy cortos («Una», «Ya») no son nombres que se puedan leer así.
        _ if name.len() < 3 => Presentation::Unspecified,
        _ if name.ends_with('a') => Presentation::Feminine,
        _ if name.ends_with('o') => Presentation::Masculine,
        _ => Presentation::Unspecified,
    }
}

const GARMENTS: &[&str] = &[
    "ropa",
    "chaqueta",
    "abrigo",
    "camisa",
    "blusa",
    "sueter",
    "vestido",
    "camiseta",
    "impermeable",
    "chamarra",
    "sudadera",
    "saco",
    "jersey",
    "bata",
    "esmoquin",
];

fn look(label: &str, traits: &str, project: &str) -> CharacterLook {
    look_told(label, traits, project, Presentation::Unspecified)
}

fn look_told(label: &str, traits: &str, project: &str, told: Presentation) -> CharacterLook {
    use HairShape::*;
    let variant = project
        .bytes()
        .chain([0])
        .chain(name_key(label).bytes())
        .fold(0x811c9dc5_u32, |n, byte| {
            (n ^ u32::from(byte)).wrapping_mul(0x01000193)
        });
    let appearance = format!(" {} ", words(traits).join(" "));
    let presentation = presentation(label, traits, told);
    let hair_described = |descriptors: &[&str]| {
        traits.split([',', '.', ';']).any(|clause| {
            let description = words(clause);
            description.iter().enumerate().any(|(i, noun)| {
                matches!(noun.as_str(), "pelo" | "cabello" | "melena")
                    && description[i + 1..]
                        .iter()
                        .take(4)
                        .take_while(|w| !GARMENTS.contains(&w.as_str()))
                        .any(|term| descriptors.contains(&term.as_str()))
            })
        })
    };
    let hair = if ["calvo", "calva", "rapado", "rapada", "sin pelo"]
        .iter()
        .any(|x| appearance.contains(x))
    {
        Shaved
    } else if traits
        .to_lowercase()
        .split(|c: char| !c.is_alphabetic())
        .any(|w| w == "moño")
        || hair_described(&["recogido", "recogida", "atado", "atada"])
        || [" coleta ", " trenza "]
            .iter()
            .any(|x| appearance.contains(x))
    {
        Tied
    } else if ["rizado", "rizada", "rizos", "crespo"]
        .iter()
        .any(|x| appearance.contains(x))
    {
        Curly
    } else if hair_described(&["largo", "larga"]) {
        Long
    } else if hair_described(&["corto", "corta"]) {
        Short
    } else {
        let options = match presentation {
            Presentation::Feminine => [Bob, Long, Tied, Curly],
            Presentation::Masculine => [Short, Curly, Shaved, Short],
            Presentation::Unspecified => [Short, Curly, Short, Curly],
        };
        options[(variant as usize) % options.len()]
    };
    let (skin, facial_hair, garment) = details(traits);
    CharacterLook {
        age: age_of(label, traits),
        barefoot: says_barefoot(traits),
        species: species_of(label, traits),
        skin,
        facial_hair,
        garment,
        variant,
        hair,
        presentation,
        garment_color: described_color(traits, GARMENTS),
        hair_color: described_color(traits, &["pelo", "cabello", "melena"]),
    }
}

fn details(traits: &str) -> (Option<SkinTone>, Option<FacialHair>, Option<Garment>) {
    let mut skin = None;
    let mut facial_hair = None;
    let mut garment = None;
    for clause in traits.split([',', '.', ';']) {
        let terms = words(clause);
        for (i, term) in terms.iter().enumerate() {
            if i > 0 && matches!(terms[i - 1].as_str(), "sin" | "ni") {
                continue;
            }
            match term.as_str() {
                "piel" => {
                    skin = skin.or_else(|| {
                        terms[i + 1..]
                            .iter()
                            .take(2)
                            .find_map(|tone| match tone.as_str() {
                                "clara" | "palida" => Some(SkinTone::Light),
                                "triguena" | "media" => Some(SkinTone::Medium),
                                "morena" | "castana" => Some(SkinTone::Brown),
                                "oscura" | "negra" => Some(SkinTone::Dark),
                                _ => None,
                            })
                    });
                }
                "barba" | "barbudo" => facial_hair = Some(FacialHair::Beard),
                "bigote" if facial_hair.is_none() => facial_hair = Some(FacialHair::Mustache),
                _ if garment.is_none() => {
                    garment = match term.as_str() {
                        "camisa" | "blusa" => Some(Garment::Shirt),
                        "sudadera" => Some(Garment::Hoodie),
                        "vestido"
                            if !terms
                                .get(i + 1)
                                .is_some_and(|w| matches!(w.as_str(), "de" | "con")) =>
                        {
                            Some(Garment::Dress)
                        }
                        "abrigo" | "chaqueta" | "chamarra" | "impermeable" | "bata" | "saco" => {
                            Some(Garment::Coat)
                        }
                        "sueter" | "jersey" => Some(Garment::Sweater),
                        _ => None,
                    }
                }
                _ => {}
            }
        }
    }
    (skin, facial_hair, garment)
}

/// El nombre tal como lo escribe la historia, con su mayúscula, si nunca lo usa con artículo
/// (entonces es un nombre común). Quien llega del reparto puede venir en minúsculas.
fn as_written(story: &[&str], name: &str) -> String {
    let key = words(name);
    let mut found = None;
    for text in story {
        let said: Vec<&str> = text
            .split(|c: char| !c.is_alphabetic())
            .filter(|w| !w.is_empty())
            .collect();
        for (i, word) in said.iter().enumerate() {
            if words(word) != key {
                continue;
            }
            let article = i.checked_sub(1).is_some_and(|j| {
                matches!(
                    said[j].to_lowercase().as_str(),
                    "el" | "la" | "un" | "una" | "al" | "del" | "los" | "las"
                )
            });
            if article {
                return name.to_string();
            }
            if word.chars().next().is_some_and(char::is_uppercase) {
                found = Some((*word).to_string());
            }
        }
    }
    found.unwrap_or_else(|| name.to_string())
}

/// Aspecto de alguien nombrado que no venía en ningún reparto.
pub(super) fn stand_in(label: &str, project: &str, story: &[&str]) -> CharacterLook {
    // Lo que la persona dijo de su pelo en la frase que lo nombra, si es el único.
    let head = words(label).pop().unwrap_or_default();
    let alone = ferimenty_playbook::protagonist::people_named(story, &[], &[]).len() <= 1;
    let hair: Vec<&str> = story
        .iter()
        .flat_map(|t| t.split(['.', '!', '?', ';']))
        .filter(|sentence| {
            let said = words(sentence);
            alone
                && said.contains(&head)
                && said.iter().any(|w| {
                    matches!(
                        w.as_str(),
                        "pelo" | "cabello" | "melena" | "coleta" | "trenza" | "calvo" | "calva"
                    )
                })
        })
        .collect();
    let written = as_written(story, label);
    look_told(&written, &hair.join(". "), project, told(story, label))
}

/// El aspecto de quien la historia nombra y llegó sin figura: manda la ficha guardada, después
/// lo que describan la memoria o el proyecto y, sin descripción, lo que dice el texto.
pub(super) fn for_name(p: &Project, name: &str) -> CharacterLook {
    if let Some(card) = remembered(p, name) {
        let look = complete(card.look, &card.appearance);
        return typed(look, &card.name, &card.appearance);
    }
    let key = name_key(name);
    let mut traits: Vec<&str> = p
        .personajes
        .iter()
        .filter(|c| c.nombre != c.symbol_id && name_key(&c.nombre) == key)
        .map(|c| c.descripcion.as_str())
        .collect();
    if let Some(v) = p.guion.approved_version() {
        for a in v.story_memory.iter().flat_map(|m| &m.cast) {
            if name_key(&a.name) == key {
                traits.push(&a.anchor);
            }
        }
        if let Some(c) = &v.continuity {
            if name_key(&c.protagonist.name) == key {
                traits.extend([&*c.protagonist.role, &*c.protagonist.appearance]);
            }
            for person in c.characters.iter().filter(|c| name_key(&c.name) == key) {
                traits.extend([&*person.role, &*person.appearance]);
            }
        }
    }
    traits.retain(|t| !t.trim().is_empty());
    let story = story_of(p);
    if traits.is_empty() {
        stand_in(name, p.id.as_str(), &story)
    } else {
        let written = as_written(&story, name);
        look_told(
            &written,
            &traits.join(", "),
            p.id.as_str(),
            told(&story, name),
        )
    }
}

/// La edad sale del nombre o de lo primero que dice la ficha.
fn age_of(label: &str, traits: &str) -> Option<AgeStage> {
    let first = traits.split([',', '.', ';']).next().unwrap_or_default();
    let stage = |word: &str| match word {
        "bebe" | "baby" => Some(AgeStage::Baby),
        "nino" | "nina" | "niño" | "niña" | "nene" | "nena" | "chiquillo" | "chiquilla"
        | "child" | "kid" | "boy" | "girl" => Some(AgeStage::Child),
        "abuelo" | "abuela" | "anciano" | "anciana" | "elderly" | "grandma" | "grandpa" => {
            Some(AgeStage::Elder)
        }
        _ => None,
    };
    words(label)
        .iter()
        .chain(words(first).iter())
        .find_map(|w| stage(w))
}

pub(super) fn says_barefoot(text: &str) -> bool {
    let tokens = words(text);
    tokens
        .iter()
        .any(|w| w.starts_with("descalz") || w == "barefoot")
        || tokens
            .windows(2)
            .any(|w| w[0] == "sin" && matches!(w[1].as_str(), "zapatos" | "calzado"))
}

// Las fichas previas a la versión 18 conservan la variante y los colores originales.
fn complete(mut saved: CharacterLook, appearance: &str) -> CharacterLook {
    let (skin, facial_hair, garment) = details(appearance);
    saved.skin = saved.skin.or(skin);
    saved.facial_hair = saved.facial_hair.or(facial_hair);
    saved.garment = saved.garment.or(garment);
    saved.age = saved.age.or_else(|| age_of("", appearance));
    saved.barefoot |= says_barefoot(appearance);
    saved
}

fn described_color(traits: &str, subjects: &[&str]) -> Option<LookColor> {
    // Solo saltar modificadores conocidos. «Pelo corto y camisa roja» no tiñe el pelo.
    let tokens = words(traits);
    tokens.iter().enumerate().find_map(|(i, noun)| {
        if !subjects.contains(&noun.as_str()) {
            return None;
        }
        let color = tokens[i + 1..].iter().take(5).find(|word| {
            !matches!(
                word.as_str(),
                "largo"
                    | "larga"
                    | "corto"
                    | "corta"
                    | "rizado"
                    | "rizada"
                    | "liso"
                    | "lisa"
                    | "ondulado"
                    | "ondulada"
                    | "recogido"
                    | "recogida"
                    | "de"
                    | "color"
                    | "y"
                    | "oscuro"
                    | "oscura"
                    | "claro"
                    | "clara"
            )
        })?;
        Some(match color.as_str() {
            "negro" | "negra" => LookColor::Black,
            "castano" | "castana" | "marron" | "cafe" => LookColor::Brown,
            "rubio" | "rubia" | "dorado" | "dorada" => LookColor::Blond,
            "gris" | "cano" | "cana" | "plateado" | "plateada" => LookColor::Gray,
            "blanco" | "blanca" => LookColor::White,
            "rojo" | "roja" | "pelirrojo" | "pelirroja" => LookColor::Red,
            "verde" => LookColor::Green,
            "azul" | "celeste" => LookColor::Blue,
            "amarillo" | "amarilla" => LookColor::Yellow,
            "morado" | "morada" | "violeta" => LookColor::Purple,
            _ => return None,
        })
    })
}

// Un único atuendo por figura. Los accesorios declarados tienen prioridad sobre
// la prosa. Evitar alias de profesión como «rey» o «soldado» al añadir una prenda.
fn personal_outfit(anchor: &BriefCast) -> Option<&'static str> {
    let catalog = ferimenty_playbook::AssetCatalog::embedded();
    for description in anchor.accessories.iter().chain([&anchor.anchor]) {
        let tokens = words(description);
        for (i, word) in tokens.iter().enumerate() {
            let id = match word.as_str() {
                "gafas" | "anteojos" | "lentes" => "gafas",
                "bigote" => "bigote",
                "corona" => "corona",
                "diadema" | "vincha" => "banda",
                "banda" if tokens.len() == 1 => "banda",
                "bata" => "bata",
                "capa" if description == word || tokens.get(i + 1).is_none_or(|w| w != "de") => {
                    "capa"
                }
                "casco" if tokens.get(i + 1).is_some_and(|w| w == "militar") => "casco-militar",
                "gorro" if tokens.get(i + 1).is_some_and(|w| w == "militar") => "gorro-militar",
                _ => continue,
            };
            if !tokens[..i]
                .iter()
                .rev()
                .take(3)
                .any(|w| matches!(w.as_str(), "sin" | "no"))
                && catalog.outfits.contains_key(id)
            {
                return Some(id);
            }
        }
    }
    None
}

// Si hay dos personas, no atribuir a una lo que se dice de la otra.
fn personal_voice<'a>(voice: &'a [String], cast: &[BriefCast], symbol: &str) -> &'a [String] {
    if cast.len() < 2 {
        return voice;
    }
    let mut start = None;
    let names: Vec<_> = cast
        .iter()
        .map(|actor| (actor, words(&actor.name)))
        .collect();
    for i in 0..voice.len() {
        if let Some((actor, _)) = names
            .iter()
            .find(|(_, name)| !name.is_empty() && voice[i..].starts_with(name))
        {
            if actor.symbol_id == symbol {
                start.get_or_insert(i);
            } else if let Some(begin) = start {
                return &voice[begin..i];
            }
        }
    }
    start.map_or(&[], |begin| &voice[begin..])
}

fn outfit_mention(voice: &[String], id: &str) -> Option<bool> {
    let outfit = ferimenty_playbook::AssetCatalog::embedded()
        .outfits
        .get(id)?;
    for term in std::iter::once(&outfit.label).chain(&outfit.aliases) {
        let term = words(term);
        if term.is_empty() {
            continue;
        }
        if let Some(i) = voice.windows(term.len()).position(|w| w == term) {
            let mut before = &voice[..i];
            if before
                .last()
                .is_some_and(|w| matches!(w.as_str(), "las" | "los" | "la" | "el" | "sus" | "su"))
            {
                before = &before[..before.len() - 1];
            }
            return Some(!before.last().is_some_and(|w| {
                matches!(w.as_str(), "sin" | "quita" | "quito" | "deja" | "dejo")
            }));
        }
    }
    None
}

fn key(name: &str) -> String {
    fold(
        &name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase(),
    )
}

fn remembered<'a>(p: &'a Project, name: &str) -> Option<&'a ferimenty_domain::VisualIdentity> {
    let cards = &p.ajustes.ia.visual_cast;
    cards
        .iter()
        .find(|c| key(&c.name) == key(name))
        .or_else(|| {
            let mut same = cards.iter().filter(|c| same_name(&c.name, name));
            same.next().filter(|_| same.next().is_none())
        })
}

/// Una ficha anterior gana su especie a partir de la descripción que ya guardaba.
fn typed(mut look: CharacterLook, name: &str, appearance: &str) -> CharacterLook {
    look.species = look.species.or_else(|| species_of(name, appearance));
    look
}

/// Guardar el reparto nombrado, incluso antes de que todos los planos estén ilustrados.
/// Los símbolos se resuelven por plano para no confundir dos figuras del mismo tipo.
pub(crate) fn snapshot(
    p: &Project,
    tokens: &ferimenty_playbook::StyleTokens,
) -> Vec<ferimenty_domain::VisualIdentity> {
    use ferimenty_domain::{ShotKind, VisualIdentity};
    let mut cast: std::collections::BTreeMap<_, _> = p
        .ajustes
        .ia
        .visual_cast
        .iter()
        .map(|c| (key(&c.name), c.clone()))
        .collect();
    let story = story_of(p);
    let mut add = |name: &str, appearance: &str| {
        let id = key(name);
        if id.is_empty() || name.chars().count() > 100 || cast.len() >= 64 {
            return;
        }
        cast.entry(id).or_insert_with(|| {
            let anchor = BriefCast {
                name: name.into(),
                symbol_id: String::new(),
                anchor: appearance.into(),
                accessories: vec![],
            };
            VisualIdentity {
                name: name.trim().to_owned(),
                appearance: appearance.chars().take(320).collect(),
                look: look_told(name, appearance, p.id.as_str(), told(&story, name)),
                outfit: personal_outfit(&anchor).map(str::to_owned),
            }
        });
    };
    if let Some(v) = p.guion.approved_version() {
        if let Some(c) = &v.continuity {
            add(&c.protagonist.name, &c.protagonist.appearance);
            for person in &c.characters {
                add(&person.name, &person.appearance);
            }
        }
        if let Some(m) = &v.story_memory {
            for a in &m.cast {
                if a.name != a.symbol_id {
                    add(&a.name, &a.anchor);
                }
            }
        }
    }
    for person in &p.personajes {
        if person.nombre != person.symbol_id {
            add(&person.nombre, &person.descripcion);
        }
    }
    for beat in &p.beats {
        let brief = ferimenty_playbook::brief::compose(&ferimenty_playbook::brief::BriefInput {
            project: p,
            beat,
            shot: ShotKind::Single,
            tokens,
            findings: &[],
        });
        for anchor in &brief.cast {
            let Some(card) = cast.get_mut(&key(&anchor.name)) else {
                continue;
            };
            if let Some(id) = personal_outfit(anchor) {
                card.outfit = Some(id.to_owned());
            }
            if brief
                .cast
                .iter()
                .filter(|a| a.symbol_id == anchor.symbol_id)
                .count()
                != 1
            {
                continue;
            }
            let Some(scene) = beat.escena.as_ref().filter(|s| s.spec.art.is_none()) else {
                continue;
            };
            if let Some(member) = scene
                .spec
                .cast
                .iter()
                .find(|m| m.id == anchor.symbol_id && m.look.is_some())
                && let Some(rendered) = member.look
            {
                card.look = rendered;
                if card.outfit.is_none() {
                    card.outfit.clone_from(&member.outfit);
                }
            }
        }
    }
    cast.into_values()
        .map(|mut card| {
            card.look = typed(
                complete(card.look, &card.appearance),
                &card.name,
                &card.appearance,
            );
            card
        })
        .collect()
}

pub(super) fn apply(
    spec: &mut SceneSpec,
    p: &Project,
    brief: &SceneBrief,
    direction: Option<&SceneDirection>,
) {
    let automatic = direction.is_none_or(|d| {
        d.user_note.is_none()
            && d.visual_action
                .as_ref()
                .is_none_or(|a| a.source == ferimenty_domain::ActionSource::Model)
    });
    let voice = words(&brief.beat.narration);
    let continuity = p
        .guion
        .approved_version()
        .and_then(|v| v.continuity.as_ref());
    let resolve = |name: &str, anchor: Option<&str>| {
        if let Some(card) = remembered(p, name) {
            let look = complete(card.look, &card.appearance);
            return typed(look, &card.name, &card.appearance);
        }
        let key = name_key(name);
        let mut traits = anchor.unwrap_or("").to_owned();
        if let Some(memory) = continuity {
            if name_key(&memory.protagonist.name) == key {
                traits.push_str(&format!(
                    " {} {}",
                    memory.protagonist.role, memory.protagonist.appearance
                ));
            }
            if let Some(character) = memory.characters.iter().find(|c| name_key(&c.name) == key) {
                traits.push_str(&format!(
                    " {} {} {}",
                    character.role, character.appearance, character.relation
                ));
            }
        }
        look_told(name, &traits, p.id.as_str(), told(&story_of(p), name))
    };
    for member in &mut spec.cast {
        let anchor = brief.cast.iter().find(|a| a.symbol_id == member.id);
        if automatic {
            let own = anchor.and_then(|a| {
                personal_outfit(a).or_else(|| remembered(p, &a.name)?.outfit.as_deref())
            });
            let line = personal_voice(&voice, &brief.cast, &member.id);
            if let Some(id) = member.outfit.as_deref()
                && own != Some(id)
                && brief
                    .cast
                    .iter()
                    .any(|other| personal_outfit(other) == Some(id))
                && outfit_mention(line, id) != Some(true)
            {
                member.outfit = None;
            }
            if let Some(id) = own
                && member
                    .outfit
                    .as_deref()
                    .is_none_or(|current| outfit_mention(line, current) != Some(true))
            {
                member.outfit = Some(id.to_owned());
            }
            if member
                .outfit
                .as_deref()
                .is_some_and(|id| outfit_mention(line, id) == Some(false))
            {
                member.outfit = None;
            }
        }
        let role = direction
            .and_then(|d| {
                d.cast
                    .iter()
                    .find(|f| directed_symbol(brief, f) == Some(member.id.as_str()))
            })
            .and_then(|f| f.role.as_deref());
        if (automatic || member.look.is_none())
            && let Some(name) = anchor
                .map(|a| a.name.as_str())
                .filter(|n| *n != member.id)
                .or_else(|| {
                    (automatic && member.id == "cuerpo")
                        .then(|| continuity.map(|m| m.protagonist.name.as_str()))
                        .flatten()
                })
                .or(role)
                .or_else(|| anchor.map(|a| a.name.as_str()))
        {
            member.look = Some(resolve(name, anchor.map(|a| a.anchor.as_str())));
        }
    }
    // Evitar ilustrar la misma prenda otra vez como un icono flotante.
    // Conservar el objeto si la narración lo menciona o hay otras referencias en el plano.
    if automatic
        && spec.hero.starts_with("cast.")
        && spec.framing.is_none()
        && matches!(spec.style_ref.as_str(), "simple-eficaz" | "comic-warm")
        && let [prop] = spec.props.as_slice()
        && spec.cast.iter().any(|actor| {
            actor.look.and_then(|look| look.garment).is_some_and(|g| {
                matches!(
                    (g, prop.id.as_str()),
                    (Garment::Coat, "ic-jacket")
                        | (Garment::Shirt, "ic-shirt")
                        | (Garment::Dress, "ic-dress")
                        | (Garment::Hoodie, "ic-hoodie")
                        | (Garment::Sweater, "ic-sweater")
                )
            })
        })
        && !voice.iter().any(|word| GARMENTS.contains(&word.as_str()))
    {
        spec.props.clear();
    }
    if let Some(composition) = spec.composition.as_mut()
        && composition.staging == Some(Staging::Riding)
    {
        let rider = brief
            .cast
            .iter()
            .find(|a| !spec.cast.iter().any(|c| c.id == a.symbol_id));
        composition.rider_look = rider.map(|a| resolve(&a.name, Some(a.anchor.as_str())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_traits_survive_a_round_trip() {
        let ada = look(
            "Ada",
            "Piel oscura, sudadera roja, sin barba ni bigote",
            "a",
        );
        assert_eq!(ada.skin, Some(SkinTone::Dark));
        assert_eq!(ada.garment, Some(Garment::Hoodie));
        assert_eq!(ada.facial_hair, None);
        let leo = look("Leo", "Hombre vestido de azul, camisa y bigote", "a");
        assert_eq!(leo.garment, Some(Garment::Shirt));
        assert_eq!(leo.facial_hair, Some(FacialHair::Mustache));
        let copy: CharacterLook = serde_json::from_value(serde_json::json!(leo)).unwrap();
        assert_eq!(copy, leo);
        let old = look("Ada", "pelo corto", "episode-1");
        let updated = complete(old, "piel clara y abrigo amarillo");
        assert_eq!(updated.variant, old.variant);
        assert_eq!(updated.garment, Some(Garment::Coat));
        assert_eq!(complete(ada, "camisa y piel clara"), ada);
    }

    #[test]
    fn avoid_duplicate_clothing_unless_the_narration_mentions_it() {
        let mut project = ferimenty_testkit::builders::sample_project(
            "p1",
            "Llegada",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        project.beats = crate::segmenter::RuleSegmenter::segment("Ada sonríe.", 1).beats;
        let tokens = ferimenty_playbook::StyleTokens::load("simple-eficaz", None).unwrap();
        let mut brief =
            ferimenty_playbook::brief::compose(&ferimenty_playbook::brief::BriefInput {
                project: &project,
                beat: &project.beats[0],
                shot: ferimenty_domain::ShotKind::Single,
                tokens: &tokens,
                findings: &[],
            });
        brief.cast = vec![BriefCast {
            name: "Ada".into(),
            symbol_id: "cuerpo".into(),
            anchor: "Con chaqueta amarilla".into(),
            accessories: vec![],
        }];
        let mut spec: SceneSpec = serde_json::from_str(include_str!(
            "../../../../bench/fidelidad/iluminacion/P01.json"
        ))
        .unwrap();
        let icon = ferimenty_domain::PropRef {
            id: "ic-jacket".into(),
            slot: "below-right".into(),
            tint: None,
            count: None,
            size: None,
            faces: None,
        };
        spec.props.push(icon.clone());
        apply(&mut spec, &project, &brief, None);
        assert_eq!(spec.cast[0].look.unwrap().garment, Some(Garment::Coat));
        assert!(spec.props.is_empty());
        brief.beat.narration = "Ada encuentra otra chaqueta.".into();
        spec.props.push(icon);
        apply(&mut spec, &project, &brief, None);
        assert_eq!(spec.props.len(), 1);
    }

    #[test]
    fn an_accessory_stays_with_its_named_owner() {
        let mut project = ferimenty_testkit::builders::sample_project(
            "p1",
            "Llegada",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        project.beats =
            crate::segmenter::RuleSegmenter::segment("Ada y Bruno se saludaron.", 1).beats;
        project.personajes = serde_json::from_value(serde_json::json!([
            {"nombre":"Ada", "symbol_id":"cuerpo", "descripcion":"mujer con anteojos"},
            {"nombre":"Bruno", "symbol_id":"sabio", "descripcion":"hombre con chaleco"}
        ]))
        .unwrap();
        project.beats[0].personajes_presentes = vec!["Ada".into(), "Bruno".into()];
        let beat = &project.beats[0];
        let tokens = ferimenty_playbook::StyleTokens::load("simple-eficaz", None).unwrap();
        let mut brief =
            ferimenty_playbook::brief::compose(&ferimenty_playbook::brief::BriefInput {
                project: &project,
                beat,
                shot: ferimenty_domain::ShotKind::Single,
                tokens: &tokens,
                findings: &[],
            });
        let mut spec = ferimenty_scene::fallback_spec(beat, &project.ajustes.estilo);
        spec.cast = serde_json::from_value(serde_json::json!([
            {"id":"cuerpo","slot":"left","pose":"front","expression":"neutral","scale":1.0,"outfit":"gafas"},
            {"id":"sabio","slot":"right","pose":"front","expression":"neutral","scale":1.0,"outfit":"gafas"}
        ])).unwrap();
        apply(&mut spec, &project, &brief, None);
        assert_eq!(spec.cast[0].outfit.as_deref(), Some("gafas"));
        assert!(spec.cast[1].outfit.is_none());
        let ada = spec.cast[0].look.unwrap();
        let bruno = spec.cast[1].look.unwrap();
        assert_ne!(ada.variant, bruno.variant);
        let mut sequel = project.clone();
        sequel.id = ferimenty_domain::ProjectId::new("sequel");
        sequel.ajustes.ia.visual_cast = snapshot(&project, &tokens);
        let mut next = spec.clone();
        next.cast[0].look = None;
        let mut next_brief = brief.clone();
        next_brief.cast[0].name = "ADA".into();
        next_brief.cast[0].anchor.clear();
        next_brief.beat.narration = "Ada camina sin gafas.".into();
        apply(&mut next, &sequel, &next_brief, None);
        assert_eq!(next.cast[0].look, Some(ada));
        assert!(next.cast[0].outfit.is_none());

        // Otra toma, orden inverso, otra pose y sin gafas en la propuesta del modelo.
        spec.cast.reverse();
        spec.cast[1].outfit = None;
        spec.cast[1].pose = "corre".into();
        spec.cast[1].expression = "worried".into();
        brief.cast.reverse();
        brief.cast[1].anchor = "mujer".into();
        brief.cast[1].accessories = vec!["gafas".into()];
        apply(&mut spec, &project, &brief, None);
        assert_eq!(spec.cast[0].look, Some(bruno));
        assert_eq!(spec.cast[1].look, Some(ada));
        assert_eq!(spec.cast[1].outfit.as_deref(), Some("gafas"));
        assert_eq!(spec.cast[1].pose, "corre");
        assert_eq!(spec.cast[1].expression, "worried");

        brief.beat.narration = "Bruno se quita las gafas y Ada sonríe.".into();
        apply(&mut spec, &project, &brief, None);
        assert_eq!(spec.cast[1].outfit.as_deref(), Some("gafas"));
        brief.beat.narration = "Ada se quita las gafas y Bruno sonríe.".into();
        apply(&mut spec, &project, &brief, None);
        assert!(spec.cast[1].outfit.is_none());

        let mut manual = SceneDirection::basic("saluda", "Ada", "centro");
        manual.user_note = Some("Con una diadema".into());
        spec.cast[1].outfit = Some("banda".into());
        spec.cast[1].look = Some(look("Ada", "Mujer de pelo verde", "p1"));
        let edited = spec.clone();
        apply(&mut spec, &project, &brief, Some(&manual));
        assert_eq!(spec, edited);
    }

    #[test]
    fn appearance_separates_hair_and_clothes() {
        let ines = look(
            " Inés ",
            "Pelo rizado castaño y chaqueta larga de color amarillo",
            "p",
        );
        assert_eq!(ines.variant, look("INES", "", "p").variant);
        assert_eq!(ines.hair, HairShape::Curly);
        assert_eq!(ines.hair_color, Some(LookColor::Brown));
        assert_eq!(ines.garment_color, Some(LookColor::Yellow));
        let bruno = look("Bruno", "Cabello corto y camisa larga azul", "p");
        assert_eq!(bruno.hair, HairShape::Short);
        assert_eq!(bruno.hair_color, None);
        assert_eq!(bruno.garment_color, Some(LookColor::Blue));
        assert_eq!(look("Ana", "Pelo en un moño", "p").hair, HairShape::Tied);
        let ines = look(
            "Inés",
            "Mujer de pelo castaño recogido, con abrigo amarillo y gafas",
            "p",
        );
        assert_eq!(ines.hair, HairShape::Tied);
        assert_eq!(ines.hair_color, Some(LookColor::Brown));
        assert_eq!(
            look("Ana", "Pelo corto y vestido recogido", "p").hair,
            HairShape::Short
        );
        assert_eq!(
            look("Ana", "Pelo largo y mono rojo", "p").hair,
            HairShape::Long
        );
    }

    #[test]
    fn a_role_or_a_negated_accessory_does_not_force_an_outfit() {
        for anchor in [
            "rey del pueblo",
            "soldado sin casco militar",
            "mujer sin gafas",
            "sin bigote",
        ] {
            let actor = BriefCast {
                name: "Alex".into(),
                symbol_id: "cuerpo".into(),
                anchor: anchor.into(),
                accessories: vec![],
            };
            assert_eq!(personal_outfit(&actor), None, "{anchor}");
        }
    }

    #[test]
    fn appearance_uses_identity_and_respects_explicit_hair() {
        let first = look("Inés", "Mujer de pelo corto", "p01");
        assert_eq!(first, look("INES", "pelo corto", "p01"));
        assert_eq!(first.presentation, Presentation::Feminine);
        assert_eq!(first.hair, HairShape::Short);
        let other = look("Nuria", "Mujer de pelo rizado", "p01");
        assert_ne!(first.variant, other.variant);
        assert_eq!(other.hair, HairShape::Curly);
        let neutral = look("Alex", "Persona no binaria con el pelo largo", "p01");
        assert_eq!(neutral.presentation, Presentation::Unspecified);
        assert_eq!(neutral.hair, HairShape::Long);
    }

    #[test]
    fn an_unmistakable_name_counts_when_nothing_else_is_said() {
        for name in ["Gabriela", "Yolanda", "Pilar", "Consuelo"] {
            assert_eq!(by_name(name), Presentation::Feminine, "{name}");
        }
        for name in ["Rodrigo", "Ernesto", "Manuel", "Borja"] {
            assert_eq!(by_name(name), Presentation::Masculine, "{name}");
        }
        for name in ["Andrea", "Ariel", "persona", "Persona", "gorila"] {
            assert_eq!(by_name(name), Presentation::Unspecified, "{name}");
        }
    }

    #[test]
    fn a_name_that_arrives_in_lowercase_is_read_as_the_story_writes_it() {
        let story = ["Gabriela poda el rosal.", "Rodrigo barre con la escoba."];
        let of = |name: &str| stand_in(name, "p1", &story).presentation;
        assert_eq!(of("gabriela"), Presentation::Feminine);
        assert_eq!(of("rodrigo"), Presentation::Masculine);
        assert_eq!(of("escoba"), Presentation::Unspecified);
    }

    #[test]
    fn the_card_does_not_change_with_the_article() {
        // Antes la variante salía del nombre completo y cada forma daba otra figura.
        let first = look("el farero", "hombre de barba", "p1");
        for name in ["un farero", "Farero"] {
            assert_eq!(look(name, "hombre de barba", "p1"), first, "{name}");
        }
        let guard = look("el guardia", "", "p1");
        assert_ne!(look("la guardia", "", "p1").variant, guard.variant);
    }
}

#[cfg(test)]
mod age_tests {
    use super::*;

    #[test]
    fn age_and_bare_feet_come_from_the_card() {
        assert_eq!(age_of("La niña", "pelo rizado"), Some(AgeStage::Child));
        assert_eq!(age_of("Leo", "bebé de pocos meses"), Some(AgeStage::Baby));
        assert_eq!(age_of("Elvira", "abuela con bastón"), Some(AgeStage::Elder));
        assert_eq!(age_of("Teresa", "adulta, recuerda cuando era niña"), None);
        assert!(says_barefoot("Camina descalza por la arena."));
        assert!(!says_barefoot("Lleva zapatos rojos."));
    }
}

#[cfg(test)]
mod agreement_tests {
    use super::*;

    #[test]
    fn the_text_decides_when_nobody_describes_and_neutral_reads_as_neither() {
        for (story, label, expected) in [
            (
                ["Ramiro empuja la carretilla.", "Él descansa."],
                "ramiro",
                Presentation::Masculine,
            ),
            (
                ["Un maestro explica.", "Escribe despacio."],
                "maestro",
                Presentation::Masculine,
            ),
            (
                ["Ariel está cansada.", "Mira el mar."],
                "ariel",
                Presentation::Feminine,
            ),
            (
                ["Nadir, una piloto, despega.", "Sonríe."],
                "nadir",
                Presentation::Feminine,
            ),
            (
                ["Evaristo carga dos maletas.", "Las lleva lejos."],
                "evaristo",
                Presentation::Unspecified,
            ),
            (
                ["Los niños miran la caja.", "La abren."],
                "yael",
                Presentation::Unspecified,
            ),
        ] {
            assert_eq!(told(&story, label), expected, "{story:?}");
        }
        for project in ["p1", "p2", "p3", "p4", "p5"] {
            let neutral = stand_in("yael", project, &["Yael mira."]);
            assert!(matches!(neutral.hair, HairShape::Short | HairShape::Curly));
        }
        assert_eq!(
            look_told("ramiro", "hombre con coleta", "p1", Presentation::Feminine).hair,
            HairShape::Tied
        );
    }
}
