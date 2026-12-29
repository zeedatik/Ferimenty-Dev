//! Conjunto de la escena: lo que participa se ve junto en todas las tomas del mismo lugar. Cada
//! toma parte de la anterior, así que el conjunto se acumula; la voz es la que mete y saca.

use ferimenty_domain::{
    ActionSource, AgeStage, Anchor, CameraAnchor, CameraMove, CastMember, CharacterLook, Composition,
    Movement, Presentation, PropRef, SceneDirection, SceneSpec, ShotScale, Staging, Template,
};
use ferimenty_playbook::objects;
use ferimenty_playbook::protagonist::says_person;

/// Lo que cabe legible en un plano compuesto.
const MAX_CAST: usize = 2;
const MAX_PROPS: usize = 3;
/// Un objeto más alto que esto no se sostiene con la mano.
const HANDHELD_M: f32 = 1.2;

fn words(text: &str) -> Vec<String> {
    ferimenty_playbook::brief::fold(&text.to_lowercase())
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// La frase dice que algo deja la escena.
fn leaves(narration: &str) -> bool {
    let words = words(narration);
    words.iter().any(|w| w.starts_with("desaparec"))
        || words.windows(2).any(|w| {
            w[0] == "se"
                && matches!(
                    w[1].as_str(),
                    "va" | "van" | "marcha" | "marchan" | "pierde"
                )
        })
}

fn holds(narration: &str) -> bool {
    words(narration).iter().any(|w| {
        matches!(
            w.as_str(),
            "come" | "comen" | "toca" | "tocan" | "lleva" | "llevan" | "coge" | "cogen" | "bebe"
        ) || ["sosten", "sostien", "sujet", "agarr", "abraz"]
            .iter()
            .any(|stem| w.starts_with(stem))
    })
}

fn named(id: &str, narration: &str) -> bool {
    objects::sheet(id).is_some_and(|sheet| objects::mentions(narration, &sheet.es))
}

/// La acción de la toma es la que dice su frase. La de la idea, si ninguna narración la dice, se ve
/// en la toma más larga.
pub(super) fn main_action(
    direction: Option<&mut SceneDirection>,
    idea: &str,
    narration: &str,
    narrations: &[&str],
    spanish: bool,
) {
    // Sin léxico del idioma se confía en el movimiento propuesto.
    if !spanish {
        return;
    }
    let Some(action) = direction
        .and_then(|d| d.visual_action.as_mut())
        .filter(|a| a.source == ActionSource::Model)
    else {
        return;
    };
    let longest = narrations
        .iter()
        .all(|n| n.chars().count() <= narration.chars().count());
    // Lo que propuso el director se conserva si una acción citada de la voz lo respalda.
    let proposed = action
        .movement
        .filter(|_| super::scene_check::backs_movement(action, narration));
    action.movement = Movement::from_text(narration)
        .or_else(|| {
            Movement::from_text(idea).filter(|m| {
                longest
                    && narrations
                        .iter()
                        .all(|n| Movement::from_text(n) != Some(*m))
            })
        })
        .or(proposed);
}

/// Junta el plano con lo que ya se veía. `earlier` son las narraciones anteriores; `persist`, que
/// el video es breve: en uno largo cada toma enseña lo suyo.
pub(super) fn apply(
    spec: &mut SceneSpec,
    previous: &[&SceneSpec],
    earlier: &[&str],
    narration: &str,
    (moved, now): (Option<Movement>, Option<Movement>),
    persist: bool,
) {
    spec.settled = None;
    spec.then_movement = Movement::sequence(narration)
        .get(1)
        .copied()
        .filter(|_| now.is_some());
    if !composable(spec.template) || spec.art.is_some() || spec.resolution.is_some() {
        return;
    }
    let same_place = |before: &&&SceneSpec| {
        composable(before.template)
            && before.art.is_none()
            && before
                .bg
                .scene
                .as_ref()
                .zip(spec.bg.scene.as_ref())
                .is_none_or(|(a, b)| a == b)
    };
    // En un video breve, lo que está en un lugar sigue allí al volver a él, aunque entre medias se
    // haya visto otro; en uno largo solo cuenta la toma anterior.
    let reach = if persist { usize::MAX } else { 1 };
    if let Some(before) = previous.iter().rev().take(reach).find(same_place) {
        // El movimiento recién hecho es de la toma anterior, no de una más antigua.
        let moved = moved.filter(|_| previous.last().is_some_and(|l| std::ptr::eq(*l, *before)));
        if persist {
            merge(spec, before, earlier);
        }
        keep_support(spec, before, narration, now);
        // Sin color dicho, sigue mandando el mismo grupo: es el que arrastra posición y tamaño.
        let coloured = words(narration)
            .iter()
            .any(|w| objects::color_word(w).is_some());
        // Solo entre grupos del mismo dibujo: si ahora actúa otra cosa, el mando es suyo.
        if !coloured
            && let Some(old) = hero_prop(before)
            && hero_prop(spec).is_none_or(|h| h.id == old.id)
            && let Some(i) = spec
                .props
                .iter()
                .position(|p| p.id == old.id && p.tint == old.tint)
            && spec.hero.starts_with("props.")
        {
            spec.hero = format!("props.{i}");
        }
        let same = hero_prop(spec)
            .zip(hero_prop(before))
            .is_some_and(|(a, b)| same_group(a, b));
        if same {
            // Un cambio de tamaño no se deshace porque después venga otro movimiento.
            let resized = |m: &Movement| {
                matches!(
                    m,
                    Movement::Encoger
                        | Movement::Desinflarse
                        | Movement::Derretir
                        | Movement::Alejarse
                        | Movement::Crecer
                )
            };
            spec.settled = moved
                .filter(resized)
                .or(before.settled.filter(resized))
                .or(moved)
                .or(before.settled)
                .filter(|m| {
                    !matches!(
                        m,
                        Movement::Girar | Movement::Balancear | Movement::Sonar | Movement::Brillar
                    )
                });
        } else {
            keep_size(spec, before, moved);
        }
    }
}

/// Cuando manda otra cosa, la que encogió o creció sigue así: el cambio queda en su tamaño.
fn keep_size(spec: &mut SceneSpec, before: &SceneSpec, moved: Option<Movement>) {
    let Some(old) = hero_prop(before) else {
        return;
    };
    let size = [moved, before.settled]
        .into_iter()
        .flatten()
        .find_map(|m| match m {
            Movement::Encoger | Movement::Desinflarse | Movement::Derretir => Some("small"),
            Movement::Crecer => Some("big"),
            _ => None,
        });
    if let Some(size) = size {
        for item in spec.props.iter_mut().filter(|p| same_group(p, old)) {
            item.size = Some(size.into());
        }
    }
}

/// Formas con las que la voz deshace un amarre o un apoyo.
const RELEASES: &str = "suelta sueltan solto soltaron desata desatan desato desataron desamarra \
    libera liberan libero escapa escapan escapo baja bajan salta saltan rompe rompen";

/// Lo atado, colgado, puesto encima o metido dentro sigue así mientras la voz no lo deshaga.
fn keep_support(spec: &mut SceneSpec, before: &SceneSpec, narration: &str, now: Option<Movement>) {
    let leaving = matches!(now, Some(Movement::Avanzar | Movement::Alejarse));
    let released = words(narration)
        .iter()
        .any(|w| RELEASES.split_whitespace().any(|known| known == w));
    let bound = |mark: &str| matches!(mark, "tied" | "hung");
    let support = |mark: &str| bound(mark) || matches!(mark, "on" | "inside");
    for (i, old) in before.props.iter().enumerate() {
        let Some(mark) = old.faces.as_deref().filter(|m| support(m)) else {
            continue;
        };
        // Lo atado puede agitarse; lo apoyado deja de estarlo si se va.
        let gone = released || leaving && !bound(mark);
        let base = base_of(before, i);
        // Sin sitio para su recipiente, el contenido no se queda suelto en el aire.
        if !gone
            && contained(old)
            && spec.props.len() >= MAX_PROPS
            && base.is_some_and(|b| !spec.props.iter().any(|p| same_group(p, b)))
        {
            for item in spec.props.iter_mut().filter(|p| same_group(p, old)) {
                item.faces = None;
            }
            continue;
        }
        let mut held = false;
        for item in spec.props.iter_mut().filter(|p| same_group(p, old)) {
            if gone && item.faces.as_deref() == Some(mark) {
                item.faces = None;
            } else if !gone && item.faces.as_deref().is_none_or(|f| !support(f)) {
                item.faces = Some(mark.into());
            }
            held |= !gone;
        }
        // La base va delante de lo que sostiene, como la dejó la toma anterior.
        if held
            && let Some(base) = base
            && !spec.props.iter().any(|p| p.id == base.id)
            && spec.props.len() < MAX_PROPS
        {
            let free = [
                "center",
                "below-left",
                "below-right",
                "above-left",
                "above-right",
            ]
            .into_iter()
            .find(|slot| !spec.props.iter().any(|p| p.slot == *slot));
            let mut base = base.clone();
            if let Some(slot) = free {
                base.slot = slot.into();
            }
            spec.props.insert(0, base);
            if let Some(index) = spec.hero.strip_prefix("props.") {
                let next = index.parse::<usize>().map_or(0, |n| n + 1);
                spec.hero = format!("props.{next}");
            }
        }
    }
}

fn supported(prop: &PropRef) -> bool {
    matches!(
        prop.faces.as_deref(),
        Some("tied" | "hung" | "on" | "inside")
    )
}

fn contained(prop: &PropRef) -> bool {
    matches!(prop.faces.as_deref(), Some("on" | "inside"))
}

/// Lo que sostiene al objeto `i`: el último sin apoyo que lo precede o, si no, el primero.
fn base_of(spec: &SceneSpec, i: usize) -> Option<&PropRef> {
    spec.props[..i]
        .iter()
        .rev()
        .chain(&spec.props)
        .find(|p| !supported(p))
}

/// De una toma a otra solo se hereda hacia dónde mira; los apoyos los decide `keep_support`.
fn heading(prop: &PropRef) -> Option<String> {
    prop.faces
        .clone()
        .filter(|f| matches!(f.as_str(), "left" | "right"))
}

/// El mismo grupo: mismo dibujo y color; sin color dicho, vale cualquiera.
fn same_group(a: &PropRef, b: &PropRef) -> bool {
    a.id == b.id && (a.tint.is_none() || b.tint.is_none() || a.tint == b.tint)
}

fn hero_prop(spec: &SceneSpec) -> Option<&PropRef> {
    let index: usize = spec.hero.strip_prefix("props.")?.parse().ok()?;
    spec.props.get(index)
}

/// Plano cercano solo desde la segunda toma, con un único participante y sin recorrido: en los
/// demás casos recortaría algo. Una figura que se mueve entera se ve entera: plano general.
pub(super) fn frame(spec: &mut SceneSpec, before: Option<&SceneSpec>, moving: bool) {
    let first = before.is_none_or(|b| {
        b.bg.scene != spec.bg.scene
            || !(spec
                .props
                .iter()
                .any(|p| b.props.iter().any(|q| q.id == p.id))
                || spec
                    .cast
                    .iter()
                    .any(|m| b.cast.iter().any(|c| c.id == m.id)))
    });
    let crowded = spec.cast.len() + spec.props.len() > 1;
    let runs = moving && !spec.cast.is_empty();
    let close = spec
        .composition
        .as_ref()
        .is_some_and(|c| c.shot == ShotScale::PrimerPlano || runs && c.shot == ShotScale::Medio);
    if !composable(spec.template)
        || spec.art.is_some()
        || !(first || crowded || moving || spec.settled.is_some())
        || !close
    {
        return;
    }
    if let Some(composition) = &mut spec.composition {
        composition.shot = if runs {
            ShotScale::General
        } else {
            ShotScale::Medio
        };
    }
    spec.framing = None;
    spec.camera.movement = CameraMove::None;
    spec.camera.anchor = CameraAnchor::Center;
    spec.motion = None;
}

fn composable(template: Template) -> bool {
    matches!(
        template,
        Template::PropFocus | Template::SoloReaction | Template::DuoDialogue | Template::TrioGroup
    )
}

fn merge(spec: &mut SceneSpec, before: &SceneSpec, earlier: &[&str]) {
    let gone: Vec<&&str> = earlier.iter().filter(|n| leaves(n)).collect();
    let focus = focus_of(spec).or_else(|| focus_of(before));

    let mut cast: Vec<CastMember> = before
        .cast
        .iter()
        .filter(|m| spec.cast.iter().any(|c| c.id == m.id) || !gone.iter().any(|n| says_person(n)))
        .map(|m| spec.cast.iter().find(|c| c.id == m.id).unwrap_or(m).clone())
        .collect();
    for member in &spec.cast {
        if !cast.iter().any(|m| m.id == member.id) {
            cast.push(member.clone());
        }
    }

    // Dos entradas con el mismo dibujo y distinto color son dos grupos.
    let mut now: Vec<Option<&PropRef>> = spec.props.iter().map(Some).collect();
    let mut props: Vec<PropRef> = Vec::new();
    for old in &before.props {
        let found = now
            .iter_mut()
            .find(|c| c.is_some_and(|c| same_group(c, old)))
            .and_then(Option::take);
        match found {
            // Lo que esta toma no dice se conserva.
            Some(found) => props.push(PropRef {
                tint: found.tint.clone().or_else(|| old.tint.clone()),
                count: found.count.or(old.count),
                size: found.size.clone().or_else(|| old.size.clone()),
                faces: found.faces.clone().or_else(|| heading(old)),
                ..found.clone()
            }),
            None if !gone.iter().any(|n| named(&old.id, n)) => props.push(PropRef {
                faces: heading(old),
                ..old.clone()
            }),
            None => {}
        }
    }
    props.extend(now.into_iter().flatten().cloned());

    // Si no cabe todo, sale lo que esta toma no trae.
    while cast.len() > MAX_CAST {
        let out = cast
            .iter()
            .position(|m| !spec.cast.iter().any(|c| c.id == m.id));
        cast.remove(out.unwrap_or(cast.len() - 1));
    }
    while props.len() > MAX_PROPS {
        let out = props
            .iter()
            .position(|p| !spec.props.iter().any(|c| same_group(c, p)));
        props.remove(out.unwrap_or(props.len() - 1));
    }
    // Lo que iba dentro o encima de algo que ya no está sale con él.
    let orphans: Vec<&PropRef> = before
        .props
        .iter()
        .enumerate()
        .filter(|(i, old)| {
            contained(old)
                && base_of(before, *i).is_some_and(|b| !props.iter().any(|p| same_group(p, b)))
        })
        .map(|(_, old)| old)
        .collect();
    props.retain(|p| {
        spec.props.iter().any(|c| same_group(c, p)) || !orphans.iter().any(|o| same_group(o, p))
    });
    let added = cast.len() != spec.cast.len()
        || props.len() != spec.props.len()
        || props
            .iter()
            .zip(&spec.props)
            .any(|(a, b)| !same_group(a, b));
    if !added || cast.len() + props.len() == 0 {
        return;
    }

    // El dibujo local de antes sigue mientras su objeto siga en el plano.
    if spec.fragment.is_none() && props.iter().any(|p| p.id == ferimenty_scene::DRAWN_PROP_ID) {
        spec.fragment.clone_from(&before.fragment);
    }
    place(spec, cast, props, focus);
}

/// (es reparto, id, color) del héroe.
type Focus = (bool, String, Option<String>);

/// Reparte los huecos del conjunto: cada número de participantes tiene siempre los mismos.
fn place(
    spec: &mut SceneSpec,
    mut cast: Vec<CastMember>,
    mut props: Vec<PropRef>,
    focus: Option<Focus>,
) {
    let prop_slots: &[&str] = match cast.len() {
        0 => &["center", "below-left", "below-right"],
        1 => &["below-right", "below-left", "above-right"],
        _ => &["below-left", "below-right", "above"],
    };
    let cast_slots: &[&str] = match cast.len() {
        1 if props.is_empty() => &["center"],
        1 => &["left"],
        _ => &["left", "right"],
    };
    for (prop, slot) in props.iter_mut().zip(prop_slots) {
        prop.slot = (*slot).into();
    }
    for (member, slot) in cast.iter_mut().zip(cast_slots) {
        member.slot = (*slot).into();
    }
    spec.template = match cast.len() {
        0 => Template::PropFocus,
        1 => Template::SoloReaction,
        _ => Template::DuoDialogue,
    };
    spec.hero = focus
        .and_then(|(is_cast, id, tint)| {
            if is_cast {
                let i = cast.iter().position(|m| m.id == id)?;
                Some(format!("cast.{i}"))
            } else {
                let i = props
                    .iter()
                    .position(|p| p.id == id && (tint.is_none() || p.tint == tint))?;
                Some(format!("props.{i}"))
            }
        })
        .unwrap_or_else(|| {
            if cast.is_empty() && props.is_empty() {
                "title".into()
            } else if cast.is_empty() {
                "props.0".into()
            } else {
                "cast.0".into()
            }
        });
    spec.cast = cast;
    spec.props = props;
    // Una relación física solo dibuja a sus dos participantes.
    if let Some(composition) = &mut spec.composition {
        composition.staging = None;
    }
    spec.motion = None;
}

fn focus_of(s: &SceneSpec) -> Option<Focus> {
    let (kind, index) = s.hero.split_once('.')?;
    let index: usize = index.parse().ok()?;
    match kind {
        "cast" => s.cast.get(index).map(|m| (true, m.id.clone(), None)),
        "props" => s
            .props
            .get(index)
            .map(|p| (false, p.id.clone(), p.tint.clone())),
        _ => None,
    }
}

/// Quien se nombra siempre tiene figura, aunque el reparto llegara vacío; sin nadie nombrado ni
/// aludido (`anyone`), ninguna persona entra.
pub(super) fn cast_people(
    spec: &mut SceneSpec,
    named: &[String],
    anyone: bool,
    before: Option<&SceneSpec>,
    look_of: &dyn Fn(&str) -> CharacterLook,
) {
    if spec.art.is_some() || spec.resolution.is_some() {
        return;
    }
    let room = composable(spec.template)
        || matches!(spec.template, Template::TitleInfographic | Template::CtaEnd);
    let human = |m: &CastMember| m.look.is_none_or(|l| l.species.is_none());
    let focus = focus_of(spec);
    let mut cast = spec.cast.clone();
    if !anyone {
        cast.retain(|m| !human(m));
        if cast.len() == spec.cast.len() {
            return;
        }
    } else {
        let need = named.len().min(MAX_CAST);
        // Ni una figura de más: sobra la que no venía de la toma anterior.
        if room && need > 0 && cast.iter().filter(|m| human(m)).count() > need {
            let seen = |m: &CastMember| before.is_some_and(|b| b.cast.iter().any(|c| c.id == m.id));
            cast.sort_by_key(|m| !seen(m));
            let mut kept = 0;
            cast.retain(|m| {
                kept += usize::from(human(m));
                !human(m) || kept <= need
            });
            let props = spec.props.iter().take(MAX_PROPS).cloned().collect();
            place(spec, cast, props, focus);
            return;
        }
        if !room || cast.iter().filter(|m| human(m)).count() >= need {
            // La edad que dice la voz manda aunque la ficha no la traiga.
            if let ([name], [member]) = (named, spec.cast.as_mut_slice())
                && let Some(look) = &mut member.look
                && look.species.is_none()
            {
                let said = look_of(name);
                // La figura venía de otro («el cartero») y en esta toma es «Rosa».
                if said.presentation != Presentation::Unspecified
                    && look.presentation != said.presentation
                {
                    *look = said;
                }
                look.age = look.age.or(said.age);
            }
            // Figuras sin seña de quién es cada una: la toman de sus nombres, en orden.
            let unsaid = |m: &CastMember| {
                m.look.is_some_and(|l| {
                    l.species.is_none() && l.presentation == Presentation::Unspecified
                })
            };
            if named.len() > 1 && spec.cast.len() == named.len() && spec.cast.iter().all(unsaid) {
                for (member, name) in spec.cast.iter_mut().zip(named) {
                    member.look = Some(look_of(name));
                }
            }
            return;
        }
        // Primero quien ya se veía, para que sea la misma persona.
        for old in before.iter().flat_map(|b| &b.cast).filter(|m| human(m)) {
            if cast.iter().filter(|m| human(m)).count() < need
                && !cast.iter().any(|m| m.id == old.id)
            {
                cast.push(old.clone());
            }
        }
        for (id, _) in ferimenty_playbook::AssetCatalog::embedded().cast.iter() {
            let have = cast.iter().filter(|m| human(m)).count();
            if have >= need {
                break;
            }
            if cast.iter().any(|m| m.id == *id) {
                continue;
            }
            cast.push(CastMember {
                id: id.clone(),
                pose: "front".into(),
                expression: "neutral".into(),
                slot: "center".into(),
                scale: 1.0,
                outfit: None,
                body: None,
                look: Some(look_of(&named[have])),
            });
        }
        cast.truncate(MAX_CAST);
    }
    let props = spec.props.iter().take(MAX_PROPS).cloned().collect();
    place(spec, cast, props, focus);
}

/// Dos adultos juntos tienen la misma talla y, si lo demás es algo que cabe en la mano, mandan
/// ellos: así no encogen respecto de la toma en la que aún no había nada.
pub(super) fn peers(spec: &mut SceneSpec) {
    let adult = |m: &CastMember| {
        m.look.is_some_and(|l| {
            l.species.is_none()
                && !matches!(l.age, Some(AgeStage::Baby | AgeStage::Child))
                && l.presentation != Presentation::Unspecified
        })
    };
    spec.peers = spec.art.is_none() && spec.cast.len() == 2 && spec.cast.iter().all(adult);
    let hand_sized = |p: &PropRef| objects::sheet(&p.id).is_none_or(|s| s.alto_m <= HANDHELD_M);
    if spec.peers && spec.hero.starts_with("props.") && spec.props.iter().all(hand_sized) {
        spec.hero = "cast.0".into();
    }
}

/// Una figura sin composición cae en un hueco a media altura: los pies van a la línea de suelo.
fn stand(spec: &mut SceneSpec) {
    if composable(spec.template) && !spec.cast.is_empty() && spec.art.is_none() {
        let composition = spec.composition.get_or_insert(Composition {
            shot: ShotScale::Medio,
            anchor: Anchor::Center,
            floor: false,
            staging: None,
            rider_look: None,
            note_number: None,
        });
        composition.floor |= spec.bg.scene.is_none();
    }
}

/// Un objeto pequeño que la frase dice que se tiene va en la mano (el punto de agarre de
/// `presenting`, que sostiene al héroe).
pub(super) fn hold(spec: &mut SceneSpec, narration: &str) {
    if spec.art.is_some() || spec.resolution.is_some() || !composable(spec.template) {
        return;
    }
    stand(spec);
    let small = |p: &PropRef| {
        p.count.is_none()
            && objects::sheet(&p.id).is_some_and(|s| s.agarre.is_some() && s.alto_m <= HANDHELD_M)
    };
    if spec.cast.len() != 1
        || spec.cast[0].look.is_some_and(|l| l.species.is_some())
        || !holds(narration)
    {
        return;
    }
    let Some(index) = spec
        .props
        .iter()
        .position(|p| small(p) && named(&p.id, narration))
        .or_else(|| spec.props.iter().position(small))
    else {
        return;
    };
    spec.hero = format!("props.{index}");
    if !composable(spec.template) {
        spec.template = Template::SoloReaction;
        spec.cast[0].slot = "center".into();
        spec.props[index].slot = "below-right".into();
    }
    spec.composition
        .get_or_insert(Composition {
            shot: ShotScale::Medio,
            anchor: Anchor::Center,
            floor: false,
            staging: None,
            rider_look: None,
            note_number: None,
        })
        .staging = Some(Staging::Presenting);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferimenty_domain::StyleConfig;
    use serde_json::json;

    fn shot(cast: serde_json::Value, props: serde_json::Value, hero: &str) -> SceneSpec {
        let beat = crate::segmenter::RuleSegmenter::segment("Teresa mira.", 1)
            .beats
            .remove(0);
        let mut spec = ferimenty_scene::fallback_spec(&beat, &StyleConfig::default());
        spec.template = Template::SoloReaction;
        spec.cast = serde_json::from_value(cast).unwrap();
        spec.props = serde_json::from_value(props).unwrap();
        spec.hero = hero.into();
        spec
    }

    fn look_of(name: &str) -> CharacterLook {
        super::super::scene_look::stand_in(name, "p1", &[])
    }

    fn person() -> serde_json::Value {
        json!([{"id":"cuerpo","slot":"center","pose":"neutral","expression":"neutral","scale":1.0}])
    }

    #[test]
    fn who_is_named_has_a_figure_from_the_idea_to_the_last_shot_without_a_model() {
        let shots = ["La niña sostiene una linterna.", "La linterna brilla."];
        let proposal = crate::segmenter::from_shots(shots.map(String::from).to_vec(), &[]);
        let idea = "Un video sobre una niña con una linterna.";
        let named =
            ferimenty_playbook::protagonist::people_named(&[idea, shots[0], shots[1]], &[], &[]);
        assert_eq!(named.len(), 1);
        for beat in &proposal.beats {
            let mut spec = ferimenty_scene::fallback_spec(beat, &StyleConfig::default());
            spec.template = Template::PropFocus;
            spec.cast.clear();
            spec.props =
                serde_json::from_value(json!([{"id":"fe-balloon","slot":"center"}])).unwrap();
            spec.hero = "props.0".into();
            cast_people(&mut spec, &named, true, None, &look_of);
            assert_eq!(spec.cast.len(), 1, "{}", beat.texto_narracion);
            assert_eq!(spec.hero, "props.0");
            assert!(spec.cast[0].look.is_some_and(|l| l.age.is_some()));
            cast_people(&mut spec, &[], false, None, &look_of);
            assert!(spec.cast.is_empty());
        }
    }

    #[test]
    fn a_single_child_holds_the_thing_without_a_model() {
        let proposal =
            crate::segmenter::from_shots(vec!["El niño sostiene la linterna.".into()], &[]);
        let beat = &proposal.beats[0];
        let mut spec = shot(
            person(),
            json!([{"id":"fe-balloon","slot":"below-right"}]),
            "cast.0",
        );
        let second = CastMember {
            id: "defensa".into(),
            ..spec.cast[0].clone()
        };
        spec.cast.push(second);
        let named = ferimenty_playbook::protagonist::people_named(
            &[beat.texto_narracion.as_str()],
            &[],
            &[],
        );
        cast_people(&mut spec, &named, true, None, &look_of);
        hold(&mut spec, &beat.texto_narracion);
        assert_eq!(spec.cast.len(), 1);
        assert_eq!(
            spec.composition.and_then(|c| c.staging),
            Some(Staging::Presenting)
        );
    }

    #[test]
    fn what_takes_part_stays_until_the_voice_takes_it_out() {
        let first = shot(
            person(),
            json!([{"id":"fe-balloon","slot":"below-right","tint":"rojo"}]),
            "cast.0",
        );
        let mut next = shot(json!([]), json!([]), "title");
        apply(
            &mut next,
            &[&first],
            &["Teresa trae un globo."],
            "Espera.",
            (None, None),
            true,
        );
        assert_eq!(next.cast.len(), 1);
        assert_eq!(next.props[0].tint.as_deref(), Some("rojo"));
        let mut after = shot(person(), json!([]), "cast.0");
        apply(
            &mut after,
            &[&first],
            &["El globo desaparece."],
            "Espera.",
            (None, None),
            true,
        );
        assert!(after.props.is_empty());
    }

    #[test]
    fn the_action_of_the_idea_lands_on_the_longest_shot() {
        let mut direction: SceneDirection = serde_json::from_value(json!({
            "action":"x","focal_point":"x","composition":"x",
            "visual_action": {"subject":"globo","verb":"subir","must_show":[],"source":"model"}
        }))
        .unwrap();
        let shots = ["Un globo.", "Todos lo esperan en la plaza."];
        main_action(
            Some(&mut direction),
            "Un globo se cae.",
            shots[1],
            &shots,
            true,
        );
        assert_eq!(
            direction.visual_action.as_ref().unwrap().movement,
            Some(Movement::Caer)
        );
        main_action(
            Some(&mut direction),
            "Un globo se cae.",
            shots[0],
            &shots,
            true,
        );
        assert_eq!(direction.visual_action.unwrap().movement, None);
    }

    #[test]
    fn a_still_shot_keeps_where_the_last_one_ended_and_opens_wide() {
        let props = json!([{"id":"fe-balloon","slot":"center"}]);
        let first = shot(json!([]), props.clone(), "props.0");
        let mut next = shot(json!([]), props, "props.0");
        apply(
            &mut next,
            &[&first],
            &[],
            "Espera.",
            (Some(Movement::Encoger), None),
            true,
        );
        assert_eq!(next.settled, Some(Movement::Encoger));
        next.composition = Some(Composition {
            shot: ShotScale::PrimerPlano,
            anchor: Anchor::Center,
            floor: false,
            staging: None,
            rider_look: None,
            note_number: None,
        });
        frame(&mut next, None, false);
        assert_eq!(next.composition.unwrap().shot, ShotScale::Medio);
    }

    #[test]
    fn a_content_leaves_with_its_container() {
        let mut before = shot(
            json!([]),
            json!([{"id":"fm-canasta","slot":"center"},
                   {"id":"fm-manzana","slot":"above","faces":"inside"}]),
            "props.0",
        );
        before.template = Template::PropFocus;
        let mut spec = before.clone();
        spec.props = serde_json::from_value(json!([{"id":"fm-silla","slot":"center"},
                                                    {"id":"fm-libro","slot":"below-left"}]))
        .unwrap();
        merge(&mut spec, &before, &[]);
        assert_eq!(spec.props.len(), 2, "{:?}", spec.props);
        assert!(spec.props.iter().all(|p| p.id != "fm-manzana"));
    }
}
