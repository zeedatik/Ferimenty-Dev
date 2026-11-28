//! Siluetas construidas a partir de rasgos, con uniones definidas por la geometría.

use serde_json::{Value, json};

/// Perfiles reconocibles de objetos compuestos por una cabeza y un mango.
pub(super) fn handled_head(subject: &str) -> Option<&'static str> {
    use ferimenty_playbook::brief::fold;
    match fold(&subject.to_lowercase())
        .split(|c: char| !c.is_alphanumeric())
        .find(|word| !matches!(*word, "" | "el" | "la" | "un" | "una"))?
    {
        "cuchara" | "cucharas" | "cucharita" | "cucharitas" | "cucharilla" | "cucharon" => {
            Some("bowl")
        }
        "lupa" | "lupas" | "lupita" => Some("lens"),
        "sarten" | "sartenes" => Some("pan"),
        "espatula" | "espatulas" => Some("blade"),
        _ => None,
    }
}

pub(super) fn handled_object(head: &str, bent: bool, stain: Option<&str>) -> Option<String> {
    let (socket, face) = match head {
        "bowl" => (
            44,
            concat!(
                r#"<path d="M18 16 C28 4 46 10 53 28 C61 49 54 62 42 63 C28 64 16 50 13 35 C11 26 13 21 18 16Z" fill="var(--tok-gris)"/>"#,
                r#"<path d="M19 20 C27 12 42 17 49 32 C55 46 51 56 42 57 C31 59 21 49 17 35 C15 27 16 23 19 20Z" fill="var(--tok-celeste)" stroke="none"/>"#,
                r#"<path d="M20 31 Q21 20 30 20 M41 53 Q48 53 49 45" fill="none" stroke="var(--tok-blanco)" stroke-width="2.8"/>"#,
            ),
        ),
        "lens" => (
            44,
            concat!(
                r#"<circle cx="36" cy="34" r="22" fill="var(--tok-beige)"/><circle cx="36" cy="34" r="16.5" fill="var(--tok-celeste)"/>"#,
                r#"<path d="M25 34 Q25 26 33 24 M40 45 L44 42" fill="none" stroke="var(--tok-blanco)" stroke-width="2.5"/>"#,
            ),
        ),
        "pan" => (
            45,
            concat!(
                r#"<ellipse cx="34" cy="36" rx="26" ry="21" fill="var(--tok-marino)"/><ellipse cx="34" cy="32" rx="26" ry="20" fill="var(--tok-gris)"/>"#,
                r#"<ellipse cx="34" cy="32" rx="20" ry="14.5" fill="var(--tok-carbon)"/><path d="M17 29 Q22 20 33 20" fill="none" stroke="var(--tok-blanco)" stroke-width="2"/>"#,
            ),
        ),
        "blade" => (
            44,
            concat!(
                r#"<path d="M14 17 Q14 13 18 13 H47 Q52 13 53 18 L56 38 Q55 49 43 55 Q31 53 22 43Z" fill="var(--tok-gris)"/>"#,
                r#"<path d="M24 22 L30 36 M34 22 L40 36 M44 22 L49 35" stroke="var(--ink)" stroke-width="3.5"/>"#,
            ),
        ),
        _ => return None,
    };
    let grip = if bent {
        "C58 66 55 81 65 82 Q75 82 75 72 Q75 66 81 66 Q87 67 86 74 C85 90 74 96 63 92 C47 90 47 70 42 57"
    } else {
        "L79 83 Q84 89 79 94 Q74 98 69 92 L42 57"
    };
    let highlight = if bent {
        "M53 67 Q55 80 60 85"
    } else {
        "M53 60 L75 87"
    };
    let spot = stain.map_or_else(String::new, |token| {
        format!(
            r#"<path d="M29 36Q32 29 38 33Q42 35 42 40Q41 46 36 44Q31 43 29 36Z" fill="var(--tok-{token})" stroke="none"/><path d="M32 36Q34 33 37 35" fill="none" stroke="var(--tok-blanco)" stroke-width="1.5" opacity=".65"/>"#
        )
    });
    Some(format!(
        r#"<g stroke="var(--ink)" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M{socket} 48 L51 49 {grip}Z" fill="var(--tok-gris)"/><path d="{highlight}" fill="none" stroke="var(--tok-blanco)" stroke-width="1.8"/>{face}{spot}</g>"#
    ))
}

pub(super) fn recipe_layers(
    drawing: &Value,
    body: &str,
    detail: &str,
    line: &str,
) -> Option<Value> {
    let features = &drawing["features"];
    match drawing["recipe"].as_str()? {
        "quadruped" => {
            let muzzle = match features["muzzle"].as_str() {
                Some("bill") => {
                    json!({"shape":"polygon","xy":[22,46,8,48,5,55,13,60,26,56],"color":detail})
                }
                Some("long") => {
                    json!({"shape":"polygon","xy":[22,44,7,48,8,58,26,56],"color":body})
                }
                _ => json!({"shape":"ellipse","xy":[19,53,10,7],"color":detail}),
            };
            let tail = match features["tail"].as_str() {
                Some("paddle") => {
                    json!({"shape":"polygon","xy":[69,53,86,44,94,48,97,58,87,65,71,64],"color":detail})
                }
                Some("long") => {
                    json!({"shape":"polygon","xy":[70,52,83,46,94,32,97,35,88,55,73,59],"color":body})
                }
                _ => json!({"shape":"ellipse","xy":[78,54,9,6],"color":body}),
            };
            let mut layers = json!([
                tail,
                {"shape":"ellipse","xy":[49,57,29,15],"color":body},
                {"shape":"ellipse","xy":[27,48,13,12],"color":body},
                {"shape":"ellipse","xy":[35,68,9,5],"color":detail},
                {"shape":"ellipse","xy":[44,66,7,4],"color":detail},
                {"shape":"ellipse","xy":[61,68,8,5],"color":detail},
                {"shape":"ellipse","xy":[70,65,7,4],"color":detail},
                muzzle,
                {"shape":"ellipse","xy":[24,44,3,3],"color":line}
            ]);
            if features["ears"].as_bool() == Some(true) {
                layers.as_array_mut()?.insert(
                    2,
                    json!({"shape":"ellipse","xy":[31,36,5,8],"color":detail}),
                );
            }
            Some(layers)
        }
        "horn-base" => {
            let mut layers = json!([
                {"shape":"rect","xy":[12,69,70,19],"color":body},
                {"shape":"polygon","xy":[12,69,25,60,81,60,82,69],"color":detail},
                {"shape":"rect","xy":[15,80,64,4],"color":line},
                {"shape":"polygon","xy":[62,65,69,64,74,48,68,42,62,49],"color":detail},
                {"shape":"polygon","xy":[70,50,58,48,46,39,25,32,38,13,64,31,74,41],"color":detail},
                {"shape":"ellipse","xy":[31,23,15,12],"color":detail},
                {"shape":"ellipse","xy":[30,23,10,8],"color":line},
                {"shape":"ellipse","xy":[29,23,4,4],"color":body}
            ]);
            if features["disc"].as_bool() == Some(true) {
                layers
                    .as_array_mut()?
                    .insert(2, json!({"shape":"ellipse","xy":[42,65,21,4],"color":line}));
                layers.as_array_mut()?.insert(
                    3,
                    json!({"shape":"ellipse","xy":[42,65,5,2],"color":detail}),
                );
            }
            Some(layers)
        }
        "appliance" => Some(json!([
            {"shape":"rect","xy":[13,22,74,55],"color":body},
            {"shape":"rect","xy":[19,39,62,32],"color":line},
            {"shape":"rect","xy":[23,45,54,22],"color":detail},
            {"shape":"rect","xy":[28,41,44,3],"color":body},
            {"shape":"ellipse","xy":[28,30,4,4],"color":detail},
            {"shape":"ellipse","xy":[40,30,4,4],"color":detail},
            {"shape":"rect","xy":[62,28,14,5],"color":line},
            {"shape":"rect","xy":[18,76,9,5],"color":line},
            {"shape":"rect","xy":[73,76,9,5],"color":line}
        ])),
        _ => None,
    }
}
