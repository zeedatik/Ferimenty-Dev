//! Disposición de relaciones físicas recuperables de la voz. La dirección libre puede fijar su propio plano.

use ferimenty_domain::{
    ActionSource, Anchor, Aspect, CameraAnchor, CameraMove, CastMember, Composition, Movement,
    PropRef, SceneBrief, SceneDirection, SceneSpec, ShotScale, Staging, Surface, Template,
};
use ferimenty_playbook::{
    AssetCatalog,
    brief::fold,
    fidelity::{resolve_element, split_pin},
    protagonist::Lead,
};

fn prop(id: &str, slot: &str) -> PropRef {
    PropRef {
        id: id.into(),
        slot: slot.into(),
        tint: None,
        count: None,
        size: None,
        faces: None,
    }
}

fn on_surface(voice: &[&str], brief: &SceneBrief) -> Option<(Surface, String)> {
    voice.windows(3).enumerate().find_map(|(i, phrase)| {
        let surface = match phrase {
            ["en" | "sobre", "el", "tejado" | "alero" | "toldo"]
            | ["sobre", "el", "techo"]
            | ["en" | "sobre", "la", "azotea"] => Surface::Roof,
            ["sobre", "la", "mesa"]
            | ["encima", "del", "banco" | "escritorio" | "mostrador"]
            | ["sobre", "el", "banco" | "escritorio" | "mostrador"] => Surface::Wood,
            ["sobre" | "en", "la", "encimera" | "repisa"] => Surface::Counter,
            _ => return None,
        };
        voice[..i]
            .iter()
            .rev()
            .take(7)
            .filter(|name| name.len() > 3)
            .find_map(|name| {
                let found = resolve_element(name, brief);
                found
                    .id
                    .filter(|id| {
                        found.kind.as_deref() == Some("prop")
                            && AssetCatalog::embedded().has_prop(id)
                    })
                    .map(|id| (surface, id))
            })
    })
}

fn color_name(word: &str) -> Option<&'static str> {
    match word {
        "azul" | "azules" => Some("azul"),
        "celeste" | "celestes" => Some("celeste"),
        "rojo" | "roja" | "rojos" | "rojas" => Some("rojo"),
        "verde" | "verdes" => Some("verde"),
        "rosa" | "rosada" | "rosado" => Some("rosa"),
        "amarillo" | "amarilla" => Some("amarillo"),
        "naranja" | "anaranjada" | "anaranjado" => Some("naranja"),
        _ => None,
    }
}

/// Un elemento del edificio solo ocupa el primer plano cuando la acción lo necesita.
fn separate_architecture(spec: &mut SceneSpec, direction: &SceneDirection) -> bool {
    let Some(action) = &direction.visual_action else {
        return false;
    };
    if spec.cast.is_empty() {
        return false;
    }
    let focus = |id: &str| match id {
        "puerta" | "ic-door" | "ic-door-off" => "puerta",
        "ventana" | "ic-window" | "ic-window-off" => "ventana",
        _ => "",
    };
    let subject = fold(&action.subject.to_lowercase());
    let verb = fold(&action.verb.to_lowercase());
    let primary = action
        .resolved
        .iter()
        .take(2)
        .filter_map(|el| el.id.as_deref());
    let referenced: Vec<_> = primary.collect();
    let mut changed = false;
    let mut index = 0;
    let mut kept = 0;
    let hero = spec
        .hero
        .strip_prefix("props.")
        .and_then(|i| i.parse::<usize>().ok());
    spec.props.retain(|p| {
        let noun = focus(&p.id);
        let background_window = noun == "ventana"
            && matches!(
                spec.bg.scene.as_deref(),
                Some("cafeteria" | "cocina" | "estacion" | "habitacion" | "vagon"),
            );
        let visible = noun.is_empty()
            || hero == Some(index)
            || (!background_window
                && (subject.split_whitespace().any(|w| w == noun)
                    || (noun == "puerta"
                        && [
                            "abr", "cerr", "entr", "sal", "encontr", "busc", "ver", "vio",
                        ]
                        .iter()
                        .any(|v| verb.starts_with(v))
                        && referenced.contains(&p.id.as_str()))
                    || (noun == "ventana" && verb.contains("ventana"))));
        if visible {
            if hero == Some(index) {
                spec.hero = format!("props.{kept}");
            }
            kept += 1;
        }
        changed |= !visible;
        index += 1;
        visible
    });
    if changed {
        spec.motion = None;
    }
    changed
}

fn stairs_in_depth(
    spec: &mut SceneSpec,
    voice: &[&str],
    direction: Option<&SceneDirection>,
) -> bool {
    let ascent = voice
        .iter()
        .any(|w| w.starts_with("sub") || w.starts_with("ascend") || w.starts_with("trep"));
    let stairs = voice
        .iter()
        .any(|w| matches!(*w, "escalera" | "escaleras" | "peldanos"));
    let looking = direction
        .and_then(|d| d.visual_action.as_ref())
        .is_some_and(|a| {
            fold(&a.subject.to_lowercase()).contains("escalera")
                || fold(&a.verb.to_lowercase()).contains("escalera")
        });
    if spec.cast.len() != 1 || !stairs || !(ascent || looking) {
        return false;
    }
    if spec.props.iter().any(|p| {
        !matches!(
            p.id.as_str(),
            "ic-stairs" | "ic-stairs-up" | "ic-stairs-down"
        )
    }) && !looking
    {
        return false;
    }
    stage_solo(spec, Staging::StepsIntoDepth);
    true
}

fn stage_solo(spec: &mut SceneSpec, staging: Staging) {
    spec.template = Template::SoloReaction;
    spec.cast[0].slot = "center".into();
    spec.props.clear();
    spec.hero = "cast.0".into();
    spec.motion = None;
    spec.composition = Some(Composition {
        shot: ShotScale::General,
        anchor: Anchor::Center,
        floor: false,
        staging: Some(staging),
        rider_look: None,
        note_number: None,
    });
}

/// Una única acción explícita. El primer actor habla u ofrece el objeto.
fn interaction(spec: &mut SceneSpec, brief: &SceneBrief, words: &[&str]) -> bool {
    if !matches!(spec.style_ref.as_str(), "simple-eficaz" | "comic-warm")
        || spec.art.is_some()
        || spec.fragment.is_some()
        || spec.cast.len() > 2
        || spec
            .composition
            .as_ref()
            .is_some_and(|c| c.staging.is_some())
        || words.iter().any(|w| {
            matches!(
                *w,
                "no" | "nunca" | "sin" | "tampoco" | "jamas" | "evita" | "evito" | "ni"
            )
        })
    {
        return false;
    }
    let mut cues = words.iter().enumerate().filter_map(|(i, w)| {
        let stage = match *w {
            "abrazan" | "abrazaron" if i > 0 && words[i - 1] == "se" => Staging::Embrace,
            "dan" | "dieron" if words[i + 1..].starts_with(&["un", "abrazo"]) => Staging::Embrace,
            "abraza" | "abrazo" if words.get(i + 1) == Some(&"a") => Staging::Embrace,
            "conversan" | "conversaron" | "hablan" | "hablaron" | "charlan" | "dialogan"
            | "dice" | "dijo" | "pregunta" | "pregunto" | "responde" | "respondio" | "habla" => {
                Staging::Conversation
            }
            "miran" | "miraron"
                if i > 0 && words[i - 1] == "se" && !words[i + 1..].contains(&"espejo") =>
            {
                Staging::Facing
            }
            "mira" | "miro" if words.get(i + 1) == Some(&"a") => Staging::Facing,
            "entrega" | "entrego" | "regala" | "regalo" | "pasa" | "paso" | "da" | "dio"
            | "ofrece" | "ofrecio" | "intercambian" | "intercambiaron"
                if i == 0 || !matches!(words[i - 1], "el" | "un" | "la" | "una" | "su") =>
            {
                Staging::Handoff
            }
            "sostiene" | "sostuvo" | "muestra" | "mostro" | "ensena" | "enseno" => {
                Staging::Presenting
            }
            _ => return None,
        };
        Some((i, stage))
    });
    let Some((at, stage)) = cues.next() else {
        return false;
    };
    if cues.next().is_some() {
        return false;
    }
    let count = brief.cast.len();
    if count != 2 && !(stage == Staging::Presenting && count == 1) {
        return false;
    }
    let catalog = AssetCatalog::embedded();
    if brief
        .cast
        .iter()
        .any(|c| !catalog.cast.contains_key(&c.symbol_id))
        || count == 2 && brief.cast[0].symbol_id == brief.cast[1].symbol_id
    {
        return false;
    }
    if matches!(stage, Staging::Embrace | Staging::Facing)
        && words.get(at + 1) == Some(&"a")
        && !brief.cast.iter().any(|c| {
            let name = fold(&c.name.to_lowercase());
            let parts: Vec<_> = name.split_whitespace().collect();
            !parts.is_empty() && words[at + 2..].starts_with(&parts)
        })
    {
        return false;
    }
    let mut props = Vec::new();
    if matches!(stage, Staging::Handoff | Staging::Presenting) {
        let mut nouns = words.iter().enumerate().filter_map(|(i, w)| {
            Some((
                i,
                match *w {
                    "sobre" | "carta" => "ic-mail",
                    "llave" => "ic-key",
                    "libro" | "cuaderno" => "libro",
                    "flor" => "flor",
                    "taza" => "ic-cup",
                    "boleto" | "billete" => "ic-ticket",
                    "regalo" if i != at => "ic-gift",
                    _ => return None,
                },
            ))
        });
        let Some((i, id)) = nouns.next() else {
            return false;
        };
        if nouns.next().is_some()
            || (words[i] == "sobre"
                && words.get(i + 1).is_some_and(|w| {
                    matches!(*w, "la" | "el" | "los" | "las" | "su" | "una" | "un")
                }))
        {
            return false;
        }
        let mut item = prop(id, "below-right");
        item.tint = words
            .get(i + 1)
            .and_then(|w| color_name(w))
            .map(str::to_owned)
            .or_else(|| {
                spec.props
                    .iter()
                    .find(|p| p.id == id)
                    .and_then(|p| p.tint.clone())
            });
        props.push(item);
    }
    // No perder objetos narrados ajenos al contacto al cambiar de plantilla.
    if spec.props.iter().any(|p| {
        !props.iter().any(|selected| selected.id == p.id)
            && words
                .iter()
                .any(|word| resolve_element(word, brief).id.as_ref() == Some(&p.id))
    }) {
        return false;
    }
    let mut actors = Vec::new();
    let mut first = 0;
    let mut subject_at = None;
    for (i, card) in brief.cast.iter().enumerate() {
        let name = fold(&card.name.to_lowercase());
        let parts: Vec<_> = name.split_whitespace().collect();
        if !parts.is_empty()
            && let Some(pos) = words[..at].windows(parts.len()).position(|w| w == parts)
            && subject_at.is_none_or(|old| pos < old)
        {
            first = i;
            subject_at = Some(pos);
        }
        let mut actor = spec
            .cast
            .iter()
            .find(|actor| actor.id == card.symbol_id)
            .cloned()
            .unwrap_or_else(|| CastMember {
                id: card.symbol_id.clone(),
                pose: "front".into(),
                expression: "neutral".into(),
                slot: String::new(),
                scale: 1.,
                outfit: None,
                body: None,
                look: None,
            });
        actor.pose = "front".into();
        actor.body = Some("parado".into());
        actor.scale = 1.;
        actors.push(actor);
    }
    if stage == Staging::Handoff && subject_at.is_none() {
        return false;
    }
    actors.swap(0, first);
    for (i, actor) in actors.iter_mut().enumerate() {
        actor.slot = if count == 1 {
            "center"
        } else if i == 0 {
            "left"
        } else {
            "right"
        }
        .into();
    }
    spec.cast = actors;
    spec.props = props;
    spec.template = if count == 1 {
        Template::SoloReaction
    } else {
        Template::DuoDialogue
    };
    spec.hero = "cast.0".into();
    spec.motion = None;
    spec.framing = None;
    spec.composition = Some(Composition {
        shot: ShotScale::General,
        anchor: Anchor::Center,
        floor: false,
        staging: Some(stage),
        rider_look: None,
        note_number: None,
    });
    true
}

fn environment_action(spec: &mut SceneSpec, words: &[&str]) -> bool {
    if spec.cast.len() != 1
        || spec.art.is_some()
        || spec.fragment.is_some()
        || !matches!(spec.style_ref.as_str(), "simple-eficaz" | "comic-warm")
        || spec
            .composition
            .as_ref()
            .is_some_and(|c| c.staging.is_some())
        || words.iter().any(|w| {
            matches!(
                *w,
                "sin" | "no" | "nunca" | "evita" | "evito" | "ni" | "tampoco" | "jamas"
            )
        })
    {
        return false;
    }
    let mut actions = words.iter().enumerate().filter_map(|(i, w)| {
        let after = &words[i + 1..];
        let stage = match *w {
            "abre" | "abrio" | "abriendo" if after.contains(&"puerta") => Staging::OpenDoor,
            "sienta" | "sento" | "sentando"
                if i > 0 && words[i - 1] == "se" && after.contains(&"silla") =>
            {
                Staging::SitDown
            }
            "recoge" | "recogio" | "recogiendo" => Staging::PickUp,
            "sube" | "subio" | "subiendo"
                if after
                    .iter()
                    .any(|w| matches!(*w, "escalera" | "escaleras" | "escalones" | "peldanos")) =>
            {
                Staging::ClimbStairs
            }
            "martilla" | "martillo" | "golpea" | "golpeo" | "clava" | "clavo"
                if !(*w == "martillo"
                    && i > 0
                    && matches!(words[i - 1], "el" | "un" | "con" | "su" | "del"))
                    && after.contains(&"clavo")
                    && (words.contains(&"martillo") || *w == "martilla") =>
            {
                Staging::Hammer
            }
            _ => return None,
        };
        Some((stage, i))
    });
    let Some((stage, i)) = actions.next() else {
        return false;
    };
    if actions.next().is_some() {
        return false;
    }
    let item = if stage == Staging::PickUp {
        let mut matches = words
            .iter()
            .enumerate()
            .skip(i + 1)
            .filter_map(|(index, noun)| {
                let id = match *noun {
                    "regalo" => "ic-gift",
                    "llave" => "ic-key",
                    "libro" | "cuaderno" => "libro",
                    "sobre" | "carta" => "ic-mail",
                    "taza" => "ic-cup",
                    "flor" => "flor",
                    _ => return None,
                };
                let mut item = prop(id, "below-right");
                item.tint = words
                    .get(index + 1)
                    .and_then(|w| color_name(w))
                    .map(str::to_owned)
                    .or_else(|| {
                        spec.props
                            .iter()
                            .find(|p| p.id == id)
                            .and_then(|p| p.tint.clone())
                    });
                Some(item)
            });
        let Some(item) = matches.next() else {
            return false;
        };
        if matches.next().is_some() {
            return false;
        }
        Some(item)
    } else {
        None
    };
    if spec.props.iter().any(|p| !match stage {
        Staging::OpenDoor => matches!(
            p.id.as_str(),
            "puerta" | "ic-door" | "ic-door-open" | "ic-door-closed"
        ),
        Staging::SitDown => matches!(p.id.as_str(), "silla" | "ic-armchair"),
        Staging::Hammer => p.id == "ic-hammer",
        Staging::ClimbStairs => matches!(p.id.as_str(), "ic-stairs" | "escalera"),
        _ => item.as_ref().is_some_and(|obj| obj.id == p.id),
    }) {
        return false;
    }
    stage_solo(spec, stage);
    spec.props.extend(item);
    spec.cast[0].body = Some("parado".into());
    spec.cast[0].pose = "front".into();
    spec.framing = None;
    true
}

fn emotion_cue(words: &[&str]) -> Option<&'static str> {
    if words
        .iter()
        .any(|w| matches!(*w, "no" | "sin" | "nunca" | "ni" | "tampoco"))
    {
        return None;
    }
    let mut cues = words.iter().filter_map(|w| match *w {
        "sonrie" | "sonrio" | "sonriendo" | "sonrisa" | "feliz" => Some("happy"),
        "sorprendido" | "sorprendida" | "sorprendio" | "sorprende" | "asombro" => Some("surprised"),
        "triste" | "tristeza" | "llora" | "lloro" => Some("sad"),
        "miedo" | "asustado" | "asustada" | "asusto" | "aterrorizado" | "aterrorizada" => {
            Some("scared")
        }
        _ => None,
    });
    let first = cues.next()?;
    cues.all(|v| v == first).then_some(first)
}

fn travel_pose(words: &[&str]) -> Option<&'static str> {
    if words
        .iter()
        .any(|w| matches!(*w, "no" | "sin" | "nunca" | "tampoco"))
    {
        return None;
    }
    let mut actions = words.iter().filter_map(|w| match *w {
        "camina" | "camino" | "caminaba" | "caminando" | "marcha"
            if *w != "camino"
                || !words.windows(2).any(|p| {
                    matches!(p[0], "el" | "un" | "del" | "su" | "al") && p[1] == "camino"
                }) =>
        {
            Some("marcha")
        }
        "corre" | "corrio" | "corriendo" | "corria" => Some("corre"),
        "entra" | "entro" | "entrando" | "entraba"
            if words.iter().any(|w| {
                matches!(
                    *w,
                    "sala"
                        | "habitacion"
                        | "casa"
                        | "oficina"
                        | "aula"
                        | "cuarto"
                        | "tienda"
                        | "puerta"
                )
            }) =>
        {
            Some("entrando")
        }
        _ => None,
    });
    let first = actions.next()?;
    actions.next().is_none().then_some(first)
}

/// Quien entra por el reparto llega de frente y calzado: toma la postura que dice la frase.
pub(super) fn as_told(spec: &mut SceneSpec, narration: &str, barefoot: bool) {
    let [member] = spec.cast.as_mut_slice() else {
        return;
    };
    let Some(look) = member.look.as_mut().filter(|l| l.species.is_none()) else {
        return;
    };
    look.barefoot |= barefoot;
    let said = ferimenty_playbook::brief::fold(&narration.to_lowercase());
    let said: Vec<&str> = said
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    if matches!(member.pose.as_str(), "front" | "neutral" | "parado")
        && let Some(pose) = travel_pose(&said)
    {
        member.pose = pose.into();
        member.body = Some("parado".into());
    }
}

pub(super) fn apply(
    spec: &mut SceneSpec,
    brief: &SceneBrief,
    direction: Option<&SceneDirection>,
) -> bool {
    let changed = stage_action(spec, brief, direction);
    if spec.art.is_some()
        || spec.fragment.is_some()
        || !ferimenty_scene::composition::is_composable(spec.template)
        || direction.is_some_and(|d| {
            d.user_note.is_some()
                || d.data_point.is_some()
                || d.visual_action
                    .as_ref()
                    .is_some_and(|a| a.source == ActionSource::User)
        })
    {
        return changed;
    }
    direct_view(spec, &fold(&brief.beat.narration.to_lowercase())) || changed
}

/// Las glosas con las que se puede nombrar un prop.
fn glosses_of(id: &str) -> Vec<String> {
    use ferimenty_playbook::{icons::Library, objects};
    if let Some(sheet) = objects::sheet(id) {
        return sheet.es.iter().chain(&sheet.en).cloned().collect();
    }
    if let Some(icon) = Library::embedded().get(id) {
        return icon.es.clone();
    }
    let mut glosses = vec![id.to_owned()];
    glosses.extend(
        AssetCatalog::embedded()
            .props
            .get(id)
            .map(|p| p.label.clone()),
    );
    if let Some(sheet) = objects::physics(id) {
        glosses.extend(sheet.es.iter().cloned());
    }
    glosses
}

/// Solo se dibuja lo que dice la voz de la toma o la idea, lo que se hereda y lo que fijó la
/// persona. Lo que el modelo añade por su cuenta no justifica un objeto, y «sin X» lo quita.
fn keep_what_was_said(
    spec: &mut SceneSpec,
    (narration, idea): (&str, &str),
    (wanted, pinned, carried): (&[String], &[&str], Option<&str>),
) -> Vec<String> {
    use ferimenty_playbook::{objects, species};
    let name = |id: &str| glosses_of(id).into_iter().next().unwrap_or_default();
    let names: Vec<String> = wanted.iter().map(|id| name(id)).collect();
    let asked = |id: &str| wanted.iter().any(|w| w == id) || names.contains(&name(id));
    let requested = !wanted.is_empty();
    let spoken = |id: &str| {
        let glosses = glosses_of(id);
        // Un icono de trazo exige que se nombre como cosa («mira» suele ser un verbo).
        [narration, idea].iter().any(|t| {
            objects::named_as_thing(t, &glosses)
                || (!id.starts_with("ic-") && objects::mentions(t, &glosses))
        })
    };
    let hero = hero_prop(spec).map(|i| spec.props[i].id.clone());
    let mut dropped = Vec::new();
    spec.props.retain(|p| {
        let keep = p.id == ferimenty_scene::DRAWN_PROP_ID
            || pinned.contains(&p.id.as_str())
            || objects::is_creature(&p.id)
            || !objects::denied(narration, &glosses_of(&p.id))
                && (asked(&p.id)
                    || carried == Some(p.id.as_str())
                    || spoken(&p.id)
                        && (!requested || species::species_of(&name(&p.id), "").is_none()));
        if !keep {
            dropped.push(name(&p.id));
        }
        keep
    });
    point_hero(spec, hero.as_deref());
    dropped
}

/// Recupera los términos dañados del plan contra lo que de verdad se dijo.
pub(super) fn repair_terms(direction: &mut SceneDirection, brief: &SceneBrief, said: &[&str]) {
    use ferimenty_playbook::objects;
    let Some(action) = &mut direction.visual_action else {
        return;
    };
    let fix = |term: &str| {
        let (label, pin) = split_pin(term);
        if pin.is_some() || resolve_element(label, brief).kind.is_some() {
            return Some(term.to_owned());
        }
        objects::repair(label, said)
    };
    if let Some(subject) = fix(&action.subject) {
        action.subject = subject;
    }
    action.must_show = action.must_show.iter().filter_map(|t| fix(t)).collect();
    // El modelo no puede pedir el dibujo libre.
    if action.source != ActionSource::User && direction.user_note.is_none() {
        for label in &mut action.must_show {
            if split_pin(label).1 == Some("dibujo") {
                *label = split_pin(label).0.to_owned();
            }
        }
    }
}

fn hero_prop(spec: &SceneSpec) -> Option<usize> {
    spec.hero
        .strip_prefix("props.")
        .and_then(|i| i.parse::<usize>().ok())
        .filter(|i| *i < spec.props.len())
}

/// El protagonista sigue apuntando a un objeto que existe tras quitar o mover props.
fn point_hero(spec: &mut SceneSpec, id: Option<&str>) {
    if !spec.hero.starts_with("props.") {
        return;
    }
    let at = id.and_then(|id| spec.props.iter().position(|p| p.id == id));
    spec.hero = match at {
        Some(at) => format!("props.{at}"),
        None if !spec.props.is_empty() => "props.0".into(),
        None if !spec.cast.is_empty() => "cast.0".into(),
        None => "title".into(),
    };
}

/// Última lectura de los objetos de un plano automático: añade los pedidos que faltan, prefiere el
/// dibujo ilustrado y les pone el color, la cantidad y el tamaño de la frase, o los de tomas
/// anteriores cuando esta no los dice.
pub(super) fn object_attributes(
    spec: &mut SceneSpec,
    brief: &SceneBrief,
    direction: Option<&SceneDirection>,
    previous: &[&SceneSpec],
    (idea, other_shots, antecedent): (&str, &[&str], Option<Lead>),
) -> Vec<String> {
    use ferimenty_playbook::{icons::Library, objects};
    if spec.art.is_some() {
        return Vec::new();
    }
    // El dibujo libre solo cuenta si lo pidió la persona.
    let manual = direction.is_some_and(|d| {
        d.user_note.is_some()
            || d.visual_action
                .as_ref()
                .is_some_and(|a| a.source == ActionSource::User)
    });
    if !manual && spec.resolution.is_none() {
        let hero = hero_prop(spec).map(|i| spec.props[i].id.clone());
        spec.props
            .retain(|p| p.id != ferimenty_scene::DRAWN_PROP_ID);
        point_hero(spec, hero.as_deref());
    }
    let catalog = AssetCatalog::embedded();
    let library = Library::embedded();
    let mut dropped = Vec::new();
    // La misma toma de la que hereda `carry_over`.
    let thing_shot = |s: &&&SceneSpec| {
        hero_prop(s).is_some()
            && s.cast
                .iter()
                .all(|m| m.look.is_some_and(|l| l.species.is_some()))
    };
    let carried: Option<String> = match antecedent {
        Some(Lead::Thing) => previous.iter().rev().find(thing_shot),
        Some(Lead::Other) => previous.last().filter(thing_shot),
        _ => None,
    }
    .and_then(|s| hero_prop(s).map(|i| s.props[i].id.clone()));
    let action = direction.and_then(|d| d.visual_action.as_ref());
    // Dos cosas que la frase relaciona se ven juntas en la misma toma.
    // Con figuras propuestas sigue valiendo lo que es entre cosas; y si el destinatario es un
    // oficio dibujado, ese dibujo ya son esas personas: no van otras encima ni en su lugar.
    let listening_people = |r: &objects::Related| {
        r.toward
            .as_deref()
            .and_then(objects::sheet)
            .is_some_and(|s| s.persona)
    };
    let relation = objects::related(&brief.beat.narration, carried.as_deref()).filter(|r| {
        spec.cast.is_empty()
            || listening_people(r)
            || matches!(
                r.how,
                objects::Relation::Inside | objects::Relation::Tied | objects::Relation::Hung
            )
    });
    if relation.as_ref().is_some_and(&listening_people) && !spec.cast.is_empty() {
        spec.cast.clear();
        spec.template = Template::PropFocus;
        spec.hero = "title".into();
    }
    if relation.is_some()
        && let Some(composition) = &mut spec.composition
    {
        composition.staging = None;
    }
    let pinned: Vec<&str> = action
        .into_iter()
        .flat_map(|a| &a.must_show)
        .filter_map(|w| split_pin(w).1)
        .collect();
    let mut staged = spec
        .composition
        .as_ref()
        .is_some_and(|c| c.staging.is_some());
    // Una puesta en escena no justifica un objeto que nadie dijo.
    if staged {
        let mut probe = spec.clone();
        let said = (brief.beat.narration.as_str(), idea);
        let nothing_wanted = (&[][..], &pinned[..], carried.as_deref());
        if !keep_what_was_said(&mut probe, said, nothing_wanted).is_empty()
            && let Some(composition) = &mut spec.composition
        {
            composition.staging = None;
            staged = false;
        }
    }
    // Una persona u oficio no es un icono de línea: es alguien del reparto o no se dibuja.
    let figure = |id: &str| {
        id.starts_with("ic-")
            && glosses_of(id)
                .iter()
                .any(|g| ferimenty_playbook::protagonist::names_a_person(g))
    };
    let hero = hero_prop(spec).map(|i| spec.props[i].id.clone());
    spec.props.retain(|p| !figure(&p.id));
    point_hero(spec, hero.as_deref());
    // Los símbolos antiguos ceden ante el dibujo ilustrado del mismo nombre.
    let modern = |id: &str| -> String {
        if objects::is_drawn(id)
            || id == ferimenty_scene::DRAWN_PROP_ID
            || pinned.contains(&id)
            || matches!(id, "reloj" | "reloj-arena")
        {
            return id.to_owned();
        }
        let name = catalog
            .props
            .get(id)
            .map(|p| p.label.clone())
            .or_else(|| library.label(id).map(str::to_owned))
            .unwrap_or_else(|| id.to_owned());
        match objects::find(&name, &brief.beat.narration) {
            objects::Match::Found(drawn) => drawn.to_string(),
            _ => id.to_owned(),
        }
    };
    // Copias del mismo objeto que llegaron como props distintos.
    let mut repeated: Vec<(String, u8)> = Vec::new();
    let own = |id: &str| catalog.symbol(&format!("draw-{id}")).is_some();
    let label = |id: &str| library.label(id).map(str::to_owned);
    if !staged {
        for item in &mut spec.props {
            item.id = modern(&item.id);
        }
        let shown: Vec<&str> = action
            .into_iter()
            .flat_map(|a| &a.must_show)
            .map(|w| split_pin(w).0)
            .collect();
        // El plan no basta: lo que pide tiene que estar en la voz, en la idea o heredarse, por su
        // nombre principal o por un sinónimo de su ficha.
        let said = |id: &str, head: Option<String>| {
            let mut glosses = glosses_of(id);
            glosses.extend(head);
            pinned.contains(&id)
                || carried.as_deref() == Some(id)
                || !objects::denied(&brief.beat.narration, &glosses)
                    && [brief.beat.narration.as_str(), idea]
                        .iter()
                        .any(|t| objects::mentions(t, &glosses))
        };
        let mut wanted: Vec<String> = relation
            .iter()
            .flat_map(|r| [r.base.clone(), r.subject.clone()])
            .collect();
        // Lo que una acción citada necesita está respaldado aunque la voz no lo nombre.
        let implied = super::scene_check::implied(action, &brief.beat.narration);
        for text in &shown {
            let found = resolve_element(text, brief);
            let Some(mut id) = found.id.filter(|_| found.kind.as_deref() == Some("prop")) else {
                continue;
            };
            // «Monedas», «agua»: el dibujo de contenido, no otro parecido.
            if let Some(content) =
                objects::head_noun(text).and_then(|head| objects::content_of(&head))
            {
                id = content.to_string();
            }
            let needed =
                implied.iter().any(|t| t == text) && objects::sheet(&id).is_none_or(|s| !s.persona);
            if !needed && !said(&id, objects::head_noun(text)) {
                // Lo que ya forma parte del fondo nombrado no es una falta.
                if !spec
                    .bg
                    .scene
                    .as_deref()
                    .is_some_and(|scene| text.contains(scene))
                {
                    dropped.push((*text).to_string());
                }
            } else {
                let id = modern(&id);
                if !figure(&id) && !wanted.contains(&id) {
                    wanted.push(id);
                }
            }
        }
        // La primera toma presenta lo que nombra la idea.
        if previous.is_empty() {
            for id in named_in(idea) {
                if !objects::denied(&brief.beat.narration, &glosses_of(id))
                    && !wanted.iter().any(|w| w == id)
                {
                    wanted.push(id.to_string());
                }
            }
        }
        let name = |id: &str| label(id).unwrap_or_else(|| id.to_owned());
        let hero = hero_prop(spec).map(|i| name(&spec.props[i].id));
        let mut kept: Vec<PropRef> = Vec::new();
        for item in std::mem::take(&mut spec.props) {
            let key = name(&item.id);
            if item.id != ferimenty_scene::DRAWN_PROP_ID
                && kept
                    .iter()
                    .any(|k| name(&k.id) == key && k.tint == item.tint)
            {
                match repeated.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, n)) => *n += 1,
                    None => repeated.push((key, 2)),
                }
                continue;
            }
            kept.push(item);
        }
        spec.props = kept;
        if spec.hero.starts_with("props.") {
            let at = hero.and_then(|h| spec.props.iter().position(|p| name(&p.id) == h));
            spec.hero = format!("props.{}", at.unwrap_or(0));
        }
        dropped.extend(keep_what_was_said(
            spec,
            (&brief.beat.narration, idea),
            (&wanted, &pinned, carried.as_deref()),
        ));
        for id in &wanted {
            let id = id.clone();
            let template = catalog.template(spec.template);
            let layout = if spec.aspect == Aspect::Horizontal {
                &template.h
            } else {
                &template.v
            };
            let name = label(&id);
            if spec.fragment.is_some()
                || spec.props.len() >= template.props_max
                || spec.props.iter().any(|p| label(&p.id) == name)
            {
                continue;
            }
            let free = [
                "center",
                "below-right",
                "below-left",
                "above-right",
                "above-left",
            ]
            .into_iter()
            .find(|slot| {
                layout.props.contains_key(*slot)
                    && !spec.props.iter().any(|p| p.slot == *slot)
                    && !spec.cast.iter().any(|p| p.slot == *slot)
            });
            if let Some(slot) = free {
                spec.props.push(prop(&id, slot));
            }
        }
        // Si ya no cabía algo pedido, ocupa el sitio de lo que nadie pidió.
        if let Some(r) = &relation {
            for id in [r.base.as_str(), r.subject.as_str()] {
                let key = label(id);
                if !spec.props.iter().any(|p| label(&p.id) == key)
                    && let Some(other) = spec.props.iter_mut().find(|p| {
                        let k = label(&p.id);
                        k != label(&r.base) && k != label(&r.subject)
                    })
                {
                    other.id = id.to_string();
                }
            }
        }
        // Lo pedido pasa a ser el protagonista; antes que nada, el sujeto de la acción, aunque sea
        // una figura («el robot recoge una piedra»).
        let asked = |p: &PropRef| wanted.iter().any(|w| label(w) == label(&p.id));
        let lead = action.and_then(|a| {
            let subject = split_pin(&a.subject).0;
            spec.props
                .iter()
                .position(|p| objects::mentions(subject, &glosses_of(&p.id)))
        });
        let replaceable = spec.hero.starts_with("props.")
            || (spec.hero == "title" && spec.template == Template::PropFocus);
        if replaceable {
            if let Some(at) = lead {
                spec.hero = format!("props.{at}");
            } else if let Some(at) = spec.props.iter().position(asked)
                && !hero_prop(spec).is_some_and(|h| asked(&spec.props[h]))
            {
                spec.hero = format!("props.{at}");
            }
        }
    }
    for item in &mut spec.props {
        let Some(sheet) = objects::sheet(&item.id) else {
            // El color que ya tenía esta cosa en otra toma se conserva.
            if item.tint.is_none() {
                item.tint = previous
                    .iter()
                    .rev()
                    .flat_map(|s| &s.props)
                    .find(|p| p.id == item.id && p.tint.is_some())
                    .and_then(|p| p.tint.clone());
            }
            if own(&item.id)
                && let Some(name) = label(&item.id)
                && let Some(color) = objects::attributes(&brief.beat.narration, &[name]).color
            {
                item.tint = Some(color.into());
            }
            continue;
        };
        let mut read = objects::attributes(&brief.beat.narration, &sheet.es);
        // Lo que pide la acción visual completa lo que la voz no dice; a lo heredado no lo cambia.
        let inherited = carried.as_deref() == Some(item.id.as_str());
        for wanted in action
            .into_iter()
            .flat_map(|a| &a.must_show)
            .filter(|_| !inherited)
        {
            let asked = objects::attributes(split_pin(wanted).0, &sheet.es);
            read.color = read.color.or(asked.color);
            read.size = read.size.or(asked.size);
            if !read.mentioned {
                read.mentioned = asked.mentioned;
                read.count = asked.count;
                read.stated = asked.stated;
            }
        }
        let before = |pick: fn(&PropRef) -> Option<String>| {
            previous.iter().rev().find_map(|scene| {
                scene
                    .props
                    .iter()
                    .filter(|p| p.id == item.id)
                    .find_map(pick)
            })
        };
        let color = read.color.map(str::to_owned);
        let spoken_size = read.size.is_some();
        let tint = color.or_else(|| item.tint.clone());
        let tint = tint.or_else(|| before(|p| p.tint.clone()));
        let size = read.size.map(str::to_owned);
        let size = size.or_else(|| before(|p| p.size.clone()));
        // El número de la idea manda sobre cualquier plural de la historia; después el de esta
        // toma y el de otra, y solo sin ninguno un plural dibuja tres.
        let numbered = |text: &&str| {
            let a = objects::attributes(text, &sheet.es);
            a.count.filter(|n| a.stated && *n > 1)
        };
        let count = if read.mentioned {
            read.count.map(|n| {
                if n < 2 {
                    return n;
                }
                numbered(&idea)
                    .or_else(|| read.stated.then_some(n))
                    .or_else(|| other_shots.iter().find_map(numbered))
                    .unwrap_or(n)
            })
        } else {
            before(|p| p.count.map(|n| n.to_string())).and_then(|n| n.parse().ok())
        };
        item.tint = tint.filter(|_| sheet.tinte.is_some());
        item.size = if inherited && !spoken_size {
            item.size.take()
        } else {
            size
        };
        // Nombrado en la voz, la voz decide cuántos; si no, se respeta lo que traía. Un choque de
        // dos sigue siendo de dos.
        let pair = action.and_then(|a| a.movement) == Some(Movement::Chocar)
            && (item.count == Some(2)
                || repeated
                    .iter()
                    .any(|(k, _)| label(&item.id).as_ref() == Some(k)));
        // Sin número, el humo o el polvo es una sola nube.
        let cloud = objects::is_emission(&item.id) && !read.stated;
        item.count = match count {
            _ if cloud => None,
            _ if inherited && !read.mentioned => item.count,
            Some(n) if read.stated => Some(n),
            _ if pair => Some(2),
            _ if read.mentioned => count,
            _ => count.or(item.count),
        };
    }
    split_colors(spec, &brief.beat.narration, idea, other_shots);
    merge_twins(spec);
    // El movimiento es del sujeto: si no tiene dibujo, no se le presta a otra cosa.
    if let Some(a) = action
        && spec.cast.is_empty()
        && relation.is_none()
        && a.movement.is_some()
        && hero_prop(spec).is_some()
        && !a.subject.trim().is_empty()
    {
        let subject = split_pin(&a.subject).0;
        let found = resolve_element(subject, brief).id.map(|id| modern(&id));
        let drawn = spec.props.iter().any(|p| {
            let glosses = glosses_of(&p.id);
            found.as_deref() == Some(p.id.as_str())
                || carried.as_deref() == Some(p.id.as_str())
                || objects::mentions(subject, &glosses)
        });
        if !drawn {
            spec.hero = "title".into();
            spec.motion = None;
            dropped.push(subject.to_string());
        }
    }
    // Lo que avanza se mueve de izquierda a derecha; en un choque, el otro viene de frente.
    let movement = action.and_then(|a| a.movement.or_else(|| Movement::from_text(&a.verb)));
    if matches!(
        movement,
        Some(Movement::Avanzar | Movement::Alejarse | Movement::Chocar)
    ) && let Some(hero) = hero_prop(spec)
    {
        for (i, item) in spec.props.iter_mut().enumerate() {
            if objects::sheet(&item.id).is_none() {
                continue;
            }
            if i == hero {
                let pair = movement == Some(Movement::Chocar) && item.count.is_some_and(|n| n > 1);
                item.faces = Some(if pair { "in" } else { "right" }.into());
            } else if movement == Some(Movement::Chocar) {
                item.faces = Some("left".into());
            }
        }
    }
    place_related(spec, relation.as_ref());
    fill_containers(spec);
    dropped
}

/// La idea dice «dos globos» y la voz «dos globos azules»: es el mismo grupo, no dos. Solo un
/// color distinto lo separa.
fn merge_twins(spec: &mut SceneSpec) {
    let hero = hero_prop(spec).map(|i| (spec.props[i].id.clone(), spec.props[i].tint.clone()));
    let mut kept: Vec<PropRef> = Vec::new();
    for item in std::mem::take(&mut spec.props) {
        match kept.iter_mut().find(|k| {
            k.id == item.id && k.tint == item.tint && (k.count > Some(1) || item.count > Some(1))
        }) {
            Some(twin) => twin.count = twin.count.max(item.count),
            None => kept.push(item),
        }
    }
    spec.props = kept;
    if let Some((id, tint)) = hero
        && spec.hero.starts_with("props.")
    {
        let at = spec.props.iter().position(|p| p.id == id && p.tint == tint);
        spec.hero = format!("props.{}", at.unwrap_or(0));
    }
}

/// Los objetos dibujados que la frase nombra como cosa; las personas y los seres no cuentan.
fn named_in(text: &str) -> Vec<&'static str> {
    use ferimenty_playbook::{objects, species};
    let mut found = Vec::new();
    for sentence in text.split(['.', ',', ';', ':', '!', '?']) {
        let words: Vec<&str> = sentence.split_whitespace().collect();
        for i in 1..words.len() {
            let before = fold(&words[i - 1].to_lowercase());
            if !matches!(
                before.as_str(),
                "el" | "la" | "los" | "las" | "un" | "una" | "unos" | "unas" | "su" | "sus"
            ) {
                continue;
            }
            let phrase = words[i..words.len().min(i + 3)].join(" ");
            // «Su casa» es de alguien, no algo que se vea.
            if before != "su"
                && before != "sus"
                && let objects::Match::Found(id) = objects::find(&phrase, text)
                && !found.contains(&id)
                && !objects::is_creature(id)
                && objects::sheet(id).is_some_and(|s| {
                    s.es.first()
                        .is_some_and(|g| species::species_of(g, "").is_none())
                })
                && !objects::denied(text, &glosses_of(id))
            {
                found.push(id);
            }
        }
    }
    found
}

/// «Dos verdes y uno amarillo» son dos grupos del mismo dibujo, y lo siguen siendo en las tomas
/// que nombran la cosa sin color.
fn split_colors(spec: &mut SceneSpec, narration: &str, idea: &str, other_shots: &[&str]) {
    use ferimenty_playbook::objects;
    let mut at = 0;
    while at < spec.props.len() {
        let id = spec.props[at].id.clone();
        let first = spec.props.iter().position(|p| p.id == id) == Some(at);
        at += 1;
        let Some(sheet) = objects::sheet(&id).filter(|s| first && s.tinte.is_some()) else {
            continue;
        };
        let mut groups = objects::groups(narration, &sheet.es);
        if groups.is_empty() && objects::attributes(narration, &sheet.es).color.is_none() {
            groups = std::iter::once(idea)
                .chain(other_shots.iter().copied())
                .map(|t| objects::groups(t, &sheet.es))
                .find(|g| !g.is_empty())
                .unwrap_or_default();
        }
        if groups.is_empty() {
            continue;
        }
        let base = spec.props[at - 1].clone();
        let hero = hero_prop(spec).map(|i| (spec.props[i].id.clone(), spec.props[i].tint.clone()));
        spec.props.retain(|p| p.id != id);
        for (count, color) in groups.into_iter().take(2) {
            let slot = [
                base.slot.as_str(),
                "below-right",
                "below-left",
                "above-right",
                "above-left",
                "center",
            ]
            .into_iter()
            .find(|slot| !spec.props.iter().any(|p| p.slot == *slot));
            if let Some(slot) = slot {
                let mut item = base.clone();
                item.slot = slot.into();
                item.tint = Some(color.into());
                item.count = (count > 1).then_some(count);
                spec.props.push(item);
            }
        }
        if let Some((id, tint)) = hero {
            let at = spec
                .props
                .iter()
                .position(|p| p.id == id && p.tint == tint)
                .or_else(|| spec.props.iter().position(|p| p.id == id));
            spec.hero = format!("props.{}", at.unwrap_or(0));
        }
    }
}

/// «Encima» y «dentro» se dibujan así: la base va antes (queda detrás) y el sujeto lleva la marca.
fn place_related(spec: &mut SceneSpec, relation: Option<&ferimenty_playbook::objects::Related>) {
    use ferimenty_playbook::objects::Relation;
    let Some(r) = relation else {
        return;
    };
    let mark = match r.how {
        Relation::On => "on",
        Relation::Inside => "inside",
        Relation::Bigger => "bigger",
        Relation::Smaller => "smaller",
        Relation::Tied => "tied",
        Relation::Hung => "hung",
        Relation::Beside => return,
    };
    let at = |id: &str| spec.props.iter().position(|p| p.id == id);
    let (Some(mut base), Some(mut subject)) = (at(&r.base), at(&r.subject)) else {
        return;
    };
    let hero = hero_prop(spec).map(|i| spec.props[i].id.clone());
    if subject < base {
        let (first, second) = (
            spec.props[subject].slot.clone(),
            spec.props[base].slot.clone(),
        );
        spec.props.swap(subject, base);
        spec.props[subject].slot = first;
        spec.props[base].slot = second;
        std::mem::swap(&mut base, &mut subject);
    }
    // La base va justo delante: con otra cosa en medio, esa otra pasaría por el apoyo.
    if subject > base + 1 {
        let moved = spec.props.remove(base);
        spec.props.insert(subject - 1, moved);
        base = subject - 1;
    }
    // Todos los grupos de lo mismo van igual: cada uno con su cuerda o en su sitio.
    for item in spec.props.iter_mut().filter(|p| p.id == r.subject) {
        item.faces = Some(mark.into());
    }
    // El destinatario queda enfrente, mirando a quien le habla.
    if let Some(toward) = &r.toward
        && let Some(other) = spec.props.iter_mut().find(|p| p.id == *toward)
    {
        other.faces = Some("right".into());
    }
    // La comparación la dibuja la marca; una exageración suelta la falsearía.
    if matches!(r.how, Relation::Bigger | Relation::Smaller) {
        spec.props[subject].size = None;
        spec.props[base].size = None;
    }
    point_hero(spec, hero.as_deref());
}

/// Un montón de monedas, el agua o los dulces van dentro del recipiente del plano, se diga como
/// se diga.
fn fill_containers(spec: &mut SceneSpec) {
    use ferimenty_playbook::objects::{self, Related, Relation};
    if spec
        .props
        .iter()
        .any(|p| p.faces.as_deref() == Some("inside"))
    {
        return;
    }
    let filling = |p: &PropRef| objects::sheet(&p.id).is_some_and(|s| s.contenido);
    let (Some(content), Some(container)) = (
        spec.props.iter().find(|p| filling(p)),
        spec.props.iter().find(|p| objects::is_container(&p.id)),
    ) else {
        return;
    };
    let relation = Related {
        subject: content.id.clone(),
        base: container.id.clone(),
        how: Relation::Inside,
        toward: None,
    };
    place_related(spec, Some(&relation));
}

fn direct_view(spec: &mut SceneSpec, text: &str) -> bool {
    use ferimenty_domain::{AmbientEffect::*, FigureView::*, ViewAngle};
    let words: Vec<_> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let cue = |phrase: &[&str]| {
        words.windows(phrase.len()).enumerate().any(|(i, w)| {
            w == phrase
                && !words[i.saturating_sub(3)..i]
                    .iter()
                    .any(|w| matches!(*w, "no" | "sin" | "nunca" | "ni"))
        })
    };
    let any = |cues: &[&str]| cues.iter().any(|w| cue(&[w]));
    let mut changed = false;
    if spec.atmosphere.is_empty() && spec.bg.local_png.is_none() {
        let wind = any(&["viento", "brisa", "vendaval"]);
        for (effect, visible) in [
            (
                Vegetation,
                any(&["vegetacion", "arbustos"])
                    || (wind && matches!(spec.bg.scene.as_deref(), Some("bosque" | "parque"))),
            ),
            (Wind, wind),
            (
                Rain,
                any(&["lluvia", "llueve", "llovia", "llovizna", "lloviendo"]),
            ),
            (
                Water,
                any(&["olas", "oleaje"])
                    || (spec.bg.scene.as_deref() == Some("mar-abierto") && any(&["mar", "oceano"])),
            ),
            (Smoke, any(&["humo", "humea", "humeante"])),
        ] {
            if visible {
                spec.atmosphere.push(effect);
                changed = true;
            }
        }
    }
    if spec.elevation.is_none() {
        spec.elevation = if cue(&["contrapicado"]) || cue(&["camara", "desde", "abajo"]) {
            Some(ViewAngle::Low)
        } else if cue(&["plano", "picado"]) || cue(&["camara", "desde", "arriba"]) {
            Some(ViewAngle::High)
        } else {
            None
        };
        changed |= spec.elevation.is_some();
    }
    if spec.viewpoint.is_none()
        && spec.cast.len() == 1
        && spec.hero == "cast.0"
        && matches!(spec.style_ref.as_str(), "simple-eficaz" | "comic-warm")
        && spec
            .composition
            .as_ref()
            .is_none_or(|c| c.staging.is_none())
        && matches!(
            spec.cast[0].pose.as_str(),
            "front" | "neutral" | "parado" | "marcha" | "corre" | "entrando" | "side"
        )
    {
        let left = cue(&["izquierda"]);
        spec.viewpoint = if cue(&["media", "vuelta"])
            || cue(&["se", "da", "la", "vuelta"])
            || cue(&["se", "gira", "de", "espaldas"])
        {
            Some(TurnAway)
        } else if cue(&["de", "espaldas"]) {
            Some(Back)
        } else if cue(&["se", "gira"])
            || cue(&["se", "giro"])
            || cue(&["gira", "a", "la", "derecha"])
            || cue(&["gira", "a", "la", "izquierda"])
        {
            Some(if left { TurnLeft } else { TurnRight })
        } else if cue(&["de", "perfil"]) {
            Some(if left { ProfileLeft } else { ProfileRight })
        } else {
            None
        };
        if spec.viewpoint.is_some() {
            spec.cast[0].body = Some("parado".into());
            changed = true;
        }
    }
    changed
}

fn stage_action(
    spec: &mut SceneSpec,
    brief: &SceneBrief,
    direction: Option<&SceneDirection>,
) -> bool {
    let action = direction.and_then(|d| d.visual_action.as_ref());
    if action.is_some_and(|action| action.source == ActionSource::User)
        || !ferimenty_scene::composition::is_composable(spec.template)
    {
        return false;
    }
    let catalog = AssetCatalog::embedded();
    let normalized = fold(&brief.beat.narration.to_lowercase());
    let visible_words: Vec<_> = normalized
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let mut expression = false;
    if direction.is_none_or(|d| d.user_note.is_none() && d.data_point.is_none()) {
        if spec.cast.len() == 1
            && brief.cast.len() <= 1
            && spec.art.is_none()
            && spec.fragment.is_none()
            && matches!(spec.cast[0].expression.as_str(), "neutral" | "calm")
            && let Some(cue) = emotion_cue(&visible_words)
        {
            spec.cast[0].expression = cue.into();
            expression = true;
        }
        if interaction(spec, brief, &visible_words)
            || (brief.cast.len() <= 1 && environment_action(spec, &visible_words))
        {
            return true;
        }
    }
    if spec.cast.len() == 1
        && spec.art.is_none()
        && direction.is_none_or(|d| d.user_note.is_none() && d.data_point.is_none())
        && spec
            .composition
            .as_ref()
            .is_none_or(|c| c.staging.is_none())
        && matches!(spec.cast[0].pose.as_str(), "front" | "neutral" | "parado")
        && let Some(pose) = travel_pose(&visible_words)
    {
        spec.cast[0].pose = pose.into();
        spec.cast[0].body = Some("parado".into());
        return true;
    }
    // Si al mover un objeto aparece una pista, el detalle muestra la pista ya descubierta.
    let note_number = visible_words
        .iter()
        .position(|word| matches!(*word, "aparecio" | "revelo" | "descubrio"))
        .filter(|_| {
            normalized.contains("al levantar")
                || normalized.contains("al quitar")
                || normalized.contains("al mover")
        })
        .and_then(|at| {
            let after = &visible_words[at + 1..];
            (after.contains(&"papel") || after.contains(&"nota")).then_some(after)
        })
        .and_then(|words| {
            words.windows(2).find_map(|span| {
                if span[0] != "numero" {
                    return None;
                }
                span[1].parse::<u32>().ok().filter(|n| *n <= 9999)
            })
        });
    let inside_railcar = [
        "dentro del tren",
        "dentro del vagon",
        "interior del tren",
        "interior del vagon",
    ]
    .iter()
    .any(|phrase| normalized.contains(phrase));
    let mut changed = expression;
    if inside_railcar && !spec.cast.is_empty() && spec.bg.scene.as_deref() != Some("vagon") {
        spec.bg.scene = Some("vagon".into());
        changed = true;
    }
    if inside_railcar
        && spec.cast.len() == 1
        && visible_words.contains(&"ventana")
        && visible_words.iter().any(|word| {
            word.starts_with("mir") || word.starts_with("asom") || word.starts_with("observ")
        })
    {
        stage_solo(spec, Staging::LookingOut);
        return true;
    }
    changed |= direction.is_some_and(|d| separate_architecture(spec, d));
    if stairs_in_depth(spec, &visible_words, direction) {
        return true;
    }
    if spec.bg.scene.as_deref() == Some("estacion") && visible_words.contains(&"billete") {
        for object in &mut spec.props {
            if matches!(
                object.id.as_str(),
                "billete" | "ic-cash" | "ic-cash-banknote"
            ) {
                object.id = "ic-ticket".into();
                changed = true;
            }
        }
    }
    if matches!(spec.bg.scene.as_deref(), Some("cafeteria" | "cocina"))
        && !visible_words
            .iter()
            .any(|w| matches!(*w, "pesas" | "gimnasio" | "mancuernas"))
        && spec.props.iter().any(|p| p.id == "ic-barbell")
    {
        spec.props.retain(|p| p.id != "ic-barbell");
        spec.hero = if !spec.cast.is_empty() {
            "cast.0"
        } else if !spec.props.is_empty() {
            "props.0"
        } else {
            "title"
        }
        .into();
        spec.motion = None;
        changed = true;
    }
    if spec.cast.len() == 1
        && ["puerta al fondo", "puerta del fondo"]
            .iter()
            .any(|cue| normalized.contains(cue))
        && !spec
            .props
            .iter()
            .any(|p| matches!(p.id.as_str(), "puerta" | "ic-door"))
        && let Some(comp) = &mut spec.composition
        && spec.props.len() < catalog.template(spec.template).props_max
    {
        spec.props.push(prop("puerta", "below-right"));
        comp.floor = true;
        spec.motion = None;
        changed = true;
    }
    if !visible_words
        .iter()
        .any(|w| matches!(*w, "no" | "nunca" | "sin" | "jamas" | "ni"))
        && matches!(spec.cast.len(), 1 | 2)
        && spec.props.len() == 1
        && !catalog.grounded_props.contains_key(&spec.props[0].id)
        && action.is_some_and(|a| {
            let verb = fold(&a.verb.to_lowercase());
            ["mostr", "ensen", "exhib", "sosten"]
                .iter()
                .any(|v| verb.starts_with(v))
        })
        && let Some(comp) = &mut spec.composition
        && comp.staging.is_none()
    {
        spec.cast[0].pose = "senala".into();
        spec.hero = "cast.0".into();
        spec.motion = None;
        comp.staging = Some(Staging::Presenting);
        changed = true;
    }
    // Un color es un atributo de un objeto reconocido. Su silueta proviene del recurso del motor.
    for sentence in normalized.split(['.', '!', '?', ';', ',']) {
        let voice: Vec<_> = sentence.split_whitespace().collect();
        for pair in voice.windows(2) {
            let Some(tint) = color_name(pair[1]) else {
                continue;
            };
            let id = resolve_element(pair[0], brief).id.filter(|id| {
                catalog.symbol(&format!("draw-{id}")).is_some()
                    || ferimenty_playbook::icons::Library::embedded().contains(id)
            });
            // La palabra puede ilustrarse ya con otro dibujo y nombrar aún el icono que está.
            let icons = ferimenty_playbook::icons::Library::embedded().search(pair[0], 8, None);
            if let Some(object) = spec.props.iter_mut().find(|p| {
                Some(&p.id) == id.as_ref()
                    || icons.iter().any(|hit| {
                        hit.score >= ferimenty_playbook::icons::LEXICAL_MIN && hit.id == p.id
                    })
            }) {
                object.tint = Some(tint.into());
                changed = true;
            } else if let Some(id) = &id
                && action.is_some_and(|a| {
                    a.resolved
                        .iter()
                        .any(|r| r.id.as_deref() == Some(id.as_str()))
                })
            {
                let template = catalog.template(spec.template);
                let layout = if spec.aspect == Aspect::Horizontal {
                    &template.h
                } else {
                    &template.v
                };
                if spec.props.len() < template.props_max
                    && let Some(slot) =
                        ["below-right", "below-left", "center"]
                            .into_iter()
                            .find(|slot| {
                                layout.props.contains_key(*slot)
                                    && !spec.props.iter().any(|p| p.slot == *slot)
                                    && !spec.cast.iter().any(|p| p.slot == *slot)
                            })
                {
                    spec.props.push(PropRef {
                        id: id.clone(),
                        slot: slot.into(),
                        tint: Some(tint.into()),
                        count: None,
                        size: None,
                        faces: None,
                    });
                    changed = true;
                }
            }
            // Si el texto de pantalla pierde el referente de una posesión, muestra la pista.
            let title = fold(&spec.title.text.to_lowercase());
            if spec
                .props
                .iter()
                .any(|object| Some(&object.id) == id.as_ref() && object.tint.is_some())
                && direction.is_none_or(|d| d.data_point.is_none())
                && title
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| matches!(word, "duena" | "dueno"))
                && !title.split_whitespace().any(|word| word == pair[0])
            {
                spec.title.text = format!("{} {}", pair[0], pair[1]).to_uppercase();
            }
        }
        // La superficie sostiene un solo objeto: con dos pedidos, se colocan los dos.
        let asked = direction
            .and_then(|d| d.visual_action.as_ref())
            .into_iter()
            .flat_map(|a| &a.must_show)
            .filter_map(|wanted| {
                let found = resolve_element(split_pin(wanted).0, brief);
                found.id.filter(|_| found.kind.as_deref() == Some("prop"))
            })
            .collect::<std::collections::HashSet<_>>()
            .len();
        let related = ferimenty_playbook::objects::related(&brief.beat.narration, None).is_some();
        if let Some((surface, mut subject)) =
            on_surface(&voice, brief).filter(|_| asked < 2 && !related)
        {
            if note_number.is_some() && surface != Surface::Roof {
                subject = "ic-file".into();
            }
            let mut object = spec
                .props
                .iter()
                .find(|p| p.id == subject)
                .cloned()
                .unwrap_or_else(|| prop(&subject, "center"));
            object.slot = "center".into();
            spec.template = Template::PropFocus;
            spec.cast.clear();
            spec.props = vec![object];
            spec.hero = "props.0".into();
            spec.bg.scene = None;
            spec.composition = Some(Composition {
                shot: if surface == Surface::Roof {
                    ShotScale::General
                } else {
                    ShotScale::PrimerPlano
                },
                anchor: Anchor::Center,
                floor: false,
                staging: Some(Staging::OnSurface { surface }),
                rider_look: None,
                note_number: if subject == "ic-file" {
                    note_number
                } else {
                    None
                },
            });
            spec.fragment = None;
            spec.motion = None;
            spec.framing = None;
            spec.camera.movement = CameraMove::None;
            spec.camera.anchor = CameraAnchor::Center;
            return true;
        }
    }

    let words: Vec<_> = normalized.split(|c: char| !c.is_alphanumeric()).collect();
    let names_bike = words
        .iter()
        .any(|w| matches!(*w, "bici" | "bicis" | "bicicleta" | "bicicletas"));
    let names_car = words.iter().any(|w| {
        matches!(
            *w,
            "coche" | "coches" | "carro" | "carros" | "auto" | "autos" | "automovil"
        )
    });
    if names_bike && !names_car {
        let already_shown = spec.props.iter().any(|p| p.id == "ic-bike");
        if let Some(wrong) = spec.props.iter_mut().find(|p| p.id == "ic-car")
            && !already_shown
        {
            wrong.id = "ic-bike".into();
            wrong.tint = None;
            changed = true;
        }
    }
    let parked = words
        .windows(2)
        .any(|w| matches!(w, ["bici" | "bicicleta", "estacionada" | "aparcada"]));
    if parked {
        spec.cast.clear();
        spec.props = vec![prop("ic-bike", "center")];
        if words.contains(&"puerta") {
            spec.props.push(prop("puerta", "below-right"));
        }
        spec.template = Template::PropFocus;
        spec.hero = "props.0".into();
        spec.composition = Some(Composition {
            shot: ShotScale::General,
            anchor: Anchor::Center,
            floor: false,
            staging: Some(Staging::Parked),
            rider_look: None,
            note_number: None,
        });
        spec.fragment = None;
        spec.motion = None;
        spec.framing = None;
        spec.camera.movement = CameraMove::None;
        spec.camera.anchor = CameraAnchor::Center;
        return true;
    }
    let pedals = words
        .iter()
        .any(|w| matches!(*w, "pedalea" | "pedaleaba" | "pedaleo" | "pedaleando"));
    let moving_cyclist = words.contains(&"ciclista")
        && words.iter().any(|w| {
            matches!(
                *w,
                "paso" | "cruzo" | "avanzaba" | "venia" | "detener" | "esquivo" | "freno"
            )
        });
    if !(pedals || moving_cyclist)
        || words.contains(&"desmonto")
        || words.windows(2).any(|w| w == ["se", "bajo"])
    {
        return changed;
    }
    let has_observer = words.contains(&"ciclista")
        && words.iter().any(|w| {
            matches!(
                *w,
                "detuvo" | "detener" | "llamo" | "aviso" | "miro" | "observo" | "esperaba"
            )
        });
    if !has_observer {
        spec.cast.clear();
    }
    spec.cast.truncate(1);
    let hand_up = words
        .windows(3)
        .any(|span| span == ["levanto", "la", "mano"]);
    if has_observer && spec.cast.is_empty() {
        spec.cast.push(CastMember {
            id: brief
                .cast
                .first()
                .map_or_else(|| "cuerpo".into(), |entry| entry.symbol_id.clone()),
            pose: "front".into(),
            expression: "worried".into(),
            slot: "left".into(),
            scale: 1.0,
            outfit: None,
            body: Some("parado".into()),
            look: None,
        });
    }
    if let Some(observer) = spec.cast.first_mut() {
        observer.slot = "left".into();
        observer.body.get_or_insert_with(|| "parado".into());
        if hand_up {
            observer.pose = "levanta-mano".into();
        }
    }
    spec.template = if spec.cast.is_empty() {
        Template::PropFocus
    } else {
        Template::SoloReaction
    };
    spec.hero = if spec.cast.is_empty() {
        "props.0"
    } else {
        "cast.0"
    }
    .into();
    spec.props = vec![prop("ic-bike", "below-right")];
    if names_car {
        spec.props.push(prop("ic-car", "above-left"));
    } else if normalized.contains("camino cortado")
        || normalized.contains("camino bloqueado")
        || normalized.contains("sendero cerrado")
    {
        spec.props.push(prop("ic-barrier-block", "above-left"));
    }
    if spec.bg.scene.is_none()
        && words
            .iter()
            .any(|w| matches!(*w, "calle" | "calzada" | "carretera"))
    {
        spec.bg.scene = Some("calle".into());
    }
    spec.composition = Some(Composition {
        shot: ShotScale::General,
        anchor: Anchor::Center,
        floor: false,
        staging: Some(Staging::Riding),
        rider_look: None,
        note_number: None,
    });
    spec.fragment = None;
    spec.motion = None;
    spec.framing = None;
    spec.camera.movement = CameraMove::None;
    spec.camera.anchor = CameraAnchor::Center;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_and_view_respect_direction_and_validate() {
        use ferimenty_domain::{AmbientEffect::*, FigureView::*, ViewAngle};
        for preset in ["simple-eficaz", "comic-warm"] {
            let mut s: SceneSpec = serde_json::from_str(include_str!(
                "../../../../bench/fidelidad/iluminacion/P01.json"
            ))
            .unwrap();
            s.style_ref = preset.into();
            if preset == "comic-warm" {
                s.bg.token = "arcilla".into();
            }
            s.cast[0].pose = "marcha".into();
            assert!(!direct_view(&mut s, "no se gira, sin lluvia ni viento"));
            assert!(direct_view(
                &mut s,
                "camina de perfil hacia la izquierda bajo la lluvia y el viento en contrapicado"
            ));
            assert_eq!(s.viewpoint, Some(ProfileLeft));
            assert_eq!(s.elevation, Some(ViewAngle::Low));
            assert_eq!(s.atmosphere, [Vegetation, Wind, Rain]);
            assert!(!direct_view(
                &mut s,
                "da media vuelta entre el humo en plano picado"
            ));
            let style = ferimenty_domain::StyleConfig {
                preset: preset.into(),
                ..Default::default()
            };
            let report = ferimenty_scene::validate_spec(&serde_json::json!(s), &style);
            assert!(report.ok, "{:?}", report.errors);
            s.cast.clear();
            assert!(
                ferimenty_scene::validate_spec(&serde_json::json!(s), &style)
                    .errors
                    .iter()
                    .any(|e| e.code == "bad_viewpoint")
            );
        }
    }

    #[test]
    fn physical_actions_are_exclusive_and_valid() {
        for preset in ["simple-eficaz", "comic-warm"] {
            for (text, stage) in [
                ("abre la puerta", Staging::OpenDoor),
                ("se sienta en una silla", Staging::SitDown),
                ("recoge un regalo rojo", Staging::PickUp),
                ("sube tres escalones", Staging::ClimbStairs),
                ("golpea el clavo con un martillo", Staging::Hammer),
            ] {
                let mut s: SceneSpec = serde_json::from_str(include_str!(
                    "../../../../bench/fidelidad/iluminacion/P01.json"
                ))
                .unwrap();
                s.style_ref = preset.into();
                if preset == "comic-warm" {
                    s.bg.token = "arcilla".into();
                }
                let style = ferimenty_domain::StyleConfig {
                    preset: preset.into(),
                    ..Default::default()
                };
                assert!(!environment_action(&mut s, &["no", "abre", "la", "puerta"]));
                assert!(!environment_action(
                    &mut s,
                    &["el", "martillo", "y", "el", "clavo"]
                ));
                assert!(!environment_action(
                    &mut s,
                    &["abre", "la", "puerta", "y", "recoge", "un", "libro"]
                ));
                assert!(environment_action(
                    &mut s,
                    &text.split_whitespace().collect::<Vec<_>>()
                ));
                assert_eq!(s.composition.as_ref().unwrap().staging, Some(stage));
                let report = ferimenty_scene::validate_spec(&serde_json::json!(s), &style);
                assert!(report.ok, "{text} {preset}: {:?}", report.errors);
            }
        }
        assert_eq!(emotion_cue(&["sonrie"]), Some("happy"));
        assert_eq!(emotion_cue(&["sin", "miedo"]), None);
        assert_eq!(emotion_cue(&["triste", "o", "feliz"]), None);
    }

    #[test]
    fn travel_requires_one_affirmative_action() {
        assert_eq!(
            travel_pose(&["ana", "camina", "por", "el", "camino"]),
            Some("marcha")
        );
        assert_eq!(travel_pose(&["entra", "al", "cuarto"]), Some("entrando"));
        assert_eq!(travel_pose(&["bruno", "corrio"]), Some("corre"));
        for text in ["el camino", "no corre", "entra en panico", "camina y corre"] {
            assert_eq!(
                travel_pose(&text.split_whitespace().collect::<Vec<_>>()),
                None
            );
        }
    }
    use ferimenty_domain::VisualAction;

    #[test]
    fn explicit_interaction_preserves_the_named_speaker_and_the_object() {
        let mut project = ferimenty_testkit::builders::sample_project(
            "p1",
            "Reencuentro",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        project.beats = crate::segmenter::RuleSegmenter::segment("Ana y Bruno.", 1).beats;
        let tokens = ferimenty_playbook::StyleTokens::load("simple-eficaz", None).unwrap();
        let mut brief =
            ferimenty_playbook::brief::compose(&ferimenty_playbook::brief::BriefInput {
                project: &project,
                beat: &project.beats[0],
                shot: ferimenty_domain::ShotKind::Single,
                tokens: &tokens,
                findings: &[],
            });
        brief.cast = serde_json::from_value(serde_json::json!([
            {"name":"Inés","symbol_id":"cuerpo","anchor":"gafas","accessories":[]},
            {"name":"Bruno","symbol_id":"defensa","anchor":"camisa","accessories":[]}
        ]))
        .unwrap();
        let original: SceneSpec = serde_json::from_str(include_str!(
            "../../../../bench/fidelidad/iluminacion/P02.json"
        ))
        .unwrap();
        for (text, stage, first) in [
            ("Inés y Bruno se miran.", Staging::Facing, "cuerpo"),
            (
                "Bruno le dice algo a Inés.",
                Staging::Conversation,
                "defensa",
            ),
            ("Inés y Bruno se abrazan.", Staging::Embrace, "cuerpo"),
            ("Bruno abrazó a Inés.", Staging::Embrace, "defensa"),
            ("Inés y Bruno se dan un abrazo.", Staging::Embrace, "cuerpo"),
            (
                "Inés y Bruno intercambian un sobre rojo.",
                Staging::Handoff,
                "cuerpo",
            ),
            (
                "Bruno le entrega un sobre rojo a Inés.",
                Staging::Handoff,
                "defensa",
            ),
            (
                "Inés le muestra la llave a Bruno.",
                Staging::Presenting,
                "cuerpo",
            ),
        ] {
            brief.beat.narration = text.into();
            let mut scene = original.clone();
            scene.cast.truncate(1);
            assert!(apply(&mut scene, &brief, None), "{text}");
            assert_eq!(scene.composition.as_ref().unwrap().staging, Some(stage));
            assert_eq!(scene.cast.len(), 2);
            assert_eq!(scene.cast[0].id, first);
            assert_eq!(
                scene
                    .cast
                    .iter()
                    .find(|a| a.id == "cuerpo")
                    .unwrap()
                    .outfit
                    .as_deref(),
                Some("gafas")
            );
            if stage == Staging::Handoff {
                assert_eq!(scene.props.len(), 1);
                assert_eq!(scene.props[0].id, "ic-mail");
                assert_eq!(scene.props[0].tint.as_deref(), Some("rojo"));
            }
            let report =
                ferimenty_scene::validate_spec(&serde_json::json!(scene), &project.ajustes.estilo);
            assert!(report.ok, "{text} {:?}", report.errors);
        }
        for text in [
            "No se abrazan.",
            "Bruno entrega una mesa a Inés.",
            "Bruno mira al cielo.",
            "Bruno abraza un árbol.",
            "Bruno e Inés se miran en el espejo.",
            "Bruno mira a la puerta.",
            "Se miran y se abrazan.",
            "Inés entrega una llave y un libro a Bruno.",
        ] {
            let mut scene = original.clone();
            brief.beat.narration = text.into();
            apply(&mut scene, &brief, None);
            assert_eq!(scene.composition.unwrap().staging, None, "{text}");
        }
    }

    #[test]
    fn a_library_prop_keeps_its_narrated_color() {
        let mut project = ferimenty_testkit::builders::sample_project(
            "p1",
            "Correo",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        project.beats = crate::segmenter::RuleSegmenter::segment("Sobre azul en la mesa.", 1).beats;
        let beat = &project.beats[0];
        let tokens = ferimenty_playbook::StyleTokens::load("simple-eficaz", None).unwrap();
        let brief = ferimenty_playbook::brief::compose(&ferimenty_playbook::brief::BriefInput {
            project: &project,
            beat,
            shot: ferimenty_domain::ShotKind::Single,
            tokens: &tokens,
            findings: &[],
        });
        let mut spec = ferimenty_scene::fallback_spec(beat, &project.ajustes.estilo);
        spec.template = Template::PropFocus;
        spec.cast.clear();
        spec.props = vec![prop("ic-mail", "center")];
        spec.hero = "props.0".into();
        assert!(apply(&mut spec, &brief, None));
        assert_eq!(spec.props[0].tint.as_deref(), Some("azul"));
        assert!(
            ferimenty_scene::validate_spec(&serde_json::json!(spec), &project.ajustes.estilo).ok
        );
    }

    #[test]
    fn an_opening_is_not_a_foreground_object_when_the_action_shows_something_else() {
        let project = ferimenty_testkit::builders::sample_project(
            "p1",
            "Taller",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        let beat = crate::segmenter::RuleSegmenter::segment("Entregó la carta en el taller.", 1)
            .beats
            .remove(0);
        let mut spec = ferimenty_scene::fallback_spec(&beat, &project.ajustes.estilo);
        spec.cast = vec![serde_json::from_value(serde_json::json!({
            "id": "cuerpo", "slot": "center", "pose": "neutral", "expression": "neutral", "scale": 1.0
        })).unwrap()];
        spec.bg.scene = Some("taller".into());
        spec.props = vec![
            prop("puerta", "below-left"),
            prop("ic-ticket", "below-right"),
        ];
        spec.hero = "props.1".into();
        let mut direction = SceneDirection::basic("entrega una carta", "entrega", "centro");
        direction.visual_action = Some(VisualAction {
            subject: "la sobrina".into(),
            verb: "entrega la carta".into(),
            ..VisualAction::default()
        });
        assert!(separate_architecture(&mut spec, &direction));
        assert_eq!(spec.props.len(), 1);
        assert_eq!(spec.props[0].id, "ic-ticket");
        assert_eq!(spec.hero, "props.0");
    }
}
