//! Composición (contrato v12): colocación por plano (general, medio, primer plano), métricas de
//! jerarquía y vacío, y autoajuste determinista. Todo puro, sin LLM.
//!
//! Cifras duras (HyperFrames, «Composition numbers»): el héroe llena al menos el 40 % del alto útil
//! (o del ancho); un objeto pequeño en un cuadro vacío no es un plano. El «alto útil» es el campo
//! bajo el título hasta el borde inferior del lienzo; lo esencial va dentro de la zona segura y el
//! resto (suelo, sombra, torso, fondo) usa el espacio inferior.

use crate::layout::{self, Item};
use ferimenty_domain::{
    AgeStage, Anchor, Composition, Emotion, Emphasis, EmphasisKind, EntryKind, MotionHints, Phase,
    SceneSpec, ShotScale, Staging, Surface, Template, ValidationIssue, Zoom,
};
use ferimenty_playbook::{AssetCatalog, GroundedPropDef, LayoutDef, StyleTokens, TemplateDef};

/// Cabeza: extensión sobre y bajo el centro del símbolo y semiancho, en tamaños del personaje.
pub const HEAD_UP: f32 = 0.44;
pub const HEAD_DOWN: f32 = 0.41;
pub const HEAD_HW: f32 = 0.46;
/// El héroe debe llenar al menos esta fracción del alto (o del ancho) del campo.
pub const HERO_MIN: f32 = 0.40;
/// Un cuadrante del campo con más de esta fracción vacía es un aviso.
pub const EMPTY_MAX: f32 = 0.62;

/// Plantillas cuya geometría calcula el compilador a partir de `panels` o `figures`.
pub fn is_info(t: Template) -> bool {
    matches!(
        t,
        Template::FlowSteps | Template::DataFigures | Template::CompareSplit
    )
}

/// Plantillas de personajes a las que se aplica la composición por plano.
pub fn is_composable(t: Template) -> bool {
    !is_info(t)
        && !matches!(
            t,
            Template::QuoteCard | Template::TitleInfographic | Template::SceneVector
        )
}

#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub top: f32,
    pub safe_bottom: f32,
    pub left: f32,
    pub right: f32,
}

pub fn title_bottom(
    spec: &SceneSpec,
    lay: &LayoutDef,
    st: &StyleTokens,
    w: f32,
    h: f32,
    vert: bool,
) -> f32 {
    let tl = layout::layout_title(&spec.title.text, w, h, vert, st, &lay.title);
    let mut b = lay.title.y * h + tl.lines.len() as f32 * tl.size_px * st.title.line_h;
    if spec.chip.as_deref().is_some_and(|c| !c.trim().is_empty()) {
        b = b.max(lay.chip_y * h + 0.025 * h);
    }
    b
}

pub fn field(
    spec: &SceneSpec,
    lay: &LayoutDef,
    st: &StyleTokens,
    w: f32,
    h: f32,
    vert: bool,
) -> Field {
    Field {
        top: title_bottom(spec, lay, st, w, h, vert) + 0.012 * h,
        safe_bottom: (if vert {
            st.safe.bottom_v
        } else {
            st.safe.bottom_h
        }) * h,
        left: st.safe.x * w,
        right: (1.0 - st.safe.x) * w,
    }
}

fn hero_index(spec: &SceneSpec) -> (Option<usize>, Option<usize>) {
    match spec.hero.split_once('.') {
        Some(("cast", i)) => (i.parse().ok().filter(|i| *i < spec.cast.len()), None),
        Some(("props", i)) => (None, i.parse().ok().filter(|i| *i < spec.props.len())),
        _ => (None, None),
    }
}

fn shot_size(shot: ShotScale, vert: bool, w: f32, h: f32, fh: f32) -> f32 {
    let (g, m, p) = if vert {
        (0.46, 0.64, 0.92)
    } else {
        (0.32, 0.56, 0.85)
    };
    let k = match shot {
        ShotScale::General => g,
        ShotScale::Medio => m,
        ShotScale::PrimerPlano => p,
    };
    (k * if vert { w } else { h }).min(0.98 * fh / (HEAD_UP + HEAD_DOWN))
}

fn feet_dy(spec: &SceneSpec, i: usize, cat: &AssetCatalog) -> f32 {
    let id = spec.cast[i].body.as_deref().unwrap_or("parado");
    cat.bodies.get(id).map_or(1.23, |b| b.feet)
}

fn side_of(slot: &str) -> Option<f32> {
    if slot.contains("left") || slot == "top" {
        Some(-1.0)
    } else if slot.contains("right") || slot == "bottom" {
        Some(1.0)
    } else {
        None
    }
}

/// Un prop con medidas de catálogo puede compartir el plano de apoyo de una figura.
pub(crate) fn grounded_prop<'a>(
    spec: &SceneSpec,
    catalog: &'a AssetCatalog,
) -> Option<(usize, &'a GroundedPropDef)> {
    if spec.cast.len() != 1
        || spec.composition.is_none()
        || !is_composable(spec.template)
        || (spec.style_ref != "trazo-stickman" && spec.cast[0].body.is_none())
    {
        return None;
    }
    spec.props.iter().enumerate().find_map(|(i, prop)| {
        let hero = spec
            .hero
            .strip_prefix("props.")
            .and_then(|index| index.parse::<usize>().ok());
        if !prop.slot.starts_with("below") && !(prop.slot == "center" && hero == Some(i)) {
            return None;
        }
        catalog.grounded_props.get(&prop.id).map(|def| (i, def))
    })
}

/// El objeto protagonista va en la mano; los demás, abajo a los lados.
pub(crate) fn held_prop(spec: &SceneSpec) -> usize {
    spec.hero
        .strip_prefix("props.")
        .and_then(|i| i.parse::<usize>().ok())
        .filter(|i| *i < spec.props.len())
        .unwrap_or(0)
}

fn held_and_aside(spec: &SceneSpec, f: Field, x: f32, y: f32, size: f32, group: &mut Vec<Item>) {
    if spec.props.is_empty() {
        return;
    }
    let held = held_prop(spec);
    group.push(Item::new(false, held, x, y, 0.32 * size));
    let small = 0.24 * size;
    let sides = [f.right - small * 0.6, f.left + small * 0.6];
    for (i, side) in (0..spec.props.len()).filter(|i| *i != held).zip(sides) {
        group.push(Item::new(
            false,
            i,
            side,
            f.safe_bottom - small * 0.6,
            small,
        ));
    }
}
/// Colocación compuesta de personajes y props. `None` si la spec no pide composición.
pub fn place(
    spec: &SceneSpec,
    lay: &LayoutDef,
    st: &StyleTokens,
    cat: &AssetCatalog,
    w: f32,
    h: f32,
    vert: bool,
) -> Option<Vec<Item>> {
    let comp = spec.composition.as_ref()?;
    if !is_composable(spec.template) {
        return None;
    }
    let f = field(spec, lay, st, w, h, vert);
    let fh = (f.safe_bottom - f.top).max(1.0);
    let base = if vert { w } else { h };
    let width = f.right - f.left;
    if let Some(
        stage @ (Staging::OpenDoor
        | Staging::SitDown
        | Staging::PickUp
        | Staging::ClimbStairs
        | Staging::Hammer),
    ) = comp.staging
        && spec.cast.len() == 1
    {
        // Límites del conjunto en unidades del actor, incluido el último peldaño.
        let (right, top) = match stage {
            Staging::ClimbStairs => (1.57, 0.84),
            Staging::SitDown => (0.53, 0.43),
            Staging::PickUp => (0.76, 0.43),
            _ => (1.11, 0.43),
        };
        let size = (width / (0.53 + right)).min(fh / (1.29 + top));
        let x = (f.left + f.right - (right - 0.53) * size) * 0.5;
        let y = f.safe_bottom - 1.27 * size;
        let mut actor = Item::new(true, 0, x, y, size);
        actor.feet = 1.23 * size;
        actor.up = HEAD_UP * size;
        actor.down = HEAD_DOWN * size;
        actor.hw = HEAD_HW * size;
        let mut group = vec![actor];
        if stage == Staging::PickUp {
            held_and_aside(spec, f, x + 0.55 * size, y + 0.30 * size, size, &mut group);
        }
        return Some(group);
    }
    // Una unidad de dibujo equivale a una centésima del tamaño del actor.
    // La mano circular se centra en la muñeca.
    if matches!(
        st.character_art,
        ferimenty_playbook::CharacterArt::Human | ferimenty_playbook::CharacterArt::Comic
    ) && let Some(
        stage @ (Staging::Facing
        | Staging::Conversation
        | Staging::Embrace
        | Staging::Handoff
        | Staging::Presenting),
    ) = comp.staging
        && matches!(spec.cast.len(), 1 | 2)
    {
        let pair = spec.cast.len() == 2;
        let gap = match stage {
            Staging::Embrace => 0.46,
            Staging::Handoff => 1.19,
            Staging::Presenting if pair => 1.14,
            Staging::Presenting => 0.0,
            _ => 1.02,
        };
        let feet = feet_dy(spec, 0, cat);
        let span = gap + if pair { 0.92 } else { 1.22 };
        let size = (width / span).min(fh / (feet + 0.48));
        let mid = (f.left + f.right) * 0.5;
        let y = f.safe_bottom - (feet + 0.035) * size;
        let x = mid - if pair { gap * 0.5 } else { 0.14 } * size;
        let mut group = Vec::new();
        for i in 0..spec.cast.len() {
            let mut actor = Item::new(true, i, x + i as f32 * gap * size, y, size);
            actor.feet = feet * size;
            actor.up = HEAD_UP * size;
            actor.down = HEAD_DOWN * size;
            actor.hw = HEAD_HW * size;
            group.push(actor);
        }
        if matches!(stage, Staging::Handoff | Staging::Presenting) {
            let (center, level) = if stage == Staging::Handoff {
                (mid, 0.30)
            } else {
                // La figura menor crece desde los pies: su mano queda más abajo y más cerca.
                let short = match spec.cast[0].look.and_then(|l| l.age) {
                    Some(AgeStage::Baby) if !pair => 0.5,
                    Some(AgeStage::Child) if !pair => 0.3,
                    _ => 0.0,
                };
                (
                    x + (0.55 - 0.48 * short) * size,
                    0.30 + (feet - 0.43) * short,
                )
            };
            held_and_aside(spec, f, center, y + level * size, size, &mut group);
        }
        return Some(group);
    }
    match comp.staging {
        Some(Staging::StepsIntoDepth) if spec.cast.len() == 1 => {
            let size = (0.40 * width).min(0.37 * fh);
            let mut figure = Item::new(true, 0, w * 0.29, f.top + 0.76 * fh - size * 1.2, size);
            figure.feet = size * 1.2;
            return Some(vec![figure]);
        }
        Some(Staging::LookingOut) if spec.cast.len() == 1 => {
            let size = (0.53 * width).min(0.45 * fh);
            let feet = size * 1.2;
            let y = (h * 0.60).min(f.safe_bottom - feet - h * 0.024);
            let mut figure = Item::new(true, 0, w * 0.68, y, size);
            figure.feet = feet;
            return Some(vec![figure]);
        }
        Some(Staging::OnSurface { surface }) if spec.props.len() == 1 && spec.cast.is_empty() => {
            let (ratio, height) = if surface == Surface::Roof {
                (0.43, 0.37)
            } else {
                (0.64, 0.62)
            };
            let size = (ratio * base).min(0.88 * width).min(0.75 * fh);
            return Some(vec![Item::new(
                false,
                0,
                w * 0.5,
                f.top + height * fh,
                size,
            )]);
        }
        Some(Staging::Riding)
            if let Some(bike) = spec.props.iter().position(|p| p.id == "ic-bike") =>
        {
            let approaching_barrier =
                spec.cast.is_empty() && spec.props.iter().any(|p| p.id == "ic-barrier-block");
            let bike_w = (0.57 * width).min(0.66 * fh);
            let bike_x = if approaching_barrier {
                f.left + 0.33 * width
            } else {
                f.right - bike_w / 2.0
            };
            let road_y = f.top + fh * 0.90;
            let mut bicycle = Item::new(false, bike, bike_x, road_y - bike_w * 0.416, bike_w);
            bicycle.up = bike_w * 0.416;
            bicycle.down = bicycle.up;
            let mut items = vec![bicycle];
            if !spec.cast.is_empty() {
                let size = (base * 0.43).min(fh * 0.51).min(width * 0.39);
                let feet = feet_dy(spec, 0, cat) * size;
                let mut actor = Item::new(true, 0, f.left + width * 0.22, road_y - feet, size);
                actor.feet = feet;
                items.push(actor);
            }
            if let Some(car) = spec
                .props
                .iter()
                .position(|p| matches!(p.id.as_str(), "ic-car" | "ic-barrier-block"))
            {
                let size = ((if approaching_barrier { 0.34 } else { 0.42 }) * width).min(0.50 * fh);
                let back_lane = (f.top + 0.43 * fh)
                    .min(bicycle.cy - bicycle.up - size * 0.21 - 0.035 * fh)
                    .max(f.top + size * 0.22);
                let along_road = if approaching_barrier { 0.80 } else { 0.66 };
                let mut distant =
                    Item::new(false, car, f.left + width * along_road, back_lane, size);
                distant.up = size * 0.21;
                distant.down = distant.up;
                items.push(distant);
            }
            return Some(items);
        }
        Some(Staging::Parked)
            if let Some(bike) = spec.props.iter().position(|p| p.id == "ic-bike") =>
        {
            let door = spec
                .props
                .iter()
                .position(|p| matches!(p.id.as_str(), "puerta" | "ic-door"));
            let ground = f.top + 0.88 * fh;
            let bike_w = (width * if door.is_some() { 0.56 } else { 0.72 }).min(fh * 0.88);
            let bike_h = bike_w / 1.78;
            let bike_x = if door.is_some() {
                f.left + bike_w * 0.55
            } else {
                w * 0.5
            };
            let mut cycle = Item::new(false, bike, bike_x, ground - bike_h * 0.5, bike_w);
            cycle.up = bike_h * 0.5;
            cycle.down = cycle.up;
            let mut items = vec![cycle];
            if let Some(door) = door {
                let height = (bike_h * 1.9).min(fh * 0.78);
                let size = (height * 0.48).min(width * 0.30);
                let mut panel = Item::new(
                    false,
                    door,
                    f.right - size * 0.58,
                    ground - height * 0.5,
                    size,
                );
                panel.up = height * 0.5;
                panel.down = panel.up;
                items.push(panel);
            }
            return Some(items);
        }
        _ => {}
    }
    let n = spec.cast.len();
    // Compañero pequeño de cuerpo entero. Ambos comparten suelo y conservan separación incluso en vertical.
    if n == 1
        && spec.props.len() == 1
        && comp.staging.is_none()
        && spec
            .fragment
            .as_ref()
            .is_some_and(|f| f.svg.starts_with(r#"<g id="small-actor""#))
    {
        let feet = feet_dy(spec, 0, cat);
        let size = (fh / (feet + 0.51)).min(width / 2.36);
        let ground = f.safe_bottom - 0.03 * size;
        let mut actor = Item::new(true, 0, f.left + width * 0.28, ground - feet * size, size);
        actor.up = HEAD_UP * size;
        actor.down = HEAD_DOWN * size;
        actor.hw = HEAD_HW * size;
        actor.feet = feet * size;
        let companion = (size * 1.04).min(width * 0.44);
        return Some(vec![
            actor,
            Item::new(
                false,
                0,
                f.left + width * 0.72,
                ground - companion * 0.51,
                companion,
            ),
        ]);
    }
    let (hero_cast, hero_prop) = hero_index(spec);
    if n == 0
        && spec.template == Template::PropFocus
        && spec.props.len() > 1
        && let Some(primary) = hero_prop
    {
        let order = std::iter::once(primary).chain((0..spec.props.len()).filter(|i| *i != primary));
        let count = spec.props.len();
        return Some(
            order
                .enumerate()
                .map(|(position, index)| {
                    let (x, y, size) = if vert && count == 3 && position == 2 {
                        (0.50, 0.26, (0.26 * width).min(0.26 * fh))
                    } else if vert {
                        let size = (if position == 0 { 0.45 } else { 0.38 } * width).min(0.43 * fh);
                        (
                            if position == 0 { 0.25 } else { 0.75 },
                            if count == 3 { 0.66 } else { 0.52 },
                            size,
                        )
                    } else {
                        let lane = width / count as f32;
                        (
                            (position as f32 + 0.5) / count as f32,
                            0.52,
                            (lane * if position == 0 { 0.88 } else { 0.75 }).min(0.76 * fh),
                        )
                    };
                    Item::new(false, index, f.left + x * width, f.top + y * fh, size)
                })
                .collect(),
        );
    }
    let hero = hero_cast.unwrap_or(0);
    let prop_hero = hero_prop.is_some() && hero_cast.is_none();
    let mut items: Vec<Item> = Vec::new();
    let mut sizes = vec![0.0_f32; n];
    let grounded = grounded_prop(spec, cat);
    let head_top = if spec.style_ref == "trazo-stickman" {
        0.24
    } else {
        HEAD_UP
    };
    // En un retrato el torso puede salir por abajo. Reservamos el contorno
    // de la cabeza, incluida la coleta, y margen para el acercamiento final.
    if n == 1
        && hero_cast == Some(0)
        && spec.props.is_empty()
        && comp.staging.is_none()
        && comp.shot == ShotScale::PrimerPlano
        && spec.camera.anchor == ferimenty_domain::CameraAnchor::Focus
        && matches!(spec.style_ref.as_str(), "simple-eficaz" | "comic-warm")
        && matches!(
            spec.cast[0].pose.as_str(),
            "front" | "neutral" | "parado" | "side" | "slump" | "peek" | "levanta-mano"
        )
    {
        let zoom = layout::max_zoom(spec.camera.movement, spec.camera.amount);
        let hw = if spec.cast[0]
            .look
            .as_ref()
            .is_some_and(|l| l.hair == ferimenty_domain::HairShape::Tied)
        {
            0.36
        } else {
            0.31
        };
        let size = (1.42 * base)
            .min(width * 0.94 / (2. * hw * zoom))
            .min(fh * 0.96 / (0.69 * zoom));
        let radius = hw * size * zoom;
        let x = match comp.anchor {
            Anchor::ThirdLeft => w / 3.,
            Anchor::ThirdRight => 2. * w / 3.,
            _ => w / 2.,
        }
        .clamp(f.left + radius, f.right - radius);
        let y = f.top + 0.36 * size * zoom;
        let mut actor = Item::new(true, 0, x, y, size);
        actor.up = 0.35 * size;
        actor.down = 0.33 * size;
        actor.hw = hw * size;
        actor.feet = feet_dy(spec, 0, cat) * size;
        return Some(vec![actor]);
    }
    let mut s0 = shot_size(comp.shot, vert, w, h, fh);
    if n == 1
        && comp.shot == ShotScale::General
        && spec.camera.anchor == ferimenty_domain::CameraAnchor::Focus
        && spec.props.is_empty()
    {
        // Un encuadre cuadrado puede ser demasiado bajo para la escala vertical.
        let zoom = layout::max_zoom(spec.camera.movement, spec.camera.amount);
        let available = f.safe_bottom - 0.015 * h - f.top.max(st.safe.top * h);
        s0 = s0.min(available.max(1.) / ((feet_dy(spec, 0, cat) + head_top) * zoom));
    }
    if let Some((_, def)) = grounded {
        let figure_height = feet_dy(spec, 0, cat) + head_top;
        let object_width = def.height_in_people * def.width_over_height;
        s0 = s0
            .min(0.67 * (f.right - f.left) / (figure_height * object_width))
            .min((fh - 0.015 * h).max(1.0) / (figure_height * def.height_in_people.max(1.0)));
    }
    if n > 0 {
        let hs = spec.cast[hero].scale.max(0.1);
        for (i, c) in spec.cast.iter().enumerate() {
            sizes[i] = if prop_hero && grounded.is_none() {
                0.30 * base
            } else if i == hero {
                s0
            } else {
                s0 * (c.scale / hs).clamp(0.55, 1.0) * if spec.peers { 1.0 } else { 0.8 }
            };
        }
    }
    // centros horizontales
    let hero_side = {
        let slot_side = spec.cast.get(hero).and_then(|c| side_of(&c.slot));
        match comp.anchor {
            Anchor::ThirdLeft => -1.0,
            Anchor::ThirdRight => 1.0,
            _ => slot_side.unwrap_or(-1.0),
        }
    };
    let mut cx = vec![0.5 * w; n];
    if prop_hero {
        if !(vert && n == 1 && grounded.is_none()) {
            for (k, i) in (0..n).enumerate() {
                let side = if k % 2 == 0 { -1.0 } else { 1.0 };
                cx[i] = 0.5 * w + side * 0.30 * w;
            }
        }
    } else if n == 1 {
        cx[0] = match comp.anchor {
            Anchor::ThirdLeft => w / 3.0,
            Anchor::ThirdRight => 2.0 * w / 3.0,
            _ => 0.5 * w,
        };
    } else if n == 2 {
        let o = 1 - hero;
        let hx = 0.5 * w + hero_side * 0.16 * w;
        cx[hero] = hx;
        let gap = HEAD_HW * (sizes[hero] + sizes[o]) - 0.05 * w;
        cx[o] = hx - hero_side * gap;
    } else if n >= 3 {
        let others: Vec<usize> = (0..n).filter(|i| *i != hero).collect();
        cx[hero] = 0.5 * w;
        for (k, &i) in others.iter().enumerate() {
            let side = if k == 0 { -1.0 } else { 1.0 };
            cx[i] = 0.5 * w + side * (HEAD_HW * (sizes[hero] + sizes[i]) - 0.04 * w);
        }
    }
    let object_on_left =
        grounded.is_some_and(|(i, _)| side_of(&spec.props[i].slot).unwrap_or(-1.0) < 0.0);
    if grounded.is_some() {
        cx[0] = if object_on_left {
            f.right - HEAD_HW * sizes[0]
        } else {
            f.left + HEAD_HW * sizes[0]
        };
    }
    // ajuste de ancho del grupo
    if n >= 2 {
        let lo = (0..n)
            .map(|i| cx[i] - HEAD_HW * sizes[i])
            .fold(f32::MAX, f32::min);
        let hi = (0..n)
            .map(|i| cx[i] + HEAD_HW * sizes[i])
            .fold(f32::MIN, f32::max);
        let avail = f.right - f.left;
        if hi - lo > avail {
            let k = avail / (hi - lo);
            for i in 0..n {
                sizes[i] *= k;
                cx[i] = 0.5 * w + (cx[i] - 0.5 * w) * k;
            }
        }
        let lo = (0..n)
            .map(|i| cx[i] - HEAD_HW * sizes[i])
            .fold(f32::MAX, f32::min);
        let hi = (0..n)
            .map(|i| cx[i] + HEAD_HW * sizes[i])
            .fold(f32::MIN, f32::max);
        let shift = if lo < f.left {
            f.left - lo
        } else if hi > f.right {
            f.right - hi
        } else {
            0.0
        };
        for c in &mut cx {
            *c += shift;
        }
    }
    for i in 0..n {
        cx[i] = cx[i].clamp(f.left + HEAD_HW * sizes[i], f.right - HEAD_HW * sizes[i]);
    }
    // centros verticales
    let low = if comp.anchor == Anchor::CenterLow {
        0.035 * h
    } else {
        0.0
    };
    let mut cy = vec![0.0_f32; n];
    let head_cy = |s: f32| (f.top + (HEAD_UP + 0.01) * s + low).min(f.safe_bottom - HEAD_DOWN * s);
    if prop_hero || grounded.is_some() {
        let yf = f.safe_bottom - 0.015 * h;
        for i in 0..n {
            cy[i] = yf - feet_dy(spec, i, cat) * sizes[i];
        }
    } else if n > 0 {
        match comp.shot {
            ShotScale::General => {
                for i in 0..n {
                    let yf = f.safe_bottom - 0.015 * h - if i == hero { 0.0 } else { 0.012 * h };
                    cy[i] = yf - feet_dy(spec, i, cat) * sizes[i];
                }
            }
            _ => {
                cy[hero] = head_cy(sizes[hero]);
                let yf = cy[hero] + feet_dy(spec, hero, cat) * sizes[hero];
                for i in (0..n).filter(|i| *i != hero) {
                    cy[i] = (yf - 0.01 * h - feet_dy(spec, i, cat) * sizes[i])
                        .min(f.safe_bottom - HEAD_DOWN * sizes[i])
                        .max(f.top + HEAD_UP * sizes[i]);
                }
            }
        }
    }
    for i in 0..n {
        let mut it = Item::new(true, i, cx[i], cy[i], sizes[i]);
        it.up = HEAD_UP * sizes[i];
        it.down = HEAD_DOWN * sizes[i];
        it.hw = HEAD_HW * sizes[i];
        it.feet = feet_dy(spec, i, cat) * sizes[i];
        items.push(it);
    }
    if comp.staging == Some(Staging::Presenting)
        && let Some(actor) = items.first()
        && spec.props.len() == 1
    {
        let size = actor.size * 0.26;
        let hand_x = actor.cx + 0.44 * actor.size;
        let x = hand_x.clamp(f.left + size * 0.5, f.right - size * 0.5);
        let y = actor.cy + 0.22 * actor.size;
        items.push(Item::new(false, 0, x, y, size));
        return Some(items);
    }
    // En vertical, el objeto protagonista y el reparto tienen franjas distintas.
    if vert
        && n > 0
        && grounded.is_none()
        && let Some(index) = hero_prop
    {
        let actor_top = items
            .iter()
            .map(|actor| actor.cy - actor.up)
            .fold(f.safe_bottom, f32::min);
        let band = actor_top - f.top - 0.03 * base;
        if band >= 0.16 * base {
            let width = f.right - f.left;
            let supports = spec.props.len() - 1;
            let k = match comp.shot {
                ShotScale::General => 0.50,
                ShotScale::Medio => 0.70,
                ShotScale::PrimerPlano => 0.90,
            };
            let size = (k * base)
                .min(band)
                .min(width * if supports > 0 { 0.74 } else { 1.0 });
            let lane = (width - size) / if supports == 1 { 1.0 } else { 2.0 };
            let center = f.left + lane + size / 2.0;
            let y = f.top + band / 2.0;
            items.push(Item::new(false, index, center, y, size));
            let secondary = (0.8 * lane).min(if supports == 1 { 0.22 } else { 0.16 } * base);
            for (order, (i, _)) in spec
                .props
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != index)
                .enumerate()
            {
                let x = if order == 0 {
                    f.left + lane / 2.0
                } else {
                    f.right - lane / 2.0
                };
                items.push(Item::new(false, i, x, y, secondary));
            }
            return Some(items);
        }
    }
    // props
    let hero_side_x = if n > 0 { cx[hero] } else { 0.5 * w };
    let yfeet = items
        .iter()
        .map(|it| it.cy + it.feet)
        .fold(f.safe_bottom - 0.015 * h, f32::max)
        .min(f.safe_bottom);
    let mut used: Vec<(f32, f32)> = Vec::new();
    for (i, p) in spec.props.iter().enumerate() {
        if let Some((index, def)) = grounded
            && index == i
        {
            let actor = items[0];
            let half_actor = if spec.style_ref == "trazo-stickman" {
                0.34
            } else {
                HEAD_HW
            };
            let gap = half_actor * actor.size + 0.02 * base;
            let (left, right) = if object_on_left {
                (f.left, actor.cx - gap)
            } else {
                (actor.cx + gap, f.right)
            };
            let proportional_height = (actor.feet + head_top * actor.size) * def.height_in_people;
            let width = (proportional_height * def.width_over_height).min(right - left);
            let half_h = width / def.width_over_height / 2.0;
            let px = if object_on_left {
                right - width / 2.0
            } else {
                left + width / 2.0
            };
            let py = (actor.cy + actor.feet - half_h).max(f.top + half_h);
            let mut item = Item::new(false, i, px, py, width);
            item.up = half_h;
            item.down = half_h;
            used.push((px, py));
            items.push(item);
            continue;
        }
        // Los apoyos informativos van sobre la viñeta cuando dos elementos ocupan el suelo.
        if let Some((ground_index, def)) = grounded {
            let actor = items[0];
            let actor_top = actor.cy - head_top * actor.size;
            let object_top =
                actor.cy + actor.feet - (actor.feet + head_top * actor.size) * def.height_in_people;
            let band = (actor_top.min(object_top) - f.top).max(0.0);
            if band >= 0.10 * base {
                let size = (0.16 * base).min(0.80 * band);
                let support_index = i - usize::from(i > ground_index);
                let px = if support_index == 0 {
                    f.left + size * 0.60
                } else {
                    f.right - size * 0.60
                };
                let py = f.top + band * 0.5;
                items.push(Item::new(false, i, px, py, size));
                continue;
            }
        }
        if Some(i) == hero_prop && prop_hero {
            let k = match comp.shot {
                ShotScale::General => 0.50,
                ShotScale::Medio => 0.70,
                ShotScale::PrimerPlano => 0.90,
            };
            let size = (k * base).min(0.98 * fh).min(f.right - f.left);
            let cxp = match comp.anchor {
                Anchor::ThirdLeft => (w / 3.0).max(f.left + size / 2.0),
                Anchor::ThirdRight => (2.0 * w / 3.0).min(f.right - size / 2.0),
                _ => 0.5 * w,
            };
            let cyp = (f.top + 0.46 * fh).clamp(f.top + size / 2.0, f.safe_bottom - size / 2.0);
            items.push(Item::new(false, i, cxp, cyp, size));
            continue;
        }
        let side = side_of(&p.slot).unwrap_or(if hero_side_x < 0.5 * w { 1.0 } else { -1.0 });
        let upper = !p.slot.starts_with("below");
        let mut size = 0.27 * base;
        let mut px = if side < 0.0 {
            f.left + size * 0.55
        } else {
            f.right - size * 0.55
        };
        let mut py = if upper {
            f.top + 0.16 * fh + size / 2.0
        } else {
            (yfeet - size * 0.55).min(f.safe_bottom - size / 2.0)
        };
        for _ in 0..4 {
            let hit = items.iter().filter(|it| it.is_cast).any(|c| {
                let (dx, dy) = (
                    (px - c.cx).abs() - size / 2.0,
                    (py - c.cy).abs() - size / 2.0,
                );
                dx < c.hw * 0.92 && dy < c.up.max(c.down) * 0.92
            });
            if !hit {
                break;
            }
            size *= 0.88;
            px = if side < 0.0 {
                f.left + size * 0.55
            } else {
                f.right - size * 0.55
            };
        }
        if let Some(&(ux, uy)) = used
            .iter()
            .find(|(ux, uy)| (ux - px).abs() < size && (uy - py).abs() < size)
        {
            let _ = ux;
            py = if upper {
                uy + size * 0.95
            } else {
                uy - size * 0.95
            };
        }
        py = py.clamp(f.top + size / 2.0, f.safe_bottom - size / 2.0);
        used.push((px, py));
        items.push(Item::new(false, i, px, py, size));
    }
    Some(items)
}

/// Colocación de la escena: la compuesta si la spec la pide, si no la fija de la plantilla.
pub fn place_all(
    spec: &SceneSpec,
    tpl: &TemplateDef,
    st: &StyleTokens,
    cat: &AssetCatalog,
    w: f32,
    h: f32,
    vert: bool,
) -> Vec<Item> {
    let lay = if vert { &tpl.v } else { &tpl.h };
    match spec.template {
        Template::CompareSplit => crate::info::items(spec, st, w, h, vert),
        Template::FlowSteps | Template::DataFigures => Vec::new(),
        _ => {
            let mut items = place(spec, lay, st, cat, w, h, vert)
                .unwrap_or_else(|| layout::place(spec, lay, w, h, vert));
            crate::object_art::arrange(spec, &mut items, field(spec, lay, st, w, h, vert), w, h);
            items
        }
    }
}

// ------------------------------------------------------------------ métricas

#[derive(Clone, Copy, Debug)]
struct Rect {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Metrics {
    pub shot: Option<ShotScale>,
    /// Altura visible del héroe sobre el alto del campo (bajo el título hasta el borde inferior).
    pub hero_h_pct: f32,
    pub hero_w_pct: f32,
    pub hero_area_pct: f32,
    /// Vacío de cada cuadrante del campo (arriba izq., arriba der., abajo izq., abajo der.), en [0, 1].
    pub empty_pct: [f32; 4],
    pub max_empty_pct: f32,
}

fn rects_of(spec: &SceneSpec, it: &Item, cat: &AssetCatalog) -> Vec<Rect> {
    if !it.is_cast {
        let hs = it.size * 0.42;
        return vec![Rect {
            x0: it.cx - hs,
            y0: it.cy - hs,
            x1: it.cx + hs,
            y1: it.cy + hs,
        }];
    }
    let s = it.size;
    let mut v = vec![Rect {
        x0: it.cx - HEAD_HW * s,
        y0: it.cy - HEAD_UP * s,
        x1: it.cx + HEAD_HW * s,
        y1: it.cy + HEAD_DOWN * s,
    }];
    let has_body = spec.composition.is_some() || spec.cast[it.idx].body.is_some();
    if has_body && it.feet > 0.0 {
        v.push(Rect {
            x0: it.cx - 0.27 * s,
            y0: it.cy + 0.34 * s,
            x1: it.cx + 0.27 * s,
            y1: it.cy + 0.96 * s,
        });
        v.push(Rect {
            x0: it.cx - 0.34 * s,
            y0: it.cy + 0.96 * s,
            x1: it.cx + 0.34 * s,
            y1: it.cy + it.feet,
        });
    }
    let _ = cat;
    v
}

/// Mide la jerarquía y el vacío de la spec ya colocada (aproximación por cajas, no por píxeles).
pub fn analyze(spec: &SceneSpec, st: &StyleTokens, cat: &AssetCatalog, w: f32, h: f32) -> Metrics {
    let vert = layout::is_vertical(spec.aspect);
    let tpl = cat.template(spec.template);
    let lay = if vert { &tpl.v } else { &tpl.h };
    let f = field(spec, lay, st, w, h, vert);
    let (fy0, fy1) = (f.top, h);
    let fhh = (fy1 - fy0).max(1.0);
    let mut rects: Vec<Rect> = Vec::new();
    let mut hero_rects: Vec<Rect> = Vec::new();
    if is_info(spec.template) {
        let g = crate::info::geometry(spec, st, w, h, vert);
        rects.extend(g.rects.iter().map(|r| Rect {
            x0: r[0],
            y0: r[1],
            x1: r[2],
            y1: r[3],
        }));
        // la última caja es la franja inferior: ocupa el espacio pero no es el héroe
        hero_rects = rects[..rects.len().saturating_sub(1)].to_vec();
    } else {
        let items = place_all(spec, tpl, st, cat, w, h, vert);
        let (hc, hp) = hero_index(spec);
        for it in &items {
            let rs = rects_of(spec, it, cat);
            let is_hero = if it.is_cast {
                Some(it.idx) == hc || (hc.is_none() && hp.is_none() && it.idx == 0)
            } else {
                Some(it.idx) == hp && hc.is_none()
            };
            if is_hero {
                hero_rects.extend(rs.iter().copied());
            }
            rects.extend(rs);
        }
    }
    let comp = spec.composition.as_ref();
    let floor_y = comp.filter(|c| c.floor).map(|_| {
        let feet = if is_info(spec.template) {
            h
        } else {
            place_all(spec, tpl, st, cat, w, h, vert)
                .iter()
                .filter(|i| i.is_cast && i.feet > 0.0)
                .map(|i| i.cy + i.feet)
                .fold(f.safe_bottom, f32::max)
        };
        feet.min(h)
    });
    let union = |rs: &[Rect]| {
        if rs.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let x0 = rs.iter().map(|r| r.x0).fold(f32::MAX, f32::min).max(0.0);
        let x1 = rs.iter().map(|r| r.x1).fold(f32::MIN, f32::max).min(w);
        let y0 = rs.iter().map(|r| r.y0).fold(f32::MAX, f32::min).max(fy0);
        let y1 = rs.iter().map(|r| r.y1).fold(f32::MIN, f32::max).min(h);
        ((y1 - y0).max(0.0), (x1 - x0).max(0.0), 0.0)
    };
    let (hh, hw, _) = union(&hero_rects);
    let hero_area = hero_rects
        .iter()
        .map(|r| {
            let (x0, x1) = (r.x0.max(0.0), r.x1.min(w));
            let (y0, y1) = (r.y0.max(fy0), r.y1.min(h));
            (x1 - x0).max(0.0) * (y1 - y0).max(0.0)
        })
        .sum::<f32>();
    // rejilla 20x20 del campo
    const N: usize = 20;
    let mut cell = [[0.0_f32; N]; N];
    for (ry, row) in cell.iter_mut().enumerate() {
        for (rx, c) in row.iter_mut().enumerate() {
            let (cx0, cx1) = (w * rx as f32 / N as f32, w * (rx + 1) as f32 / N as f32);
            let (cy0, cy1) = (
                fy0 + fhh * ry as f32 / N as f32,
                fy0 + fhh * (ry + 1) as f32 / N as f32,
            );
            let area = (cx1 - cx0) * (cy1 - cy0);
            let mut cov = 0.0_f32;
            for r in &rects {
                let ox = (r.x1.min(cx1) - r.x0.max(cx0)).max(0.0);
                let oy = (r.y1.min(cy1) - r.y0.max(cy0)).max(0.0);
                cov += ox * oy / area;
            }
            let mut v = cov.min(1.0);
            if spec.bg.scene.is_some() {
                v = v.max(0.5);
            }
            if let Some(fy) = floor_y
                && cy1 > fy
            {
                v = v.max(0.75);
            }
            *c = v;
        }
    }
    let mut q = [0.0_f32; 4];
    for (ry, row) in cell.iter().enumerate() {
        for (rx, c) in row.iter().enumerate() {
            q[(ry / (N / 2)) * 2 + rx / (N / 2)] += c / (N * N / 4) as f32;
        }
    }
    let empty = [1.0 - q[0], 1.0 - q[1], 1.0 - q[2], 1.0 - q[3]];
    Metrics {
        shot: comp.map(|c| c.shot),
        hero_h_pct: hh / fhh,
        hero_w_pct: hw / w,
        hero_area_pct: hero_area / (fhh * w),
        empty_pct: empty,
        max_empty_pct: empty.iter().copied().fold(0.0, f32::max),
    }
}

fn warn(code: &str, path: &str, message: String, hint: &str) -> ValidationIssue {
    crate::validate::issue(code, path, message, hint, None)
}

/// Avisos de composición de una escena (y de variedad respecto de la anterior).
pub fn check(
    spec: &SceneSpec,
    previous: Option<&SceneSpec>,
    st: &StyleTokens,
    cat: &AssetCatalog,
    w: f32,
    h: f32,
) -> (Metrics, Vec<ValidationIssue>) {
    let m = analyze(spec, st, cat, w, h);
    let mut out = Vec::new();
    let hero_is_title = spec.hero == "title";
    if !hero_is_title && m.hero_h_pct < HERO_MIN && m.hero_w_pct < HERO_MIN {
        out.push(warn(
            "hero_too_small",
            "/hero",
            format!(
                "el héroe ocupa {:.0} % del alto y {:.0} % del ancho (mínimo {:.0} %)",
                m.hero_h_pct * 100.0,
                m.hero_w_pct * 100.0,
                HERO_MIN * 100.0
            ),
            "plano medio o primer plano, o un personaje más grande",
        ));
    }
    if m.max_empty_pct > EMPTY_MAX {
        let names = [
            "arriba a la izquierda",
            "arriba a la derecha",
            "abajo a la izquierda",
            "abajo a la derecha",
        ];
        let (i, _) = m
            .empty_pct
            .iter()
            .enumerate()
            .fold((0, 0.0_f32), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
        out.push(warn(
            "empty_quadrant",
            "/composition",
            format!(
                "el cuadrante {} está vacío en un {:.0} % (máximo {:.0} %)",
                names[i],
                m.max_empty_pct * 100.0,
                EMPTY_MAX * 100.0
            ),
            "suelo, fondo, un segundo personaje o un prop grande",
        ));
    }
    if let (Some(p), Some(c)) = (
        previous.and_then(|p| p.composition.as_ref()),
        spec.composition.as_ref(),
    ) && p.shot == c.shot
        && p.anchor == c.anchor
    {
        out.push(warn(
            "composition_repeats",
            "/composition",
            "mismo plano y anclaje que la escena anterior".into(),
            "cambia el plano (general, medio, primer plano) o el lado del héroe",
        ));
    }
    (m, out)
}

// ------------------------------------------------------------------ autoajuste

pub struct ComposeContext<'a> {
    pub shot_hint: Option<ShotScale>,
    pub previous: Option<&'a SceneSpec>,
    pub emotion: Option<Emotion>,
    pub narration: &'a str,
    pub form: Option<&'a str>,
    pub data_point: Option<&'a str>,
}

fn fold_text(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

/// Cuerpo entero que corresponde a una pose.
pub fn body_for_pose(pose: &str) -> &'static str {
    match pose {
        "guardia" => "guardia",
        "marcha" | "corre" | "entrando" => "zancada",
        "cubre-oidos" | "slump" => "agachado",
        _ => "parado",
    }
}

/// Expresión que pide la emoción del beat y la narración; `None` si no hay razón para cambiarla.
pub fn expression_for(emotion: Option<Emotion>, narration: &str) -> Option<&'static str> {
    let t = fold_text(narration);
    let has = |ks: &[&str]| ks.iter().any(|k| t.contains(k));
    if has(&["respiro aliviad", "se sintio aliviad", "suspiro de alivio"]) {
        Some("relieved")
    } else if has(&[
        "miedo", "panico", "terror", "asust", "susto", "huye", "se tapa",
    ]) {
        Some("scared")
    } else if has(&[
        "combat", "pele", "enfrent", "decid", "defiend", "protege", "luch", "casco",
    ]) {
        Some("determined")
    } else if has(&[
        "?", "duda", "quiza", "tal vez", "ignora", "no sabe", "pregunt",
    ]) {
        Some("doubt")
    } else if has(&[
        "alegr", "feliz", "logr", "exito", "celebr", "gana", "sonri", "aprender",
    ]) {
        Some("joy")
    } else if has(&[
        "descubre",
        "revela",
        "sorpresa",
        "de pronto",
        "aparece",
        "inesperad",
    ]) {
        Some("surprised")
    } else {
        match emotion {
            Some(Emotion::Tension) => Some("worried"),
            Some(Emotion::Humor) => Some("joy"),
            Some(Emotion::Revelation) => Some("surprised"),
            _ => None,
        }
    }
}

fn shot_from_hint(h: ShotScale) -> ShotScale {
    h
}

/// Parámetros de micro-movimiento (solo datos; los consumen el render animado y FFmpeg).
pub fn motion_for(spec: &SceneSpec, emotion: Option<Emotion>) -> MotionHints {
    let shot = spec.composition.as_ref().map(|c| c.shot);
    let entry = if is_info(spec.template) {
        EntryKind::SlideUp
    } else {
        match (shot, spec.phase) {
            (_, Phase::Cierre) => EntryKind::Fade,
            (Some(ShotScale::PrimerPlano), _) => EntryKind::Pop,
            (Some(ShotScale::General), _) => EntryKind::Fade,
            (_, Phase::Peligro) => EntryKind::SlideLeft,
            _ => EntryKind::SlideUp,
        }
    };
    let kind = match emotion {
        Some(Emotion::Tension) => EmphasisKind::Shake,
        Some(Emotion::Revelation) => EmphasisKind::Pop,
        Some(Emotion::Humor) => EmphasisKind::Pulse,
        _ => EmphasisKind::None,
    };
    let zoom = match shot {
        Some(ShotScale::General) => Some((1.0, 1.05)),
        Some(_) => Some((1.0, 1.08)),
        None => None,
    };
    MotionHints {
        entry,
        entry_ms: 450,
        stagger_ms: 150,
        secondary_scale: 0.6,
        emphasis: (kind != EmphasisKind::None).then(|| Emphasis {
            target: "hero".into(),
            kind,
            at: 0.6,
        }),
        zoom: zoom.map(|(from, to)| Zoom {
            from,
            to,
            target: "hero".into(),
        }),
    }
}

// ------------------------------------------------------------------ plantillas de información

pub struct InfoContext<'a> {
    pub form: Option<&'a str>,
    pub narration: &'a str,
    pub data_point: Option<&'a str>,
}

/// «N de cada M» en un texto: devuelve (N, M).
pub fn parse_n_of_m(text: &str) -> Option<(u8, u8)> {
    let t = fold_text(text);
    let i = t.find(" de cada ")?;
    let n: String = t[..i]
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let m: String = t[i + 9..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let (n, m) = (n.parse::<u8>().ok()?, m.parse::<u8>().ok()?);
    ((2..=12).contains(&m) && n <= m).then_some((n, m))
}

const ORDINALS: &[&str] = &[
    "por ultimo",
    "primero",
    "despues",
    "luego",
    "finalmente",
    "segundo",
    "tercero",
    "ultimo",
];

/// Pasos en orden de una narración («Primero…, después… y por último…»), como paneles.
pub fn parse_steps(text: &str) -> Vec<ferimenty_domain::Panel> {
    let t = fold_text(text);
    let chars: Vec<char> = text.chars().collect();
    let tf: Vec<char> = t.chars().collect();
    let mut marks: Vec<(usize, usize)> = Vec::new();
    for m in ORDINALS {
        let mc: Vec<char> = m.chars().collect();
        let mut i = 0;
        while i + mc.len() <= tf.len() {
            if tf[i..i + mc.len()] == mc[..]
                && !marks.iter().any(|(s, e)| i >= *s && i < *e)
                && (i == 0 || !tf[i - 1].is_alphanumeric())
            {
                marks.push((i, i + mc.len()));
                i += mc.len();
            } else {
                i += 1;
            }
        }
    }
    marks.sort_unstable();
    if marks.len() < 2 {
        return Vec::new();
    }
    let cat = AssetCatalog::embedded();
    let mut out = Vec::new();
    for (k, (_, end)) in marks.iter().enumerate() {
        let stop = marks.get(k + 1).map_or(chars.len(), |m| m.0);
        let clause: String = chars[*end..stop].iter().collect();
        let words: Vec<&str> = clause
            .split(|c: char| !(c.is_alphanumeric() || c == '\''))
            .filter(|w| !w.is_empty())
            .collect();
        let mut words: Vec<&str> = match words.first() {
            Some(&"y") | Some(&"e") | Some(&"que") => words[1..].to_vec(),
            _ => words,
        };
        while words
            .last()
            .is_some_and(|w| matches!(*w, "y" | "e" | "o" | "u"))
        {
            words.pop();
        }
        if words.is_empty() {
            continue;
        }
        let mut label = String::new();
        for w in words.iter().take(4) {
            let next = if label.is_empty() {
                (*w).to_string()
            } else {
                format!("{label} {w}")
            };
            if next.chars().count() > 28 {
                break;
            }
            label = next;
        }
        let f = fold_text(&clause);
        let by_verb = [
            (&["detect", "revis", "busc", "observ"][..], "lupa"),
            (&["avis", "alert", "llam", "suena"][..], "campana"),
            (&["cierr", "abr", "entra", "sale"][..], "puerta"),
            (&["compart", "envi"][..], "compartir"),
            (&["espera", "tiempo", "minut"][..], "reloj-arena"),
        ]
        .iter()
        .find(|(ks, _)| ks.iter().any(|k| f.contains(k)))
        .map(|(_, p)| (*p).to_string());
        let by_noun = cat
            .props
            .keys()
            .find(|id| id.len() >= 5 && f.contains(&id[..5]))
            .cloned();
        out.push(ferimenty_domain::Panel {
            label: label.to_uppercase(),
            icon: by_noun.or(by_verb).filter(|p| cat.props.contains_key(p)),
        });
        if out.len() == 4 {
            break;
        }
    }
    if out.len() < 2 { Vec::new() } else { out }
}

/// Elige la plantilla de información según la forma de la línea y la narración, y rellena
/// `panels` o `figures`. Solo cambia una spec si la forma lo pide de forma inequívoca.
pub fn impose_info(spec: &mut SceneSpec, cx: &InfoContext<'_>) -> Vec<ValidationIssue> {
    let mut notes = Vec::new();
    let text = format!("{} {}", cx.data_point.unwrap_or(""), cx.narration);
    let clear = |spec: &mut SceneSpec| {
        spec.cast.clear();
        spec.props.clear();
        spec.marks.clear();
        spec.hero = "title".into();
        spec.fragment = None;
        spec.composition = None;
    };
    if let Some((n, m)) = parse_n_of_m(&text) {
        let t = fold_text(cx.narration);
        let icon = spec
            .cast
            .iter()
            .map(|c| c.id.clone())
            .find(|id| t.contains(&id[..id.len().min(5)]))
            .or_else(|| spec.cast.first().map(|c| c.id.clone()))
            .unwrap_or_else(|| "cuerpo".into());
        spec.template = Template::DataFigures;
        spec.figures = Some(ferimenty_domain::Figures {
            total: m,
            highlighted: n,
            icon,
        });
        spec.panels.clear();
        clear(spec);
        notes.push(note(
            "/template",
            format!("«{n} de cada {m}»: data-figures con figuras resaltadas"),
        ));
        return notes;
    }
    let steps = if cx.form == Some("pasos")
        || ORDINALS
            .iter()
            .filter(|o| fold_text(cx.narration).contains(*o))
            .count()
            >= 2
    {
        parse_steps(cx.narration)
    } else {
        Vec::new()
    };
    if !steps.is_empty() {
        let k = steps.len();
        spec.template = Template::FlowSteps;
        spec.panels = steps;
        spec.figures = None;
        clear(spec);
        notes.push(note("/template", format!("{k} pasos en orden: flow-steps")));
        return notes;
    }
    notes
}

fn note(path: &str, message: String) -> ValidationIssue {
    warn(
        "composition_imposed",
        path,
        message,
        "Rust compuso el plano de forma determinista",
    )
}

/// Autoajuste determinista: plantilla según el reparto, plano, anclaje, cuerpos, suelo, expresión y
/// micro-movimiento. Devuelve una nota por cambio. No toca specs de plantillas de información.
pub fn compose(
    spec: &mut SceneSpec,
    st: &StyleTokens,
    cx: &ComposeContext<'_>,
    w: f32,
    h: f32,
) -> Vec<ValidationIssue> {
    let cat = AssetCatalog::embedded();
    let mut notes = impose_info(
        spec,
        &InfoContext {
            form: cx.form,
            narration: cx.narration,
            data_point: cx.data_point,
        },
    );
    let n = spec.cast.len();
    // plantilla según el reparto
    if n >= 3 && spec.template != Template::TrioGroup && !is_info(spec.template) {
        spec.template = Template::TrioGroup;
        let hero = hero_index(spec).0.unwrap_or(0);
        let mut slots = ["left", "right"].into_iter();
        for (i, c) in spec.cast.iter_mut().enumerate() {
            c.slot = if i == hero {
                "center".into()
            } else {
                slots.next().unwrap_or("right").into()
            };
        }
        notes.push(note("/template", "tres personajes: trio-group".into()));
    } else if n == 2 && spec.template == Template::SoloReaction {
        spec.template = Template::DuoDialogue;
        let (a, b) = ("left", "right");
        spec.cast[0].slot = a.into();
        spec.cast[1].slot = b.into();
        notes.push(note("/template", "dos personajes: duo-dialogue".into()));
    }
    // expresión por la emoción y la narración
    if let Some(e) = expression_for(cx.emotion, cx.narration) {
        let prev = cx
            .previous
            .and_then(|p| p.cast.first())
            .map(|c| c.expression.as_str());
        for (i, c) in spec.cast.iter_mut().enumerate() {
            if c.expression == e {
                continue;
            }
            let flat = matches!(c.expression.as_str(), "neutral" | "calm");
            let same = i == 0 && prev == Some(c.expression.as_str());
            if (flat || same) && cat.expressions.iter().any(|x| x == e) {
                notes.push(note(
                    &format!("/cast/{i}/expression"),
                    format!(
                        "expresión «{}» por la emoción del beat: «{e}»",
                        c.expression
                    ),
                ));
                c.expression = e.into();
            }
        }
    }
    if is_info(spec.template)
        || !is_composable(spec.template)
        || (n == 0 && !spec.hero.starts_with("props."))
    {
        spec.motion = Some(motion_for(spec, cx.emotion));
        return notes;
    }
    // plano
    let isolated_detail = n == 0
        && spec.props.len() == 1
        && spec.hero == "props.0"
        && cx.form == Some("elipsis")
        && cx.shot_hint == Some(ShotScale::PrimerPlano);
    let prev_c = cx.previous.and_then(|p| p.composition.as_ref());
    let shot = cx.shot_hint.map(shot_from_hint).unwrap_or_else(|| {
        let order = if n >= 3 {
            [ShotScale::General, ShotScale::Medio, ShotScale::PrimerPlano]
        } else if n == 2 || !spec.props.is_empty() || spec.bg.scene.is_some() {
            [ShotScale::Medio, ShotScale::General, ShotScale::PrimerPlano]
        } else {
            // un personaje solo, sin props ni fondo: un plano general lo dejaría perdido en el cuadro
            [ShotScale::Medio, ShotScale::PrimerPlano, ShotScale::Medio]
        };
        order
            .into_iter()
            .find(|s| prev_c.is_none_or(|p| p.shot != *s))
            .unwrap_or(ShotScale::Medio)
    });
    let shot = if !isolated_detail
        && shot == ShotScale::PrimerPlano
        && (n > 1 || !spec.props.is_empty())
    {
        ShotScale::Medio
    } else {
        shot
    };
    // Un personaje solo en plano general deja el cuadro inferior vacío (v12: N04, N08): sin fondo
    // ambiental que lo llene, se sube a plano medio.
    let shot = if shot == ShotScale::General && n == 1 && spec.bg.scene.is_none() {
        ShotScale::Medio
    } else {
        shot
    };
    // Variedad validada en código (contrato v13): nunca el mismo plano que la escena anterior, aunque
    // la dirección lo pida; se elige el siguiente que respete las reglas de arriba.
    let shot = if !isolated_detail && prev_c.is_some_and(|p| p.shot == shot) {
        let allowed = |s: &ShotScale| {
            *s != shot
                && !(*s == ShotScale::PrimerPlano && (n > 1 || !spec.props.is_empty()))
                && !(*s == ShotScale::General && n == 1 && spec.bg.scene.is_none())
        };
        [ShotScale::Medio, ShotScale::PrimerPlano, ShotScale::General]
            .into_iter()
            .find(allowed)
            .unwrap_or(shot)
    } else {
        shot
    };
    // anclaje
    let prev_side = prev_c.map(|p| match p.anchor {
        Anchor::ThirdLeft => -1.0,
        Anchor::ThirdRight => 1.0,
        _ => 0.0,
    });
    let right_props = spec
        .props
        .iter()
        .filter(|p| p.slot.contains("right"))
        .count();
    let left_props = spec
        .props
        .iter()
        .filter(|p| p.slot.contains("left"))
        .count();
    let alt = if prev_side == Some(-1.0) {
        Anchor::ThirdRight
    } else {
        Anchor::ThirdLeft
    };
    let anchor = if n >= 3 || shot == ShotScale::PrimerPlano {
        Anchor::Center
    } else if n == 2 {
        match spec.cast.first().map(|c| c.slot.as_str()) {
            Some(s) if s.contains("right") => Anchor::ThirdRight,
            Some(s) if s.contains("left") => Anchor::ThirdLeft,
            _ => alt,
        }
    } else if spec.props.is_empty() {
        if prev_c.is_some_and(|p| p.anchor == Anchor::Center) {
            Anchor::CenterLow
        } else {
            Anchor::Center
        }
    } else if right_props > left_props {
        Anchor::ThirdLeft
    } else if left_props > right_props {
        Anchor::ThirdRight
    } else {
        alt
    };
    for c in &mut spec.cast {
        if c.body.is_none() {
            c.body = Some(body_for_pose(&c.pose).into());
        }
    }
    spec.composition = Some(Composition {
        shot,
        anchor,
        floor: spec.bg.scene.is_none(),
        staging: None,
        rider_look: None,
        note_number: None,
    });
    // jerarquía mínima y vacío: sube el plano o añade suelo
    let cat = AssetCatalog::embedded();
    for _ in 0..2 {
        let (m, _) = check(spec, None, st, cat, w, h);
        let c = spec.composition.as_mut().expect("composition");
        if m.hero_h_pct < HERO_MIN && m.hero_w_pct < HERO_MIN {
            c.shot = match c.shot {
                ShotScale::General => ShotScale::Medio,
                _ => ShotScale::PrimerPlano,
            };
        } else if m.max_empty_pct > EMPTY_MAX && !c.floor {
            c.floor = true;
        } else if m.max_empty_pct > EMPTY_MAX && c.shot == ShotScale::General && n <= 2 {
            c.shot = ShotScale::Medio;
        } else if m.max_empty_pct > EMPTY_MAX
            && n == 1
            && spec.props.is_empty()
            && c.anchor != Anchor::Center
        {
            c.anchor = Anchor::Center;
        } else {
            break;
        }
    }
    let c = spec.composition.clone().expect("composition");
    notes.push(note(
        "/composition",
        format!(
            "plano {:?}, anclaje {:?}, suelo {}",
            c.shot, c.anchor, c.floor
        ),
    ));
    spec.motion = Some(motion_for(spec, cx.emotion));
    notes
}

/// Propone una toma para una reacción individual. El llamador valida el resultado
/// completo antes de sustituir la composición del autor.
pub fn cinematic_shot(
    source: &SceneSpec,
    emotion: Emotion,
    previous: Option<&SceneSpec>,
    st: &StyleTokens,
    size: (u32, u32),
) -> Option<SceneSpec> {
    use ferimenty_domain::{CameraAnchor, CameraMove, FigureView, Focus, Framing};
    if !matches!(source.style_ref.as_str(), "simple-eficaz" | "comic-warm")
        || !is_composable(source.template)
        || source.hero != "cast.0"
        || source.cast.len() != 1
        || !source.props.is_empty()
        || source.art.is_some()
        || source.fragment.is_some()
        || source.framing.is_some()
        || source.camera.anchor != CameraAnchor::Center
        || source.camera.amount > 1
        || source.camera.movement == CameraMove::ShakeSoft
        || source
            .composition
            .as_ref()
            .is_some_and(|c| c.staging.is_some() || c.note_number.is_some())
        || !matches!(
            source.cast[0].pose.as_str(),
            "front" | "neutral" | "parado" | "side" | "slump" | "peek" | "levanta-mano"
        )
    {
        return None;
    }
    let (mut shot, movement, amount) = match emotion {
        Emotion::Neutral => return None,
        Emotion::Tension => (ShotScale::PrimerPlano, CameraMove::PushIn, 2),
        Emotion::Revelation => (ShotScale::PrimerPlano, CameraMove::PushIn, 3),
        Emotion::Calm => (ShotScale::General, CameraMove::PullOut, 1),
        Emotion::Humor => (ShotScale::Medio, CameraMove::PullOut, 2),
    };
    if shot == ShotScale::General && source.bg.scene.is_none() {
        shot = ShotScale::Medio;
    }
    if previous
        .and_then(|s| s.composition.as_ref())
        .is_some_and(|c| c.shot == shot)
    {
        shot = match shot {
            ShotScale::Medio if source.bg.scene.is_some() => ShotScale::General,
            ShotScale::Medio => ShotScale::PrimerPlano,
            _ => ShotScale::Medio,
        };
    }
    let anchor = match source.viewpoint {
        Some(FigureView::ProfileLeft | FigureView::TurnLeft) => Anchor::ThirdRight,
        Some(FigureView::ProfileRight | FigureView::TurnRight) => Anchor::ThirdLeft,
        _ => Anchor::Center,
    };
    let mut s = source.clone();
    let comp = s.composition.get_or_insert(Composition {
        shot,
        anchor,
        floor: s.bg.scene.is_none(),
        staging: None,
        rider_look: None,
        note_number: None,
    });
    comp.shot = shot;
    comp.anchor = anchor;
    s.camera.movement = movement;
    s.camera.amount = amount;
    s.camera.anchor = CameraAnchor::Focus;
    let (w, h) = (size.0 as f32, size.1 as f32);
    let cat = AssetCatalog::embedded();
    let items = place_all(
        &s,
        cat.template(s.template),
        st,
        cat,
        w,
        h,
        layout::is_vertical(s.aspect),
    );
    let hero = items.iter().find(|i| i.is_cast && i.idx == 0)?;
    let zoom = layout::max_zoom(movement, amount);
    let margin = layout::focus_margin(zoom);
    let focus = Focus {
        x: (hero.cx / w).clamp(margin, 1. - margin),
        y: (hero.cy / h).clamp(margin, 1. - margin),
    };
    s.framing = Some(Framing {
        focus,
        safe_profile: "hero".into(),
    });
    let mut hints = motion_for(&s, Some(emotion));
    if let Some(z) = &mut hints.zoom {
        (z.from, z.to) = if movement == CameraMove::PullOut {
            (zoom, 1.)
        } else {
            (1., zoom)
        };
    }
    s.motion = Some(hints);
    Some(s)
}
