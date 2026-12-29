//! Documents behind the review sheet of a model or a set, and geometric checks.
use super::{Library, expand_with, library};
use serde_json::{Value as V, json};

/// One tile of a review sheet: a compiled document to render at t = `time`.
pub struct Panel {
    pub label: &'static str,
    pub doc: V,
    pub time: f32,
    pub width: usize,
    pub height: usize,
}

fn compiled(mut doc: V, library: &Library) -> Result<V, String> {
    expand_with(&mut doc, library)?;
    crate::direction_3d::compile(&mut doc)?;
    Ok(doc)
}

/// Front, three quarters, side, back, walking and three actions.
pub fn model_sheet(name: &str, library: &Library) -> Result<Vec<Panel>, String> {
    let views: [(&str, f64, Option<&str>, f32); 8] = [
        ("frente", 0., None, 0.),
        ("tres cuartos", 38., None, 0.),
        ("perfil", 90., None, 0.),
        ("espalda", 180., None, 0.),
        ("caminando", 60., Some("walk"), 0.4),
        ("golpe", 0., Some("punch"), 0.5),
        ("salto", 0., Some("jump"), 0.55),
        ("caída", 0., Some("fall"), 0.99),
    ];
    // Objects and floating characters have no legs or arms: show only what they can do.
    let has = |key: &str| {
        library
            .models
            .get(name)
            .is_none_or(|d| d.get(key).is_some())
    };
    let (legs, arms) = (has("legs"), has("arms"));
    views
        .into_iter()
        .filter(|(_, _, op, _)| match op {
            Some("punch") => legs && arms,
            Some(_) => legs,
            None => true,
        })
        .map(|(label, yaw, op, time)| {
            let mut doc = json!({"v":2,"background":"#BFD4E6","ground":"#A3B090",
                "lighting":"studio","effects":{"calm":true},
                "performance":[{"id":"m","model":name,"keys":[[0,0,-1.05,0,1,yaw]]}],
                "direct":{"camera":{"from":{"fit":["m"]},"to":{"fit":["m"]}}}});
            if let Some(op) = op {
                doc["direct"]["actions"] = json!([{"op":op,"id":"m","to":[1.2,-1.05,0]}]);
                if op == "jump" || op == "fall" {
                    doc["direct"]["actions"] = json!([{"op":op,"id":"m"}]);
                }
            }
            Ok(Panel {
                label,
                doc: compiled(doc, library)?,
                time,
                width: 360,
                height: 480,
            })
        })
        .collect()
}

/// The set in 9:16 and 16:9 with a figure for scale.
pub fn set_sheet(name: &str, library: &Library) -> Result<Vec<Panel>, String> {
    [
        ("9:16", 450, 800, 1.1, 0.55),
        ("16:9", 800, 450, 0.85, 0.25),
    ]
    .into_iter()
    .map(|(label, width, height, zoom, y)| {
        let camera = json!({"target":[0,y,0],"zoom":zoom});
        let doc = json!({"v":2,
            "performance":[{"id":"figura","model":"classic","keys":[[0,0,-1.05,0,1,0]]}],
            "direct":{"set":name,"camera":{"from":camera,"to":camera}}});
        Ok(Panel {
            label,
            doc: compiled(doc, library)?,
            time: 0.,
            width,
            height,
        })
    })
    .collect()
}

/// Disconnected parts, separated limbs and covered faces.
pub fn lint_model(name: &str, library: &Library) -> Result<Vec<String>, String> {
    match library.models.get(name) {
        Some(def) => library::lint(name, def),
        None => Ok(vec![]),
    }
}
