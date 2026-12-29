//! Versioned, immutable defaults. Persist the expanded track in the project.
use serde_json::{Value, json};

#[allow(dead_code)] // The standalone engine only consumes the resolved style.
pub fn style_requested(input: &str) -> bool {
    detect(input, true)
}
#[allow(dead_code)]
pub fn requested(input: &str) -> bool {
    detect(input, false)
}
fn detect(input: &str, style: bool) -> bool {
    let s = input.to_lowercase();
    let words: Vec<_> = s
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let text = words.join(" ");
    if [
        "sin roblox",
        "no roblox",
        "sin estilo roblox",
        "no estilo roblox",
        "no quiero roblox",
        "no quiero estilo roblox",
    ]
    .iter()
    .any(|x| text.contains(x))
    {
        return false;
    }
    (style && words.contains(&"roblox"))
        || text == "roblox"
        || [
            "estilo",
            "tipo",
            "como",
            "avatar",
            "personajes",
            "anatomía",
            "anatomia",
            "proporciones",
            "cuerpo",
            "look",
            "aspecto",
            "forma",
            "modelos",
            "muñecos",
            "inspirado",
            "inspirada",
        ]
        .iter()
        .any(|x| {
            [" ", " de ", " en ", " al de ", " los de ", " del juego "]
                .iter()
                .any(|sep| text.contains(&format!("{x}{sep}roblox")))
        })
        || [
            "avatar de bloques",
            "extremidades rectangulares",
            "roblox style",
        ]
        .iter()
        .any(|x| text.contains(x))
}

#[path = "library_3d.rs"]
mod library;
pub use library::Library;
#[path = "review_3d.rs"]
pub mod review;
#[path = "wear_3d.rs"]
mod wear;
/// Largest document after expanding models and sets.
pub const MAX_EXPANDED_BYTES: usize = 2 * 1024 * 1024;

fn humans() -> &'static serde_json::Map<String, Value> {
    static MODELS: std::sync::OnceLock<serde_json::Map<String, Value>> = std::sync::OnceLock::new();
    MODELS.get_or_init(|| {
        serde_json::from_str(include_str!("models_3d.json")).expect("embedded model catalog")
    })
}

/// Built in human models accepted by `performance[].model`.
pub fn names() -> Vec<String> {
    humans().keys().cloned().collect()
}

/// Compact guide: the human models plus how to define your own models and sets.
pub fn catalog() -> Value {
    let mut all = humans().clone();
    all.insert(
        "modelos_propios".into(),
        json!({
            "uso": r#""models":{"nombre":{"colors","parts","face","arms","legs","anchors"}} y en performance "model":"nombre". Crea tú cualquier personaje u objeto"#,
            "piezas": "shape ball|box|cylinder|torus|rounded|capsule|brick|barrel|wedge|cone|dome|half, at, size (semiejes), color o $nombre; rot, mirror:x, repeat, radial, swing, grupos {parts} y shape tube {points,radius}",
            "cuerpo": "origen en los pies, mira a +z, alto 1.2-1.8. face {at,size}; arms {at:[semiancho,altura],length}; legs {hip,spread,pairs:2 para cuadrúpedos}; sin legs se desliza",
            "revisar": "ferimenty-3d sheet: hoja desde varios ángulos con avisos; corrige y repite",
            "ejemplo": r##"{"colors":{"color":"#2E8B57"},"parts":[{"shape":"ball","at":[0,0.9,0],"size":0.45},{"shape":"tube","points":[[0,0.7,-0.3],[0,0.5,-0.9]],"radius":[0.15,0.03]}],"face":{"at":[0,1.0,0.45]},"arms":{"at":[0.4,0.85]},"legs":{"hip":0.5,"spread":0.2}}"##,
        }),
    );
    all.insert(
        "escenarios_propios".into(),
        json!(r#""sets":{"nombre":{"sky","ground","floor":{"pattern":"tiles|cobble|planks|grass"},"nodes":[piezas, con layer back|mid y jitter],"foreground"}} y "direct":{"set":"nombre"}"#),
    );
    all.insert(
        "wear".into(),
        json!(format!(
            "performance[].wear: {}",
            wear::WEAR.map(|w| w.0).join(", ")
        )),
    );
    all.insert(
        "actions".into(),
        json!("direct.actions: walk run move drop pull punch kick jump dodge shake fall spin hold give pour"),
    );
    all.insert("objetos".into(), json!("hold/give/pour: id actor con brazos, target objeto independiente con una pose, arm left o right, offset XYZ local del agarre. give añade recipient y receive_arm. pour inclina y recupera el recipiente, angle en grados."),
    );
    all.insert(
        "colocar".into(),
        json!(r#"direct.place:[{"id":"B","right_of":"A","facing":"A"}] (near left_of right_of); direct.cuts[].to:{"fit":["A","B"]}; direct.initial:{"A":{"visible":false}}"#),
    );
    Value::Object(all)
}

pub fn expand(doc: &mut Value) -> Result<(), String> {
    expand_with(doc, &Library::default())
}

/// Like `expand`, with models and sets of the author. A document may also carry
/// its own `models` and `sets`, which take precedence.
pub fn expand_with(doc: &mut Value, shared: &Library) -> Result<(), String> {
    let mut library = std::borrow::Cow::Borrowed(shared);
    let mut errors = vec![];
    defaults(doc, shared);
    if doc.get("models").is_some() || doc.get("sets").is_some() {
        let own = Library::from_value(doc)?;
        let library = library.to_mut();
        let map = doc.as_object_mut().ok_or("Documento inválido")?;
        library.models.extend(own.models);
        library.sets.extend(own.sets);
        map.remove("models");
        map.remove("sets");
    }
    if let Some(choice) = doc
        .get_mut("direct")
        .and_then(Value::as_object_mut)
        .and_then(|d| d.remove("set"))
        && let Err(e) = place_set(doc, &choice, &library)
    {
        errors.push(e);
    }
    let Some(tracks) = doc.get_mut("performance").and_then(Value::as_array_mut) else {
        return done(errors);
    };
    if tracks.len() > 48 {
        return Err("máximo 48 pistas".into());
    }
    let models = humans();
    let mut glow = vec![];
    for track in tracks {
        if let Err(e) = expand_track(track, &library, models)
            && !errors.contains(&e)
        {
            errors.push(e);
        }
        if let Some(Value::Array(list)) = track.as_object_mut().and_then(|t| t.remove("glow")) {
            glow.extend(list);
        }
    }
    if !glow.is_empty() {
        library::shine(doc, &glow);
    }
    done(errors)
}

fn done(errors: Vec<String>) -> Result<(), String> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

/// What the author may leave out: version, start pose and camera.
fn defaults(doc: &mut Value, shared: &Library) {
    let own =
        !shared.models.is_empty() || doc.get("models").is_some() || !doc["direct"]["set"].is_null();
    if !doc.is_object() || !own && doc.get("v").is_some() {
        return;
    }
    if doc.get("v").is_none() {
        doc["v"] = json!(2);
    }
    for track in doc["performance"].as_array_mut().into_iter().flatten() {
        let Some(t) = track.as_object_mut() else {
            continue;
        };
        let (at, yaw) = (t.remove("at"), t.remove("yaw"));
        if t.contains_key("keys") && at.is_none() && yaw.is_none() {
            continue;
        }
        let keys = t
            .entry("keys")
            .or_insert_with(|| json!([[0, 0, -1.05, 0, 1, 0]]));
        if let Some(key) = keys[0].as_array_mut().filter(|k| k.len() >= 5) {
            // [x,z] stands on the floor, [x,y,z] anywhere.
            match at.as_ref().and_then(Value::as_array) {
                Some(p) if p.len() == 2 => (key[1], key[3]) = (p[0].clone(), p[1].clone()),
                Some(p) if p.len() == 3 => key[1..4].clone_from_slice(p),
                _ => {}
            }
            if let Some(yaw) = yaw {
                if key.len() < 6 {
                    key.push(json!(0));
                }
                key[5] = yaw;
            }
        }
    }
    if doc.get("shots").is_some() || doc.get("reuse").is_some() {
        return;
    }
    if doc["direct"].is_null() {
        doc["direct"] = json!({});
    }
    let framed = !doc["direct"]["camera"].is_null() || !doc["direct"]["cuts"].is_null();
    let cast: Vec<_> = doc["performance"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| t["visible"] != false)
        .map(|t| t["id"].clone())
        .collect();
    if !framed && !cast.is_empty() {
        doc["direct"]["camera"] = json!({"from":{"fit":cast},"to":{"fit":cast}});
    }
}

fn place_set(doc: &mut Value, choice: &Value, library: &Library) -> Result<(), String> {
    let name = choice.as_str().or_else(|| choice["name"].as_str());
    let name = name.ok_or(r#"Escribe "set":"nombre" o {"name":"nombre","seed":2,"at":[x,y,z]}"#)?;
    let def = library.sets.get(name).ok_or_else(|| {
        let names: Vec<_> = library.sets.keys().cloned().collect();
        format!(
            "Escenario desconocido {name}. Defínelo en \"sets\":{{\"{name}\":{{\"nodes\":[...]}}}} o usa uno de: [{}]",
            names.join(", ")
        )
    })?;
    let mut origin = [0., -1.05, -2.3];
    if let Some(at) = choice.get("at") {
        for (i, v) in origin.iter_mut().enumerate() {
            *v = at[i].as_f64().ok_or("set.at usa [x,y,z]")?;
        }
    }
    let seed = choice["seed"].as_u64().unwrap_or(1);
    library::set(doc, name, def, origin, seed)
}

fn expand_track(
    track: &mut Value,
    library: &Library,
    models: &serde_json::Map<String, Value>,
) -> Result<(), String> {
    let Some(fields) = track.as_object_mut() else {
        return Ok(());
    };
    if let Some(name) = fields.remove("model") {
        let id = name.as_str().unwrap_or_default();
        let drawn = library
            .models
            .get(id)
            .map(|def| library::model(id, def, fields))
            .transpose()?;
        if drawn.is_some() {
            fields.remove("color");
            fields.remove("colors");
        }
        let base = drawn
            .as_ref()
            .or_else(|| models.get(id).and_then(Value::as_object))
            .ok_or_else(|| {
                let mut names: Vec<_> = library.models.keys().cloned().collect();
                names.extend(models.keys().cloned());
                format!(
                    "Modelo desconocido {name}. Defínelo en \"models\" o usa uno de: {}",
                    names.join(", ")
                )
            })?;
        if fields.get("kind").is_some_and(|k| k != &base["kind"]) {
            return Err(
                "El modelo fija la anatomía. Cambia ropa, pelo, color o accesorios.".into(),
            );
        }
        for (key, value) in base {
            fields.entry(key).or_insert_with(|| value.clone());
        }
    }
    if let Some(list) = fields.remove("wear") {
        wear::wear(fields, &list)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn model_defaults_are_stable() {
        let mut doc =
            json!({"performance":[{"model":"classic","color":"#331144"},{"model":"pilot"}]});
        expand(&mut doc).unwrap();
        assert_eq!(doc["performance"][0]["color"], "#331144");
        assert_eq!(doc["performance"][1]["kind"], "block");
        let saved = doc.clone();
        expand(&mut doc).unwrap();
        assert_eq!(doc, saved);
        for t in [
            json!({"model":"classic","kind":"custom"}),
            json!({"model":"unknown"}),
        ] {
            assert!(expand(&mut json!({"performance":[t]})).is_err());
        }
    }
}
