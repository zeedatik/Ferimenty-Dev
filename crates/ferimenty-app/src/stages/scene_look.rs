//! Resuelve una identidad ilustrada estable a partir de la memoria aprobada y del reparto del plano.

use ferimenty_domain::{
    BriefCast, CharacterLook, FacialHair, Garment, HairShape, LookColor, Presentation, Project,
    SceneBrief, SceneDirection, SceneSpec, SkinTone, Staging,
};
use ferimenty_playbook::brief::{directed_symbol, fold};

fn words(text: &str) -> Vec<String> {
    fold(&text.to_lowercase())
        .split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

fn presentation(label: &str, traits: &str) -> Presentation {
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
    } else {
        match named.first().map(String::as_str) {
            Some(
                "ines" | "clara" | "marta" | "ana" | "eva" | "lucia" | "sofia" | "laura" | "lia"
                | "elena" | "paula",
            ) => Presentation::Feminine,
            Some(
                "mateo" | "juan" | "carlos" | "hugo" | "ivo" | "tomas" | "diego" | "martin"
                | "pablo" | "andres",
            ) => Presentation::Masculine,
            _ => Presentation::Unspecified,
        }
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
    use HairShape::*;
    let variant = project
        .bytes()
        .chain([0])
        .chain(fold(&label.trim().to_lowercase()).bytes())
        .fold(0x811c9dc5_u32, |n, byte| {
            (n ^ u32::from(byte)).wrapping_mul(0x01000193)
        });
    let appearance = format!(" {} ", words(traits).join(" "));
    let presentation = presentation(label, traits);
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
            Presentation::Unspecified => [Short, Bob, Tied, Curly],
        };
        options[(variant as usize) % options.len()]
    };
    let (skin, facial_hair, garment) = details(traits);
    CharacterLook {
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

// Las fichas previas a la versión 18 conservan la variante y los colores originales.
fn complete(mut saved: CharacterLook, appearance: &str) -> CharacterLook {
    let (skin, facial_hair, garment) = details(appearance);
    saved.skin = saved.skin.or(skin);
    saved.facial_hair = saved.facial_hair.or(facial_hair);
    saved.garment = saved.garment.or(garment);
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
    let name = key(name);
    p.ajustes
        .ia
        .visual_cast
        .iter()
        .find(|c| key(&c.name) == name)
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
                look: look(name, appearance, p.id.as_str()),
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
            card.look = complete(card.look, &card.appearance);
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
            return complete(card.look, &card.appearance);
        }
        let key = fold(&name.trim().to_lowercase());
        let mut traits = anchor.unwrap_or("").to_owned();
        if let Some(memory) = continuity {
            if fold(&memory.protagonist.name.to_lowercase()) == key {
                traits.push_str(&format!(
                    " {} {}",
                    memory.protagonist.role, memory.protagonist.appearance
                ));
            }
            if let Some(character) = memory
                .characters
                .iter()
                .find(|c| fold(&c.name.to_lowercase()) == key)
            {
                traits.push_str(&format!(
                    " {} {} {}",
                    character.role, character.appearance, character.relation
                ));
            }
        }
        look(name, &traits, p.id.as_str())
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
            && let Some(name) = anchor.map(|a| a.name.as_str()).or(role)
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
}
