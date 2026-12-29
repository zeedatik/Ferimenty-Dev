//! Siluetas reconocibles para motivos que el dibujo libre suele reducir a una primitiva.
use ferimenty_domain::{
    Anchor, Composition, Fragment, PropRef, SceneSpec, ShotScale, StyleConfig, Template,
};
use ferimenty_playbook::brief::fold;
use ferimenty_scene::{DRAWN_PROP_ID, validate_spec};
use serde_json::json;

const OWL: &str = r#"<g stroke="var(--ink)" stroke-width="2" fill="var(--tok-naranja)">
<path d="M40 50Q18 21 2 27L12 44L6 44L23 56L18 58L40 64M60 50Q82 21 98 27L88 44L94 44L77 56L82 58L60 64"/>
<path d="M31 30L42 36H58L69 30L66 54Q62 77 50 79Q38 77 34 54Z" fill="var(--tok-beige)"/>
<circle cx="42" cy="49" r="8" fill="var(--tok-blanco)"/><circle cx="58" cy="49" r="8" fill="var(--tok-blanco)"/>
<circle cx="43" cy="49" r="3" fill="var(--ink)"/><circle cx="57" cy="49" r="3" fill="var(--ink)"/><path d="M46 57H54L50 64Z"/></g>"#;
const SHIP: &str = r#"<g stroke="var(--ink)" stroke-width="2">
<ellipse cx="50" cy="56" rx="45" ry="14" fill="var(--tok-marino)"/>
<path d="M5 54L27 42Q50 35 73 42L95 54Q50 65 5 54Z" fill="var(--tok-gris)"/>
<path d="M26 43C28 12 72 12 74 43Q50 52 26 43Z" fill="var(--tok-turquesa)"/>
<path d="M34 36Q37 27 47 26" fill="none" stroke="var(--tok-blanco)" stroke-width="3"/>
<path d="M24 61L31 62M46 64H54M69 62L76 61" stroke="var(--tok-amarillo)" stroke-width="4"/></g>"#;
const STONE: &str = r#"<circle cx="50" cy="50" r="46" opacity=".22" fill="var(--tok-celeste)"/>
<path d="M17 52L37 23L65 19L84 44L71 73L45 83L22 70Z" fill="var(--tok-azul)" stroke="var(--tok-blanco)" stroke-width="2"/>
<path d="M17 52L37 23L65 19L54 42L45 83Z" fill="var(--tok-celeste)"/>
<path d="M54 42L84 44L71 73L45 83Z" fill="var(--tok-turquesa)"/>
<path d="M37 23L54 42L17 52Z" fill="var(--tok-blanco)"/>"#;
const LIGHT: &str = r#"<g fill="var(--tok-azul)"><circle cx="50" cy="50" r="46" opacity=".16"/><circle cx="50" cy="50" r="31" opacity=".5"/></g>
<circle cx="50" cy="50" r="18" fill="var(--tok-celeste)"/><path d="M50 13L54 46L82 50L54 54L50 87L46 54L18 50L46 46Z" fill="var(--tok-blanco)"/>"#;
const TORCH: &str = r#"<g transform="rotate(35 50 50)" stroke="var(--ink)" stroke-width="2"><rect x="39" y="31" width="22" height="57" rx="5" fill="var(--tok-teal)"/><path d="M39 44L30 30V18H70V30L61 44Z" fill="var(--tok-naranja)"/><ellipse cx="50" cy="18" rx="20" ry="7" fill="var(--tok-amarillo)"/><circle cx="50" cy="54" r="4" fill="var(--tok-amarillo)"/></g>"#;

// El orden decide cuando la frase reúne varios: primero lo que se puede tener en la mano,
// después lo que hace de entorno.
fn motif(text: &str, context: &str) -> Option<&'static str> {
    let words = fold(&text.to_lowercase());
    let has = |word: &str| words.split(|c: char| !c.is_alphabetic()).any(|w| w == word);
    let ship = has("nave") && (context.contains("alien") || has("espacial"));
    if has("piedra") && (words.contains("brill") || words.contains("lumin") || ship) {
        Some(STONE)
    } else if has("linterna") {
        Some(TORCH)
    } else if has("buho") {
        Some(OWL)
    } else if words.contains("luz azul") {
        Some(LIGHT)
    } else if ship {
        Some(SHIP)
    } else {
        None
    }
}

/// Recupera el dibujo de un objeto de la voz. Las figuras del reparto no se tocan.
pub(super) fn apply(
    spec: &mut SceneSpec,
    text: &str,
    context: &str,
    subject: Option<&str>,
    style: &StyleConfig,
    previous: Option<&SceneSpec>,
) -> bool {
    if !ferimenty_scene::composition::is_composable(spec.template)
        || spec.art.is_some()
        || spec
            .composition
            .as_ref()
            .is_some_and(|c| c.staging.is_some())
        || spec.framing.is_some()
    {
        return false;
    }
    let words = fold(&text.to_lowercase());
    let explicit = motif(text, &context.to_lowercase());
    // Si lo nombrado ya tiene dibujo propio, no lo sustituye una silueta.
    let illustrated = |p: &PropRef| {
        ferimenty_playbook::objects::sheet(&p.id)
            .is_some_and(|sheet| ferimenty_playbook::objects::mentions(text, &sheet.es))
    };
    if explicit.is_some() && spec.props.iter().any(illustrated) {
        return false;
    }
    // Una referencia breve con un icono genérico o una forma sin rasgos conserva el objeto.
    let prior = previous
        .and_then(|p| p.fragment.as_ref())
        .map(|f| f.svg.as_str());
    let continuation = words.split_whitespace().count() <= 6
        || words.starts_with("solo ")
        || words.starts_with('¿');
    let previous_motif = prior.and_then(|s| [SHIP, LIGHT, STONE].into_iter().find(|k| *k == s));
    let placeholder = |id: &str| {
        matches!(
            id,
            "interrogacion" | "alerta" | "ventana" | "ic-wall" | "ic-cloud" | DRAWN_PROP_ID
        )
    };
    let primitive = |f: &Fragment| f.svg.matches('<').count() <= 3;
    let generic = spec.props.iter().all(|p| placeholder(&p.id))
        && spec.fragment.as_ref().is_none_or(primitive);
    let inherited = if continuation
        && generic
        && (spec.cast.is_empty() || words.contains('?') || words.starts_with("solo "))
    {
        previous_motif
    } else {
        None
    };
    let mut s = spec.clone();
    let Some(svg) = explicit.or(inherited) else {
        let Some(prev) = previous else { return false };
        let empty_shape = spec.fragment.as_ref().is_some_and(primitive);
        let vague = words.contains("aire")
            || words.starts_with("no queria")
            || words.starts_with("a sus pies");
        if (empty_shape && vague && spec.cast.is_empty() && !prev.cast.is_empty())
            || (!spec.cast.is_empty()
                && spec
                    .props
                    .iter()
                    .all(|p| matches!(p.id.as_str(), "interrogacion" | "ic-backpack"))
                && !words.contains("mochila")
                && !spec.props.is_empty())
        {
            if s.cast.is_empty() {
                s.cast = prev.cast.clone();
            }
            if s.cast.len() != 1 {
                return false;
            }
            s.template = Template::SoloReaction;
            s.cast[0].slot = "center".into();
            s.props.clear();
            s.fragment = None;
            s.resolution = None;
            s.hero = "cast.0".into();
            if let Some(comp) = s.composition.as_mut() {
                comp.anchor = Anchor::Center;
                comp.shot = ShotScale::Medio;
            }
            if validate_spec(&json!(s), style).ok {
                *spec = s;
                return true;
            }
        }
        return false;
    };
    // Un fondo de la frase (la nave, una luz) no reemplaza al objeto que la escena ya muestra.
    let surroundings = svg == SHIP || svg == LIGHT;
    let noun = if svg == SHIP { "nave" } else { "luz" };
    let shows_other = spec.fragment.as_ref().is_some_and(|f| !primitive(f))
        && subject.is_some_and(|name| !fold(&name.to_lowercase()).contains(noun));
    let others: Vec<_> = spec
        .props
        .iter()
        .filter(|p| !placeholder(&p.id))
        .cloned()
        .collect();
    if surroundings && inherited.is_none() && (shows_other || !others.is_empty()) {
        return false;
    }
    let solo = s.cast.is_empty();
    let pair = s.cast.len() > 1;
    if pair && s.template != Template::DuoDialogue {
        return false;
    }
    if !pair {
        s.template = if solo {
            Template::PropFocus
        } else {
            Template::SoloReaction
        };
        if let Some(c) = s.cast.first_mut() {
            c.slot = "center".into();
        }
    }
    s.fragment = Some(Fragment {
        slot: "center".into(),
        viewbox: "0 0 100 100".into(),
        svg: svg.into(),
    });
    let drawn = PropRef {
        id: DRAWN_PROP_ID.into(),
        slot: if solo {
            "center"
        } else if pair {
            "above"
        } else {
            "above-right"
        }
        .into(),
        tint: None,
        count: None,
        size: None,
        faces: None,
    };
    s.props = std::iter::once(drawn)
        .chain(others.into_iter().filter(|p| p.slot != "center").take(2))
        .collect();
    s.hero = if solo || (!pair && (svg == SHIP || svg == OWL)) {
        "props.0"
    } else {
        "cast.0"
    }
    .into();
    if !pair {
        s.composition = Some(Composition {
            shot: ShotScale::Medio,
            anchor: if solo {
                Anchor::Center
            } else if s.hero == "props.0" {
                Anchor::ThirdRight
            } else {
                Anchor::ThirdLeft
            },
            floor: false,
            staging: None,
            rider_look: None,
            note_number: None,
        });
    }
    s.resolution = None;
    let checked = validate_spec(&json!(s), style);
    if !checked.ok {
        return false;
    }
    *spec = s;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferimenty_domain::Aspect;

    fn shot() -> (StyleConfig, SceneSpec) {
        let style = StyleConfig {
            preset: "flat-night".into(),
            aspecto: Aspect::Horizontal,
            ..Default::default()
        };
        let mut shot: SceneSpec = serde_json::from_str(include_str!(
            "../../../../bench/fidelidad/iluminacion/P01.json"
        ))
        .unwrap();
        shot.style_ref = style.preset.clone();
        shot.aspect = style.aspecto;
        shot.bg.token = "bosque".into();
        shot.props.clear();
        shot.framing = None;
        shot.composition = None;
        (style, shot)
    }

    #[test]
    fn a_motif_keeps_the_actors_and_prefers_the_object_at_hand() {
        let (style, mut scene) = shot();
        let cast = scene.cast.clone();
        assert!(apply(
            &mut scene,
            "La piedra quedó junto a la nave espacial.",
            "Un viaje",
            None,
            &style,
            None
        ));
        assert_eq!(scene.fragment.as_ref().unwrap().svg, STONE);
        assert_eq!(scene.cast.len(), cast.len());
        // La nave sola no desplaza un objeto del catálogo que ya se ve.
        let (style, mut scene) = shot();
        scene.props.push(PropRef {
            id: "ic-key".into(),
            slot: "below-right".into(),
            tint: None,
            count: None,
            size: None,
            faces: None,
        });
        assert!(!apply(
            &mut scene,
            "Junto a la nave espacial estaba la llave.",
            "Un viaje",
            None,
            &style,
            None
        ));
        assert_eq!(scene.props[0].id, "ic-key");
    }
}
