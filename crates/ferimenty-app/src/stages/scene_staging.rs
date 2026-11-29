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

pub(super) fn apply(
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
    let mut changed = false;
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
    // Un color es un atributo de un objeto reconocido. Su silueta proviene del recurso del motor.
    for sentence in normalized.split(['.', '!', '?', ';', ',']) {
        let voice: Vec<_> = sentence.split_whitespace().collect();
        for pair in voice.windows(2) {
            let Some(tint) = color_name(pair[1]) else {
                continue;
            };
            let found = resolve_element(pair[0], brief);
            let Some(id) = found
                .id
                .filter(|id| catalog.symbol(&format!("draw-{id}")).is_some())
            else {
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
