//! Disposición de relaciones físicas recuperables de la voz. La dirección libre puede fijar su propio plano.

use ferimenty_domain::{
    ActionSource, Anchor, Aspect, CameraAnchor, CameraMove, CastMember, Composition, PropRef,
    SceneBrief, SceneDirection, SceneSpec, ShotScale, Staging, Surface, Template,
};
use ferimenty_playbook::{AssetCatalog, brief::fold, fidelity::resolve_element};

fn prop(id: &str, slot: &str) -> PropRef {
    PropRef {
        id: id.into(),
        slot: slot.into(),
        tint: None,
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
            let found = resolve_element(pair[0], brief);
            let Some(id) = found.id.filter(|id| {
                catalog.symbol(&format!("draw-{id}")).is_some()
                    || ferimenty_playbook::icons::Library::embedded().contains(id)
            }) else {
                continue;
            };
            if let Some(object) = spec.props.iter_mut().find(|p| p.id == id) {
                object.tint = Some(tint.into());
                changed = true;
            } else if action.is_some_and(|a| {
                a.resolved
                    .iter()
                    .any(|r| r.id.as_deref() == Some(id.as_str()))
            }) {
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
                    });
                    changed = true;
                }
            }
            // Si el texto de pantalla pierde el referente de una posesión, muestra la pista.
            let title = fold(&spec.title.text.to_lowercase());
            if spec
                .props
                .iter()
                .any(|object| object.id == id && object.tint.is_some())
                && direction.is_none_or(|d| d.data_point.is_none())
                && title
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| matches!(word, "duena" | "dueno"))
                && !title.split_whitespace().any(|word| word == pair[0])
            {
                spec.title.text = format!("{} {}", pair[0], pair[1]).to_uppercase();
            }
        }
        if let Some((surface, mut subject)) = on_surface(&voice, brief) {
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
