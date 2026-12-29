//! Colocación y trazado de los objetos ilustrados (`fe-…`): proporción por su altura real, apoyo en
//! la línea de suelo (salvo lo que vuela, flota o cuelga), sin taparse entre sí ni al reparto, y
//! tantos ejemplares como diga `count`.

use crate::composition::Field;
use crate::layout::Item;
use ferimenty_domain::{PropRef, SceneSpec};
use ferimenty_playbook::objects::{self, Sheet};

/// Separación entre los centros de dos ejemplares, respecto de su ancho.
const COPY_STEP: f32 = 1.05;
const PERSON_M: f32 = 1.65;

fn copies_of(prop: &PropRef) -> u8 {
    prop.count.unwrap_or(1).clamp(1, 5)
}

/// ¿Es un objeto ilustrado que se dibuja más de una vez?
pub(crate) fn repeated(prop: &PropRef) -> bool {
    objects::sheet(&prop.id).is_some() && copies_of(prop) > 1
}

/// Alto y ancho visibles de un ejemplar dentro de su caja cuadrada (apoyado abajo).
fn visible(sheet: &Sheet, size: f32) -> (f32, f32) {
    let ratio = sheet.ancho_sobre_alto.clamp(0.2, 5.0);
    let height = size / ratio.max(1.0);
    (height, height * ratio)
}

fn group_width(sheet: &Sheet, size: f32, count: u8) -> f32 {
    visible(sheet, size).1 * (1.0 + COPY_STEP * f32::from(count - 1))
}

struct Object {
    item: usize,
    sheet: &'static Sheet,
    height: f32,
    count: u8,
}

impl Object {
    fn size(&self) -> f32 {
        self.height * self.sheet.ancho_sobre_alto.clamp(0.2, 5.0).max(1.0)
    }
}

/// Alto máximo de una figura junto a una cosa protagonista, y mínimo de esa cosa (del lienzo).
const PERSON_SHARE: f32 = 0.6;
const HERO_LEGIBLE: f32 = 0.3;

/// Reduce una figura hasta `tallest` sin separar sus pies del suelo.
fn yield_room(it: &mut Item, tallest: f32) {
    let factor = tallest / (it.feet + 0.5 * it.size).max(1.0);
    if factor >= 1.0 {
        return;
    }
    let floor = it.cy + it.feet;
    for side in [
        &mut it.size,
        &mut it.feet,
        &mut it.hw,
        &mut it.up,
        &mut it.down,
    ] {
        *side *= factor;
    }
    it.cy = floor - it.feet;
}

/// Recoloca los objetos ilustrados de un plano sin puesta en escena propia. El resto no cambia.
pub(crate) fn arrange(spec: &SceneSpec, items: &mut [Item], field: Field, w: f32, h: f32) {
    if spec.art.is_some()
        || spec
            .composition
            .as_ref()
            .is_some_and(|c| c.staging.is_some())
    {
        return;
    }
    let catalog = ferimenty_playbook::AssetCatalog::embedded();
    let grounded_by_catalog = crate::composition::grounded_prop(spec, catalog).map(|(i, _)| i);
    // Dos que se buscan empiezan en extremos opuestos.
    let faced = |side: &str| spec.props.iter().any(|p| p.faces.as_deref() == Some(side));
    let meeting = faced("in") || (faced("left") && faced("right"));
    let base = w.min(h);
    let room = (field.safe_bottom - field.top).max(1.0);
    // Cuando manda una cosa, la figura que la acompaña no se come el cuadro.
    let thing_leads = spec.hero.starts_with("props.");
    if thing_leads {
        for it in items.iter_mut().filter(|i| i.is_cast && i.feet > 0.0) {
            yield_room(it, PERSON_SHARE * room);
        }
    }
    let person = items
        .iter()
        .filter(|i| i.is_cast && i.feet > 0.0)
        .map(|i| (i.cy + i.feet, i.feet + 0.5 * i.size))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    let ground = person
        .map_or(field.safe_bottom - 0.015 * h, |(foot, _)| foot)
        .min(field.safe_bottom);
    let mut objects: Vec<Object> = items
        .iter()
        .enumerate()
        .filter(|(_, it)| !it.is_cast)
        .filter_map(|(item, it)| {
            let prop = spec.props.get(it.idx)?;
            if grounded_by_catalog == Some(it.idx) {
                return None;
            }
            // Un símbolo propio se recoloca en un plano de cosas y, con reparto, si se apoya en el
            // suelo: no se queda flotando sobre nadie.
            let sheet = objects::sheet(&prop.id).or_else(|| {
                objects::physics(&prop.id)
                    .filter(|s| spec.cast.is_empty() || (s.apoyo.grounded() && !s.solo_cabeza))
            });
            let with_drawings =
                spec.cast.is_empty() && spec.props.iter().any(|p| objects::sheet(&p.id).is_some());
            let sheet = sheet.or_else(|| with_drawings.then(objects::plain_sheet))?;
            let exaggeration = match prop.size.as_deref() {
                Some("big") => 1.6,
                Some("small") => 0.65,
                _ => 1.0,
            };
            Some(Object {
                item,
                sheet,
                // La raíz comprime las distancias: lo pequeño sigue siendo legible.
                height: sheet.alto_m.clamp(0.02, 30.0).sqrt() * exaggeration,
                count: copies_of(prop),
            })
        })
        .collect();
    compare(spec, items, &mut objects);
    let tallest = objects.iter().map(|o| o.height).fold(0.0, f32::max);
    if tallest <= 0.0 {
        return;
    }
    let unit = person.map_or(0.5 * room / tallest, |(_, px)| px / PERSON_M.sqrt());
    let largest = (0.75 * base).min(0.8 * room);
    // La proporción real se comprime antes de volver ilegible lo pequeño.
    let legible = if spec.cast.is_empty() { 0.22 } else { 0.16 } * base;
    for object in &mut objects {
        let protagonist = spec.hero == format!("props.{}", items[object.item].idx);
        let mut smallest = legible.max(0.4 * (tallest * unit).min(largest));
        if protagonist && !spec.cast.is_empty() {
            smallest = smallest.max(HERO_LEGIBLE * base);
        }
        object.height = (object.height * unit).clamp(smallest.min(largest), largest);
        // Entre dos iguales el objeto se sostiene a la vista sin taparlos.
        if let Some((_, tall)) = person.filter(|_| spec.peers) {
            object.height = object.height.min(0.4 * tall);
        }
    }
    // En vertical y sin reparto, el conjunto llena el cuadro: en miniatura no se entiende.
    if spec.cast.is_empty() && h > w {
        fill_width(spec, &mut objects, field, largest);
    }
    // Huecos que deja libres el reparto.
    let mut taken: Vec<(f32, f32)> = items
        .iter()
        .filter(|i| i.is_cast)
        .map(|i| (i.cx - i.hw, i.cx + i.hw))
        .collect();
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut lanes = Vec::new();
    let mut from = field.left;
    for (start, end) in taken {
        if start - from >= 0.15 * base {
            lanes.push((from, start));
        }
        from = from.max(end);
    }
    if field.right - from >= 0.15 * base {
        lanes.push((from, field.right));
    }
    if lanes.is_empty() {
        lanes.push((field.left, field.right));
    }
    objects.sort_by(|a, b| b.height.total_cmp(&a.height));
    let mut planes = false;
    for grounded in [true, false] {
        let mut groups: Vec<Vec<&Object>> = vec![Vec::new(); lanes.len()];
        let mut used = vec![0.0; lanes.len()];
        for object in objects
            .iter()
            .filter(|o| (o.sheet.apoyo.grounded() && !o.sheet.solo_cabeza) == grounded)
        {
            let free = |i: usize| lanes[i].1 - lanes[i].0 - used[i];
            let Some(lane) = (0..lanes.len()).max_by(|a, b| free(*a).total_cmp(&free(*b))) else {
                continue;
            };
            used[lane] += group_width(object.sheet, object.size(), object.count) * 1.08;
            groups[lane].push(object);
        }
        // Si en fila habría que encogerlos, van en dos planos: unos detrás y otros delante.
        let still = !compared(spec) && spec.props.iter().all(|p| p.faces.is_none());
        let groups: Vec<(usize, Vec<&Object>, f32)> = groups
            .into_iter()
            .enumerate()
            .map(|(lane, group)| {
                let span = lanes[lane].1 - lanes[lane].0;
                let lift = if grounded && still && group.len() > 1 && used[lane] * 0.75 > span {
                    // El plano de atrás pisa una línea de suelo algo más alta, no el aire.
                    group.iter().map(|o| o.height).fold(0.0, f32::max) * BACK_LIFT
                } else {
                    0.0
                };
                (lane, group, lift)
            })
            .collect();
        planes |= groups.iter().any(|g| g.2 > 0.0);
        for (lane, group, lift) in &groups {
            let (left, right) = lanes[*lane];
            let lift = *lift;
            let span = right - left;
            // Lo que se mueve necesita sitio por donde ir.
            let moving = spec
                .props
                .iter()
                .any(|p| matches!(p.faces.as_deref(), Some("left" | "right" | "in")));
            let pairs = group
                .iter()
                .any(|o| spec.props[items[o.item].idx].faces.as_deref() == Some("in"));
            let room_for = if moving && !pairs { 0.55 * span } else { span };
            let width_needed: f32 = group
                .iter()
                .map(|o| group_width(o.sheet, o.size(), o.count) * 1.08)
                .sum();
            // En dos planos cada uno puede tapar un cuarto del vecino.
            let overlap = if lift > 0.0 { 0.75 } else { 1.0 };
            let fit = (room_for / (width_needed * overlap).max(1.0)).min(1.0);
            let spread = if meeting && group.len() > 1 {
                (span - width_needed * fit) / (group.len() - 1) as f32
            } else {
                0.0
            };
            let taken = width_needed * fit + spread * group.len().saturating_sub(1) as f32;
            let mut x = (left + right - taken) / 2.0;
            let count = group.len();
            for (turn, object) in group.iter().enumerate() {
                let pair = spec.props[items[object.item].idx].faces.as_deref() == Some("in");
                // Ningún ejemplar baja del mínimo legible: si no caben en fila, se solapan.
                let fitted = object.size() * fit;
                let (tall, wide) = visible(object.sheet, fitted);
                // En una comparación el menor puede bajar algo más, para que se note la diferencia.
                let least = if compared(spec) {
                    0.7 * legible
                } else {
                    legible
                };
                let size = fitted * (least / tall.max(wide).max(1.0)).max(1.0);
                // Sin reparto, el protagonista llena una parte importante del cuadro.
                let lone = spec.cast.is_empty()
                    && group.len() == 1
                    && object.count > 1
                    && spec.hero == format!("props.{}", items[object.item].idx);
                let (height, own_width) = visible(object.sheet, size);
                let width = if (pair && object.count > 1) || lone {
                    span
                } else {
                    group_width(object.sheet, size, object.count).min(span.max(own_width))
                };
                let bottom = if grounded {
                    ground - if turn % 2 == 0 { lift } else { 0.0 }
                } else {
                    (field.top + 0.22 * room + height / 2.0).min(field.safe_bottom)
                };
                let it = &mut items[object.item];
                it.cx = if (pair && object.count > 1) || lone {
                    (left + right) / 2.0
                } else if lift > 0.0 {
                    // Repartidos por todo el hueco, alternando atrás y delante: nadie queda oculto.
                    let step = (span - width).max(0.0) / (count - 1) as f32;
                    (left + width / 2.0 + step * turn as f32).min(field.right - width / 2.0)
                } else {
                    // Que nada se salga del cuadro.
                    (x + width * 0.54)
                        .min(field.right - width / 2.0)
                        .max(field.left + width / 2.0)
                };
                it.cy = (bottom - size / 2.0).max(field.top + height - size / 2.0);
                it.size = size;
                it.up = height - size / 2.0;
                it.down = size / 2.0;
                it.hw = width / 2.0;
                x += width * 1.08 + spread;
            }
        }
    }
    keep_difference(spec, items);
    place_emissions(spec, items, field);
    stack_related(spec, items, field);
    // Sin reparto ya se llenó al dimensionar; con figuras se amplía el grupo entero.
    if h > w && !spec.cast.is_empty() {
        fill_group(spec, items, field);
        keep_on_floor(spec.bg.scene.as_deref(), items, field, h);
    }
    make_way(spec, items, field);
    keep_readable(spec, items, field, w);
    if planes {
        back_first(items);
    }
}

/// «Hasta la cama»: quien avanza sale de un extremo y el destino espera, bien visible, en el otro.
fn make_way(spec: &SceneSpec, items: &mut [Item], field: Field) {
    let find = |test: &dyn Fn(usize) -> bool| items.iter().position(|i| !i.is_cast && test(i.idx));
    let stops = |i: usize| {
        spec.props
            .get(i)
            .is_some_and(|p| p.faces.as_deref() == Some("stop"))
    };
    let (Some(target), Some(mover)) = (find(&stops), find(&|i| spec.hero == format!("props.{i}")))
    else {
        return;
    };
    let widest = 0.22 * (field.right - field.left);
    let grow = (1.8 * items[mover].hw / items[target].hw.max(1.0))
        .min(widest / items[target].hw.max(1.0))
        .max(1.0);
    let it = &mut items[target];
    let bottom = it.cy + it.down;
    for side in [&mut it.size, &mut it.hw, &mut it.up, &mut it.down] {
        *side *= grow;
    }
    it.cy = bottom - it.down;
    it.cx = field.right - it.hw;
    items[mover].cx = field.left + items[mover].hw;
}

/// En una comparación de dos, el menor tampoco queda en miniatura: crece la pareja entera, y si
/// el mayor ya no puede, se solapan antes que perder al pequeño.
fn keep_readable(spec: &SceneSpec, items: &mut [Item], field: Field, w: f32) {
    let things: Vec<usize> = (0..items.len()).filter(|i| !items[*i].is_cast).collect();
    let [first, second] = things[..] else {
        return;
    };
    if !compared(spec) {
        return;
    }
    let (small, large) = if items[first].hw <= items[second].hw {
        (first, second)
    } else {
        (second, first)
    };
    let grow = SMALLEST_OF_TWO * w / (2.0 * items[small].hw).max(1.0);
    if grow <= 1.0 {
        return;
    }
    let room = field.safe_bottom - field.top;
    let span = field.right - field.left;
    let big = &items[large];
    let most = (span / (2.0 * big.hw).max(1.0))
        .min(room / (big.up + big.down).max(1.0))
        .max(1.0);
    resize(&mut items[small], grow);
    resize(&mut items[large], grow.min(most));
    for (i, side) in [(first, -1.0), (second, 1.0)] {
        let it = &mut items[i];
        let edge = if side < 0.0 { field.left } else { field.right };
        it.cx = edge - side * it.hw;
        it.cy = it.cy.max(field.top + it.up);
    }
}

/// Parte del ancho del lienzo que ocupa como mínimo el menor de dos.
const SMALLEST_OF_TWO: f32 = 0.3;

/// Lo que pisa más arriba se dibuja antes; el reparto conserva su turno.
fn back_first(items: &mut [Item]) {
    let slots: Vec<usize> = (0..items.len()).filter(|i| !items[*i].is_cast).collect();
    for end in (1..slots.len()).rev() {
        for i in 0..end {
            let (a, b) = (slots[i], slots[i + 1]);
            if items[a].cy + items[a].down > items[b].cy + items[b].down {
                items.swap(a, b);
            }
        }
    }
}

/// Amplía figuras y cosas por igual hasta el ancho útil. Si el ancho no deja crecer, quienes
/// acompañan a la cosa protagonista pasan detrás y más arriba, antes que encoger.
fn fill_group(spec: &SceneSpec, items: &mut [Item], field: Field) {
    let bounds = |items: &[Item]| {
        items.iter().fold(
            (f32::MAX, f32::MIN, f32::MAX, f32::MIN),
            |(l, r, t, b), i| {
                (
                    l.min(i.cx - i.hw),
                    r.max(i.cx + i.hw),
                    t.min(i.cy - i.up),
                    b.max(i.cy + i.down.max(i.feet)),
                )
            },
        )
    };
    if items.is_empty() {
        return;
    }
    let width = (field.right - field.left) * FILL;
    let room = field.safe_bottom - field.top;
    let (left, right, top, bottom) = bounds(items);
    if items.len() > 1 && width / (right - left) < 1.15 && room / (bottom - top) > 1.5 {
        let middle = (left + right) / 2.0;
        for it in items.iter_mut() {
            it.cx = middle + (it.cx - middle) * 0.7;
            if spec.hero.starts_with("props.")
                && (it.is_cast || spec.hero != format!("props.{}", it.idx))
            {
                it.cy -= BACK_LIFT * (bottom - top);
            }
        }
    }
    let (left, right, top, bottom) = bounds(items);
    let grow = (width / (right - left).max(1.0))
        .min(room / (bottom - top).max(1.0))
        .clamp(1.0, 2.2);
    let (middle, centre) = ((left + right) / 2.0, (field.left + field.right) / 2.0);
    let floor = bottom.min(field.safe_bottom);
    for it in items.iter_mut() {
        it.cx = centre + (it.cx - middle) * grow;
        it.cy = floor + (it.cy - bottom) * grow;
        for side in [
            &mut it.size,
            &mut it.feet,
            &mut it.hw,
            &mut it.up,
            &mut it.down,
        ] {
            *side *= grow;
        }
    }
}

/// Alto (del lienzo) donde el fondo pasa de la pared o el cielo al suelo.
fn floor_edge(scene: &str) -> f32 {
    match scene {
        "habitacion" => 0.585,
        "taller" => 0.66,
        _ => 0.62,
    }
}

/// El plano de atrás pisa suelo: ninguna figura queda con los pies en la pared.
fn keep_on_floor(scene: Option<&str>, items: &mut [Item], field: Field, h: f32) {
    let Some(scene) = scene else {
        return;
    };
    let lowest = ((floor_edge(scene) + FLOOR_MARGIN) * h).min(field.safe_bottom);
    for it in items.iter_mut().filter(|i| i.is_cast && i.feet > 0.0) {
        it.cy = it.cy.max(lowest - it.feet);
    }
}

/// Cuánto por debajo de esa línea han de quedar los pies.
const FLOOR_MARGIN: f32 = 0.08;

/// Parte del ancho útil que ocupa el conjunto; lo que avanza necesita dejar recorrido.
const FILL: f32 = 0.8;
/// Cuánto más alta queda la línea de suelo del plano de atrás, respecto a lo de delante.
const BACK_LIFT: f32 = 0.18;
const FILL_MOVING: f32 = 0.55;

/// Agranda todo por igual, así se conservan las proporciones, hasta llenar el ancho o el alto.
fn fill_width(spec: &SceneSpec, objects: &mut [Object], field: Field, largest: f32) {
    let span = field.right - field.left;
    let moving = spec
        .props
        .iter()
        .any(|p| matches!(p.faces.as_deref(), Some("left" | "right")));
    let row = |grounded: bool| -> f32 {
        objects
            .iter()
            .filter(|o| (o.sheet.apoyo.grounded() && !o.sheet.solo_cabeza) == grounded)
            .map(|o| group_width(o.sheet, o.size(), o.count) * 1.08)
            .sum()
    };
    let widest = row(true).max(row(false));
    let tallest = objects.iter().map(|o| o.height).fold(0.0, f32::max);
    if widest <= 0.0 || tallest <= 0.0 {
        return;
    }
    let share = if moving { FILL_MOVING } else { FILL };
    // Dos filas (en el suelo y en el aire) se reparten el alto.
    let stacked = row(true) > 0.0 && row(false) > 0.0;
    let tall = largest * if stacked { 0.7 } else { 1.0 };
    let grow = (share * span / widest).min(tall / tallest);
    if grow > 1.0 {
        for object in objects {
            object.height *= grow;
        }
    }
}

/// Cuánto mayor se ve uno que otro cuando la frase los compara.
const COMPARED: f32 = 1.9;

fn compared(spec: &SceneSpec) -> bool {
    spec.props
        .iter()
        .any(|p| matches!(p.faces.as_deref(), Some("bigger" | "smaller")))
}

/// «No cabe», «más grande que»: la diferencia se ve a simple vista, diga lo que diga la ficha.
fn compare(spec: &SceneSpec, items: &[Item], objects: &mut [Object]) {
    let mark = |o: &Object| spec.props[items[o.item].idx].faces.as_deref();
    let Some((subject, bigger)) = objects.iter().enumerate().find_map(|(i, o)| match mark(o) {
        Some("bigger") => Some((i, true)),
        Some("smaller") => Some((i, false)),
        _ => None,
    }) else {
        return;
    };
    // Lo nombrado al final es con lo que se compara; lo de antes viene de otra toma.
    let Some(base) = (0..objects.len()).rfind(|i| *i != subject) else {
        return;
    };
    let (large, small) = if bigger {
        (subject, base)
    } else {
        (base, subject)
    };
    objects[large].height = objects[large].height.max(objects[small].height * COMPARED);
}

/// Lo marcado como «encima», «dentro», atado o colgado y aquello con lo que se relaciona.
fn related_items<'a>(
    spec: &'a SceneSpec,
    items: &[Item],
) -> (Vec<(usize, &'a str)>, Option<usize>) {
    let marked: Vec<(usize, &str)> = items
        .iter()
        .enumerate()
        .filter(|(_, it)| !it.is_cast)
        .filter_map(|(i, it)| {
            let mark = spec.props.get(it.idx)?.faces.as_deref()?;
            matches!(mark, "on" | "inside" | "tied" | "hung").then_some((i, mark))
        })
        .collect();
    let Some(&(first, _)) = marked.first() else {
        return (marked, None);
    };
    let other = |(i, it): &(usize, &Item)| !it.is_cast && marked.iter().all(|m| m.0 != *i);
    let base = items[..first]
        .iter()
        .enumerate()
        .rfind(|(i, it)| other(&(*i, it)))
        .or_else(|| items.iter().enumerate().find(other))
        .map(|(i, _)| i);
    (marked, base)
}

fn flies(prop: &PropRef) -> bool {
    use objects::Support::{Cuelga, Flota, Vuela};
    objects::sheet(&prop.id).is_some_and(|s| matches!(s.apoyo, Vuela | Flota | Cuelga))
}

/// Coloca lo relacionado respecto del otro objeto del plano.
fn stack_related(spec: &SceneSpec, items: &mut [Item], field: Field) {
    let (marked, Some(base)) = related_items(spec, items) else {
        return;
    };
    // Lo que se dirige a otro desde su sitio lo tiene enfrente, al lado contrario.
    if marked.iter().any(|m| m.1 == "on")
        && let Some(listener) = items.iter().enumerate().position(|(i, it)| {
            !it.is_cast
                && i != base
                && spec.props.get(it.idx).and_then(|p| p.faces.as_deref()) == Some("right")
        })
    {
        // Cada uno en su mitad, sin taparse: si no caben, ceden los dos por igual.
        let need = 2.0 * (items[base].hw + items[listener].hw);
        let span = field.right - field.left;
        if need > 0.95 * span {
            resize(&mut items[base], 0.95 * span / need);
            resize(&mut items[listener], 0.95 * span / need);
        }
        items[listener].cx = field.left + items[listener].hw;
        items[base].cx = field.right - items[base].hw;
    }
    let (cx, cy, size, up) = (
        items[base].cx,
        items[base].cy,
        items[base].size,
        items[base].up,
    );
    let base_half = items[base].hw;
    let slot = marked
        .iter()
        .map(|m| 2.0 * items[m.0].hw)
        .fold(0.0, f32::max);
    for (k, &(at, how)) in marked.iter().enumerate() {
        let flying = flies(&spec.props[items[at].idx]);
        let it = &mut items[at];
        it.cx = cx;
        if how == "tied" && flying {
            // Lo que vuela tira de su cuerda desde arriba.
            let offset = k as f32 - (marked.len() - 1) as f32 / 2.0;
            it.cx = (cx + offset * slot).clamp(field.left + it.hw, field.right - it.hw);
            it.cy = (cy - up - 2.0 * ROPE_GAP - it.down).max(field.top + it.up);
        } else if how == "tied" {
            // Al lado y cerca: la cuerda que los une se dibuja aparte.
            let reach = base_half + it.hw + ROPE_GAP;
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let fits = (cx + side * reach - field.left >= it.hw)
                && (field.right - cx - side * reach >= it.hw);
            it.cx = (cx + if fits { side } else { -side } * reach)
                .clamp(field.left + it.hw, field.right - it.hw);
        } else if how == "hung" {
            it.size = it.size.min(size * 0.5);
            it.up = it.size / 2.0;
            it.down = it.size / 2.0;
            it.hw = it.size / 2.0;
            it.cx = (cx + base_half * 0.55).min(field.right - it.hw);
            it.cy = (cy - up + size * 0.35 + it.up).min(field.safe_bottom - it.down);
        } else if how == "on" {
            it.cy = (cy - up - it.size * 0.4).max(field.top + it.size / 2.0);
        } else {
            // Dentro, asomando por arriba para que se vea.
            it.size = it.size.min(size * 0.6);
            it.up = it.size / 2.0;
            it.down = it.size / 2.0;
            it.hw = it.size / 2.0;
            it.cy = (cy - up + it.size * 0.15).max(field.top + it.up);
        }
    }
}

/// Cambia el tamaño de un objeto sin mover su apoyo.
fn resize(it: &mut Item, factor: f32) {
    let bottom = it.cy + it.down;
    for side in [&mut it.size, &mut it.hw, &mut it.up, &mut it.down] {
        *side *= factor;
    }
    it.cy = bottom - it.down;
}

/// Lo que se compara tiene que verse distinto a simple vista: el menor cede lo que haga falta,
/// aunque en la realidad fuera al revés.
fn keep_difference(spec: &SceneSpec, items: &mut [Item]) {
    let seen = |i: usize, items: &[Item]| {
        let it = &items[i];
        objects::sheet(&spec.props[it.idx].id).map_or(it.size, |s| {
            let (tall, wide) = visible(s, it.size);
            tall.max(wide)
        })
    };
    let marked = items.iter().enumerate().find_map(|(i, it)| {
        let mark = spec
            .props
            .get(it.idx)
            .filter(|_| !it.is_cast)?
            .faces
            .as_deref()?;
        matches!(mark, "bigger" | "smaller").then_some((i, mark == "bigger"))
    });
    let Some((subject, bigger)) = marked else {
        return;
    };
    let Some(base) = (0..items.len()).rfind(|i| *i != subject && !items[*i].is_cast) else {
        return;
    };
    let (large, small) = if bigger {
        (subject, base)
    } else {
        (base, subject)
    };
    let most = seen(large, items) / COMPARED;
    let now = seen(small, items);
    if now > most && now > 0.0 {
        resize(&mut items[small], most / now);
    }
}

/// El humo y el polvo salen de lo que los produce, encima de ello y en tamaño que se vea.
fn place_emissions(spec: &SceneSpec, items: &mut [Item], field: Field) {
    let emits = |it: &Item| {
        !it.is_cast
            && spec
                .props
                .get(it.idx)
                .is_some_and(|p| objects::is_emission(&p.id))
    };
    let producer = |it: &Item| !it.is_cast && !emits(it);
    // Primero lo que dice esta frase; lo que viene de otra toma solo si no hay más.
    let said = |it: &Item| {
        producer(it)
            && spec
                .props
                .get(it.idx)
                .is_some_and(|p| !spec.present.contains(&p.id))
    };
    let Some(source) = items
        .iter()
        .position(said)
        .or_else(|| items.iter().position(producer))
    else {
        return;
    };
    let (cx, top, size) = (
        items[source].cx,
        items[source].cy - items[source].up,
        items[source].size,
    );
    for it in items.iter_mut() {
        if !emits(it) {
            continue;
        }
        let wanted = (0.7 * size).max(it.size);
        if it.size > 0.0 {
            resize(it, wanted / it.size);
        }
        it.cx = cx.clamp(field.left + it.hw, field.right - it.hw);
        it.cy = (top - it.down * 0.8).max(field.top + it.up);
    }
}

/// Espacio que deja ver la cuerda entre lo atado y aquello a lo que se ata.
const ROPE_GAP: f32 = 60.0;

/// Las cuerdas de lo atado o colgado: una por ejemplar, hasta el punto de amarre.
pub(crate) fn ropes(spec: &SceneSpec, items: &[Item]) -> Vec<([[f32; 2]; 2], bool)> {
    let (marked, Some(base)) = related_items(spec, items) else {
        return Vec::new();
    };
    let base = &items[base];
    let mut out = Vec::new();
    for (at, how) in marked {
        if !matches!(how, "tied" | "hung") {
            continue;
        }
        let it = &items[at];
        let prop = &spec.props[it.idx];
        for x in centers(prop, it) {
            out.push(if how == "hung" {
                (
                    [[x, base.cy - base.up * 0.5], [x, it.cy - it.up * 0.8]],
                    false,
                )
            } else if flies(prop) {
                // Lo que vuela tira de su nudo: cordel tenso hasta lo alto de lo que lo sujeta.
                let knot = objects::sheet(&prop.id).map_or([x, it.cy + it.down], |sheet| {
                    let (tall, wide) = visible(sheet, it.size);
                    let grip = sheet.agarre.as_ref().map_or((0.5, 1.0), |g| (g.x, g.y));
                    [
                        x + (grip.0 - 0.5) * wide,
                        it.cy + it.size / 2.0 - (1.0 - grip.1) * tall,
                    ]
                });
                ([[base.cx, base.cy - base.up * 0.5], knot], true)
            } else {
                ([[base.cx, base.cy - base.up * 0.3], [x, it.cy]], false)
            });
        }
    }
    out
}

/// Centro horizontal de cada ejemplar.
pub(crate) fn centers(prop: &PropRef, it: &Item) -> Vec<f32> {
    let count = copies_of(prop);
    // Los ejemplares se reparten en el ancho que la colocación reservó.
    let own = objects::sheet(&prop.id).map_or(0.0, |s| visible(s, it.size).1);
    let step = if count > 1 {
        (2.0 * it.hw - own).max(0.0) / f32::from(count - 1)
    } else {
        0.0
    };
    (0..count)
        .map(|k| it.cx + step * (f32::from(k) - f32::from(count - 1) / 2.0))
        .collect()
}

/// Sombra de apoyo: centro, línea de suelo y semiancho, si el objeto descansa.
pub(crate) fn shadow(prop: &PropRef, it: &Item) -> Option<[f32; 2]> {
    let sheet = objects::sheet(&prop.id)?;
    (sheet.apoyo.grounded() && !sheet.solo_cabeza)
        .then(|| [it.cy + it.size / 2.0, visible(sheet, it.size).1 * 0.42])
}

/// ¿Hay que reflejar el dibujo para que mire hacia donde pide la spec?
pub(crate) fn mirrored(prop: &PropRef, copy: usize) -> bool {
    let faces = match prop.faces.as_deref() {
        Some("in") => Some(if copy.is_multiple_of(2) {
            "right"
        } else {
            "left"
        }),
        other => other,
    };
    objects::sheet(&prop.id).is_some_and(|sheet| {
        matches!(
            (sheet.mira.as_str(), faces),
            ("izquierda", Some("right")) | ("derecha", Some("left"))
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_figure_behind_stands_below_where_the_wall_ends() {
        let field = Field {
            top: 100.0,
            safe_bottom: 1400.0,
            left: 0.0,
            right: 1080.0,
        };
        let mut items = [Item::new(true, 0, 540.0, 700.0, 300.0)];
        items[0].feet = 360.0;
        keep_on_floor(Some("habitacion"), &mut items, field, 1920.0);
        assert!(items[0].cy + items[0].feet > 0.585 * 1920.0);
    }
}
