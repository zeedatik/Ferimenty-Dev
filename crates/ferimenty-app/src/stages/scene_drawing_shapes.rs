//! Siluetas construidas a partir de rasgos, con uniones definidas por la geometría.

use serde_json::{Value, json};

pub(super) fn obstructed_action(verb: &str) -> bool {
    let verb = ferimenty_playbook::brief::fold(&verb.to_lowercase());
    if verb
        .split_whitespace()
        .any(|word| matches!(word, "no" | "sin"))
    {
        return false;
    }
    verb.split_whitespace().any(|word| {
        ["atasc", "bloque", "obstru", "atravesad", "tapon"]
            .iter()
            .any(|prefix| word.starts_with(prefix))
    })
}

/// Usa la geometría compartida cuando la voz confirma un recorrido y la forma del obstáculo.
pub(super) fn grounded_route(narration: &str, moment: &str, verb: &str) -> Option<Value> {
    if !obstructed_action(verb) {
        return None;
    }
    use ferimenty_playbook::brief::fold;
    let narration = fold(&narration.to_lowercase());
    let moment = fold(&moment.to_lowercase());
    let mentions = |text: &str, terms: &[&str]| {
        text.split(|c: char| !c.is_alphanumeric())
            .any(|word| terms.contains(&word))
    };
    if !mentions(
        &narration,
        &[
            "canal",
            "canaleta",
            "rampa",
            "riel",
            "rieles",
            "carril",
            "pista",
            "pasillo",
            "carretera",
            "sendero",
            "recorrido",
            "conducto",
            "via",
            "cinta",
        ],
    ) {
        return None;
    }
    let obstacles = [
        (&["rama", "ramas"][..], "branches", "beige-d"),
        (&["caja", "cajas"][..], "box", "naranja-d"),
        (
            &["barra", "varilla", "travesano", "tubo"][..],
            "bar",
            "naranja",
        ),
        (&["piedra", "roca", "bola", "balon"][..], "round", "gris"),
    ];
    let mut available = obstacles
        .into_iter()
        .filter(|(terms, _, _)| mentions(&narration, terms));
    let obstacle = available
        .clone()
        .find(|(terms, _, _)| mentions(&moment, terms))
        .or_else(|| {
            let only = available.next()?;
            available.next().is_none().then_some(only)
        })?;
    let body = if mentions(&narration, &["metal", "metalica", "metalico", "asfalto"]) {
        "gris"
    } else if mentions(&narration, &["agua", "riego", "rio"]) {
        "celeste"
    } else if mentions(&narration, &["seco", "seca", "tierra", "arena"]) {
        "beige"
    } else {
        "blanco-d"
    };
    Some(json!({
        "recipe":"obstructed-route",
        "features":{"obstacle":obstacle.1},
        "body":body,
        "detail":obstacle.2,
        "layers":[]
    }))
}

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

pub(super) const ENTITY_TEMPLATES: [&str; 4] = ["quadruped", "aircraft", "boat", "cephalopod"];

/// La selección y los colores son datos. Las dimensiones, partes y uniones vienen del código.
pub(super) fn entity_template_layers(
    drawing: &Value,
    body: &str,
    detail: &str,
    line: &str,
) -> Option<Value> {
    let ellipse = |xy: [u8; 4], color: &str| json!({"shape":"ellipse","xy":xy,"color":color});
    let polygon = |xy: &[u8], color: &str| json!({"shape":"polygon","xy":xy,"color":color});
    let stroke = |xy: &[u8], width: u8, color: &str| json!({"shape":"line","xy":xy,"width":width,"color":color});
    let layers = match drawing["template"].as_str()? {
        "quadruped" => {
            return recipe_layers(
                &json!({"recipe":"quadruped","features":drawing["features"]}),
                body,
                detail,
                line,
            );
        }
        // En planta, alas y estabilizador tienen posiciones distintas sobre el fuselaje.
        "aircraft" => vec![
            polygon(
                &[
                    38, 48, 8, 74, 11, 81, 46, 65, 54, 65, 89, 81, 92, 74, 62, 48,
                ],
                detail,
            ),
            polygon(
                &[
                    46, 69, 28, 87, 32, 92, 48, 84, 52, 84, 68, 92, 72, 87, 54, 69,
                ],
                detail,
            ),
            polygon(
                &[
                    50, 9, 56, 19, 59, 39, 56, 81, 50, 91, 44, 81, 41, 39, 44, 19,
                ],
                body,
            ),
            ellipse([50, 27, 4, 7], line),
            ellipse([28, 63, 4, 8], body),
            ellipse([72, 63, 4, 8], body),
        ],
        "boat" => vec![
            stroke(&[49, 17, 49, 71], 4, line),
            polygon(&[45, 20, 17, 62, 45, 62], body),
            polygon(&[54, 28, 78, 64, 54, 64], detail),
            polygon(&[10, 69, 91, 69, 75, 86, 24, 86], body),
            stroke(&[22, 74, 78, 74], 2, detail),
        ],
        "cephalopod" => {
            let mut layers = [
                &[36, 51, 28, 63, 15, 66, 10, 57][..],
                &[40, 54, 30, 72, 16, 80, 8, 72],
                &[43, 54, 40, 76, 29, 88, 22, 84],
                &[47, 56, 47, 77, 43, 90, 37, 93],
                &[53, 56, 54, 76, 60, 86, 66, 88],
                &[57, 54, 63, 72, 74, 88, 81, 83],
                &[60, 53, 70, 68, 84, 78, 91, 70],
                &[64, 50, 76, 61, 88, 65, 92, 56],
            ]
            .into_iter()
            .map(|arm| stroke(arm, 7, body))
            .collect::<Vec<_>>();
            layers.extend([
                ellipse([50, 36, 22, 25], body),
                ellipse([42, 44, 5, 6], detail),
                ellipse([58, 44, 5, 6], detail),
                ellipse([42, 44, 2, 3], line),
                ellipse([58, 44, 2, 3], line),
            ]);
            layers
        }
        _ => return None,
    };
    Some(Value::Array(layers))
}

pub(super) fn recipe_layers(
    drawing: &Value,
    body: &str,
    detail: &str,
    line: &str,
) -> Option<Value> {
    let features = &drawing["features"];
    match drawing["recipe"].as_str()? {
        "obstructed-route" => {
            let obstacle = match features["obstacle"].as_str()? {
                "branches" => vec![
                    json!({"shape":"line","xy":[14,60,42,54,79,42],"width":5,"color":detail}),
                    json!({"shape":"line","xy":[27,43,46,54,75,62],"width":4,"color":detail}),
                    json!({"shape":"line","xy":[47,52,58,51,66,42],"width":2,"color":detail}),
                ],
                "box" => vec![
                    json!({"shape":"polygon","xy":[25,40,41,31,73,37,61,47,61,65,25,58],"color":detail}),
                    json!({"shape":"polygon","xy":[61,47,73,37,73,56,61,65],"color":line}),
                    json!({"shape":"line","xy":[25,40,61,47,73,37],"width":2,"color":line}),
                ],
                "bar" => vec![
                    json!({"shape":"polygon","xy":[17,52,76,40,84,45,83,50,20,63],"color":detail}),
                    json!({"shape":"line","xy":[20,60,82,48],"width":2,"color":line}),
                ],
                "round" => vec![
                    json!({"shape":"ellipse","xy":[49,50,23,15],"color":detail}),
                    json!({"shape":"curve-line","xy":[33,49,47,60,64,51],"width":2,"color":line}),
                ],
                _ => return None,
            };
            let mut layers = vec![
                json!({"shape":"strip","xy":[12,39,66,53,23,76,88,6,89],"color":line}),
                json!({"shape":"strip","xy":[15,43,62,53,29,70,85,15,81],"color":body}),
                json!({"shape":"line","xy":[44,19,36,38],"width":2,"color":line}),
                json!({"shape":"line","xy":[27,67,21,80],"width":2,"color":line}),
            ];
            layers.extend(obstacle);
            Some(json!(layers))
        }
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
        "suspended-oval" => Some(json!([
            {"shape":"ellipse","xy":[50,59,44,16],"color":line},
            {"shape":"ellipse","xy":[50,56,41,14],"color":body},
            {"shape":"ellipse","xy":[50,43,24,19],"color":detail},
            {"shape":"curve-line","xy":[34,41,39,30,53,30],"width":3,"color":"blanco"},
            {"shape":"ellipse","xy":[50,57,38,6],"color":body},
            {"shape":"ellipse","xy":[28,60,4,3],"color":detail},
            {"shape":"ellipse","xy":[50,64,4,3],"color":detail},
            {"shape":"ellipse","xy":[72,60,4,3],"color":detail}
        ])),
        "draped-silhouette" => Some(json!([
            {"shape":"curve","xy":[20,78,12,59,24,38,27,15,50,13,72,15,75,38,86,57,81,79,70,86,62,73,56,66,50,79,41,94,35,75,32,69,20,78],"color":body},
            {"shape":"curve-line","xy":[28,48,30,27,47,23],"width":3,"color":detail},
            {"shape":"curve","xy":[23,67,34,53,37,46,36,59,32,68,26,77,22,78],"color":detail},
            {"shape":"ellipse","xy":[43,41,4,5],"color":line},
            {"shape":"ellipse","xy":[58,41,4,5],"color":line}
        ])),
        "frontal-creature" => {
            let eyes = features["eyes"].as_u64().unwrap_or(2).min(5);
            let horns = features["horns"].as_bool().unwrap_or(false);
            let mut layers = Vec::new();
            if horns {
                layers.extend([
                    json!({"shape":"curve","xy":[22,40,7,31,12,15,14,24,32,29,31,39,22,40],"color":detail}),
                    json!({"shape":"curve","xy":[78,40,93,31,88,15,86,24,68,29,69,39,78,40],"color":detail}),
                ]);
            }
            layers.extend([
                json!({"shape":"curve","xy":[13,64,10,43,27,30,50,18,73,30,89,44,87,64,89,79,72,81,65,94,56,83,50,79,44,83,35,94,28,81,11,79,13,64],"color":body}),
                json!({"shape":"curve-line","xy":[23,51,25,38,42,35],"width":4,"color":detail}),
                json!({"shape":"curve","xy":[32,65,50,60,68,63,60,77,50,76,39,75,32,65],"color":line}),
            ]);
            for i in 0..eyes {
                let x = if eyes == 1 {
                    50
                } else {
                    30 + 40 * i / (eyes - 1)
                };
                let radius = if eyes > 3 { 5 } else { 7 };
                layers.push(json!({"shape":"ellipse","xy":[x,49,radius,7],"color":"blanco"}));
                layers.push(json!({"shape":"ellipse","xy":[x,50,3,4],"color":line}));
            }
            Some(json!(layers))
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
