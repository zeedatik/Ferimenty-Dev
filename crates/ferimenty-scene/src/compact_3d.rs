//! Shared by the application and the standalone renderer. Input must be a validated base design.
use serde_json::{Value, json};

pub fn plan(script: &Value, d: &Value) -> Value {
    let sets = d["sets"].as_array().expect("validated sets");
    let mut sites = vec![];
    let mut shots = vec![];
    let looks = ["left", "right"].map(|key| match d[key]["anatomy"]["kind"].as_str() {
        Some("human") => "explorer",
        Some("bird") => "feathers",
        Some("quadruped") => "fur",
        Some("dragon") => "scales",
        _ => "plain",
    });
    for set in sets {
        let forest = set["landmark"] == "pines";
        let road = if forest {
            "trail"
        } else if set["landmark"] == "palms" {
            "timber"
        } else {
            "stone"
        };
        sites.push(json!({"road":road,"buildings":[{"kind":if forest{"oak"}else{"lantern"},"color":set["accent"],"x":-180}]}));
    }
    let mut place = 0;
    let mut positions = [0; 6];
    let mut history = Vec::new();
    for (i, beat) in script["beats"]
        .as_array()
        .expect("validated beats")
        .iter()
        .enumerate()
    {
        let line = beat.as_str().unwrap_or_default().to_lowercase();
        let words: Vec<_> = line.split(|c: char| !c.is_alphanumeric()).collect();
        let has = |tokens: &[&str]| tokens.iter().any(|t| words.contains(t));
        let back = line.contains("de vuelta")
            || has(&[
                "regresaron",
                "regresó",
                "regreso",
                "volvieron",
                "volvió",
                "back",
                "returned",
            ]);
        let old = place;
        if let Some(first) = sets.iter().position(|s| s["from"] == i) {
            if first != place {
                history.push(place);
            }
            place = first;
        } else if back {
            let destination = sets
                .iter()
                .enumerate()
                .filter(|(_, s)| s["from"].as_u64().is_some_and(|k| k < i as u64))
                .find(|(_, s)| match s["landmark"].as_str() {
                    Some("pines") => has(&["pinos", "bosque", "forest"]),
                    Some("palms") => has(&["playa", "beach"]),
                    Some("mountains") => has(&["montaña", "montañas", "mountains"]),
                    Some("dome") => has(&["observatorio", "observatory"]),
                    _ => false,
                })
                .map(|(id, _)| id);
            if let Some(next) = destination.or_else(|| history.last().copied())
                && next != place
            {
                history.push(place);
                place = next;
            }
        }
        let walk = has(&[
            "caminó",
            "caminaron",
            "caminan",
            "camina",
            "cruzaron",
            "cruzó",
            "recorrieron",
            "avanzaron",
            "avanzó",
            "walked",
            "crossed",
        ]) || back;
        let advance = if has(&["no", "nunca", "never", "not"]) || !walk {
            0
        } else if back {
            -150
        } else {
            150
        };
        let x = positions[place];
        positions[place] += advance;
        let buildings = sites[place]["buildings"].as_array_mut().unwrap();
        for (kind, labels, color) in [
            ("arch", &["arco", "arch"][..], "#886451"),
            ("mill", &["molino", "mill"], "#a34f37"),
            ("cottage", &["pueblo", "casa", "village"], "#af653f"),
            ("lantern", &["farol", "lantern"], "#54435d"),
        ] {
            if has(labels) && !buildings.iter().any(|b| b["kind"] == kind) {
                let offset = match kind {
                    "arch" => 130,
                    "mill" => 0,
                    _ => 190,
                };
                buildings.push(json!({"kind":kind,"x":(x+offset).clamp(-900,900),"color":color}));
            }
        }
        let camera = if i == 0 || old != place {
            "wide"
        } else if advance != 0 {
            "track"
        } else {
            "push"
        };
        let transition = if old == place {
            "cut"
        } else if back {
            "dissolve"
        } else {
            "wipe"
        };
        shots
            .push(json!({"place":place,"advance":advance,"camera":camera,"transition":transition}));
    }
    json!({"looks":looks,"sites":sites,"shots":shots})
}
