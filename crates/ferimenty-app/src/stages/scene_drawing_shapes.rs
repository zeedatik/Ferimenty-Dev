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

/// Exige un recorrido físico en la voz y una obstrucción en la acción.
pub(super) fn route_context(narration: &str, verb: &str) -> bool {
    if !obstructed_action(verb) {
        return false;
    }
    use ferimenty_playbook::brief::fold;
    let narration = fold(&narration.to_lowercase());
    narration.split(|c: char| !c.is_alphanumeric()).any(|word| {
        [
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
        ]
        .contains(&word)
    })
}

pub(super) fn grounded_route(narration: &str, moment: &str, verb: &str) -> Option<Value> {
    if !route_context(narration, verb) {
        return None;
    }
    use ferimenty_playbook::brief::fold;
    let narration = fold(&narration.to_lowercase());
    let moment = fold(&moment.to_lowercase());
    let mentions = |text: &str, terms: &[&str]| {
        text.split(|c: char| !c.is_alphanumeric())
            .any(|word| terms.contains(&word))
    };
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

#[cfg(test)]
pub(super) const ENTITY_TEMPLATES: [&str; 24] = [
    "whale",
    "dolphin",
    "elephant",
    "snake",
    "skateboard",
    "bicycle",
    "butterfly",
    "giraffe",
    "quadruped",
    "aircraft",
    "boat",
    "cephalopod",
    "pangolin",
    "axolotl",
    "turtle",
    "keyboard",
    "building",
    "amphibian",
    "fish",
    "bird",
    "vehicle",
    "machine",
    "instrument",
    "insect",
];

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
    let curve = |xy: &[u8], color: &str| json!({"shape":"curve","xy":xy,"color":color});
    let arc = |xy: &[u8], width: u8, color: &str| json!({"shape":"curve-line","xy":xy,"width":width,"color":color});
    let layers = match drawing["template"].as_str()? {
        "dolphin" => vec![
            curve(&[43, 39, 53, 21, 66, 22, 57, 30, 60, 41], body),
            curve(
                &[
                    79, 54, 92, 51, 97, 60, 89, 60, 85, 63, 86, 73, 80, 78, 80, 68, 75, 63,
                ],
                body,
            ),
            curve(
                &[
                    4, 51, 8, 48, 15, 47, 29, 25, 58, 35, 77, 41, 84, 63, 69, 50, 53, 51, 30, 63,
                    8, 55, 3, 54, 4, 51,
                ],
                body,
            ),
            curve(
                &[
                    10, 54, 30, 54, 42, 49, 60, 43, 73, 53, 57, 49, 46, 55, 26, 61, 10, 54,
                ],
                detail,
            ),
            curve(&[35, 49, 43, 52, 51, 68, 38, 64, 32, 54], body),
            ellipse([23, 46, 2, 2], line),
            arc(&[8, 53, 17, 54, 21, 51], 1, line),
        ],
        "whale" => vec![
            curve(
                &[
                    72, 54, 83, 47, 80, 34, 72, 40, 64, 27, 79, 25, 85, 32, 89, 24, 98, 23, 98, 39,
                    87, 39, 87, 60, 73, 68,
                ],
                body,
            ),
            curve(
                &[
                    5, 50, 5, 32, 28, 32, 47, 29, 64, 49, 71, 55, 81, 49, 80, 76, 42, 77, 6, 78, 5,
                    50,
                ],
                body,
            ),
            curve(
                &[
                    7, 59, 20, 65, 35, 61, 45, 74, 68, 70, 56, 78, 33, 76, 12, 74, 7, 59,
                ],
                detail,
            ),
            arc(&[9, 59, 20, 64, 34, 60], 2, line),
            ellipse([26, 51, 2, 2], line),
            curve(&[40, 57, 55, 56, 62, 68, 47, 69, 40, 57], body),
            arc(&[34, 26, 32, 14, 23, 16], 3, body),
            arc(&[38, 26, 43, 12, 50, 17], 3, body),
        ],
        "snake" => vec![
            curve(
                &[
                    3, 79, 14, 80, 26, 68, 47, 53, 67, 66, 79, 75, 84, 68, 91, 58, 68, 55, 40, 52,
                    40, 34, 51, 26, 70, 40, 99, 43, 96, 67, 94, 91, 65, 82, 43, 68, 29, 77, 17, 86,
                    3, 79,
                ],
                body,
            ),
            curve(
                &[21, 29, 29, 12, 50, 19, 65, 28, 49, 37, 30, 43, 21, 29],
                body,
            ),
            arc(&[23, 32, 35, 38, 44, 32], 2, detail),
            stroke(&[24, 31, 13, 32, 7, 29], 2, line),
            stroke(&[13, 32, 8, 36], 2, line),
            ellipse([35, 25, 3, 3], line),
            arc(&[57, 44, 63, 46, 67, 46], 3, detail),
            arc(&[81, 50, 87, 53, 88, 60], 3, detail),
            arc(&[45, 69, 52, 68, 57, 71], 3, detail),
        ],
        "elephant" => vec![
            arc(&[82, 41, 95, 48, 92, 68], 3, body),
            stroke(&[92, 66, 94, 71], 4, line),
            polygon(&[37, 51, 51, 50, 48, 87, 37, 87], detail),
            polygon(&[61, 54, 76, 55, 74, 87, 63, 87], detail),
            curve(
                &[
                    29, 43, 29, 20, 58, 20, 90, 18, 87, 52, 85, 66, 87, 88, 75, 88, 73, 64, 57, 72,
                    45, 65, 43, 78, 43, 89, 29, 89, 31, 60, 29, 54, 29, 43,
                ],
                body,
            ),
            ellipse([32, 39, 20, 20], body),
            arc(&[19, 42, 18, 55, 17, 69, 16, 81, 7, 73], 9, body),
            curve(&[24, 53, 20, 65, 10, 61, 17, 71, 30, 55], detail),
            curve(
                &[32, 30, 42, 11, 58, 24, 68, 40, 47, 58, 32, 54, 32, 30],
                detail,
            ),
            arc(&[39, 30, 49, 23, 54, 31], 2, body),
            ellipse([23, 39, 2, 2], line),
            stroke(&[31, 86, 40, 86], 2, detail),
            stroke(&[76, 86, 85, 86], 2, detail),
        ],
        "pangolin" => {
            let mut layers = vec![
                polygon(
                    &[
                        4, 68, 16, 50, 26, 39, 39, 29, 51, 26, 62, 30, 73, 42, 81, 54, 90, 61, 98,
                        63, 94, 68, 83, 67, 65, 59, 48, 62, 24, 61, 12, 70,
                    ],
                    body,
                ),
                stroke(&[36, 57, 37, 67, 32, 70], 4, detail),
                stroke(&[54, 57, 58, 64, 55, 69], 4, detail),
                stroke(&[31, 56, 27, 72, 21, 75], 6, body),
                stroke(&[57, 56, 65, 72, 59, 76], 6, body),
                ellipse([19, 58, 2, 2], line),
            ];
            for (x, y) in [
                (29, 45),
                (40, 38),
                (51, 35),
                (62, 39),
                (35, 53),
                (47, 48),
                (59, 50),
                (71, 52),
                (79, 58),
            ] {
                layers.push(polygon(&[x - 5, y, x + 5, y, x + 7, y + 9], detail));
            }
            layers
        }
        "axolotl" => vec![
            polygon(
                &[43, 52, 59, 45, 76, 44, 95, 28, 88, 53, 66, 65, 46, 64],
                body,
            ),
            stroke(&[49, 59, 57, 73, 65, 70], 4, body),
            stroke(&[33, 57, 34, 72, 26, 75], 4, body),
            stroke(&[25, 47, 12, 36, 7, 22], 5, detail),
            stroke(&[24, 49, 9, 44, 3, 36], 5, detail),
            stroke(&[25, 51, 12, 55, 4, 51], 5, detail),
            stroke(&[38, 44, 43, 27, 41, 16], 5, detail),
            stroke(&[39, 47, 51, 34, 52, 23], 5, detail),
            stroke(&[40, 50, 54, 44, 60, 35], 5, detail),
            stroke(&[6, 29, 11, 34, 11, 25], 2, detail),
            stroke(&[3, 41, 10, 44, 9, 37], 2, detail),
            stroke(&[37, 21, 42, 26, 46, 18], 2, detail),
            stroke(&[49, 27, 51, 32, 57, 26], 2, detail),
            ellipse([49, 55, 17, 9], body),
            ellipse([33, 52, 19, 12], body),
            ellipse([24, 50, 2, 2], line),
            ellipse([39, 49, 2, 2], line),
        ],
        "turtle" => vec![
            stroke(&[35, 60, 26, 74, 19, 74], 6, detail),
            stroke(&[61, 60, 69, 73, 79, 71], 6, detail),
            ellipse([23, 49, 13, 9], body),
            ellipse([16, 47, 2, 2], line),
            ellipse([54, 50, 29, 20], body),
            polygon(&[36, 45, 46, 35, 58, 34, 66, 46, 58, 55, 42, 55], detail),
            polygon(&[61, 56, 69, 47, 77, 48, 75, 58, 67, 63], detail),
        ],
        "keyboard" => {
            let mut layers = vec![
                polygon(&[13, 24, 86, 24, 89, 65, 10, 65], body),
                polygon(&[17, 46, 82, 46, 85, 57, 14, 57], detail),
                stroke(&[21, 63, 18, 82], 5, line),
                stroke(&[80, 63, 83, 82], 5, line),
            ];
            for x in [22, 29, 42, 49, 56, 68, 75] {
                layers.push(stroke(&[x, 46, x, 52], 3, line));
            }
            layers
        }
        "building" => {
            let mut layers = vec![
                polygon(&[23, 24, 77, 24, 77, 86, 23, 86], body),
                polygon(&[18, 22, 50, 10, 82, 22, 82, 27, 18, 27], detail),
                polygon(&[43, 68, 57, 68, 57, 86, 43, 86], line),
            ];
            for y in [35, 53] {
                for x in [30, 46, 62] {
                    layers.push(polygon(&[x, y, x + 8, y, x + 8, y + 8, x, y + 8], detail));
                }
            }
            layers
        }
        "amphibian" => vec![
            ellipse([51, 55, 25, 17], body),
            ellipse([30, 43, 18, 14], body),
            ellipse([23, 32, 6, 6], detail),
            ellipse([23, 32, 2, 2], line),
            stroke(&[62, 56, 81, 68, 65, 81, 87, 80], 7, body),
            stroke(&[34, 54, 28, 69, 15, 72], 5, body),
        ],
        "fish" => vec![
            polygon(&[58, 48, 90, 25, 85, 73], detail),
            polygon(&[32, 42, 47, 18, 61, 47], detail),
            ellipse([45, 52, 30, 18], body),
            ellipse([26, 47, 3, 3], line),
        ],
        "bird" => vec![
            stroke(&[42, 61, 38, 78, 29, 79], 3, line),
            stroke(&[54, 62, 51, 80, 44, 82], 3, line),
            polygon(&[36, 47, 7, 32, 23, 60, 45, 66], body),
            ellipse([47, 52, 22, 16], body),
            ellipse([65, 35, 12, 13], body),
            polygon(&[75, 33, 91, 38, 75, 42], detail),
            ellipse([67, 32, 2, 2], line),
            polygon(&[56, 47, 27, 45, 42, 59], detail),
        ],
        "bicycle" => {
            let ring = |cx: f32, cy: f32, r: f32| {
                let points: Vec<u8> = (0..=16)
                    .flat_map(|i| {
                        let a = i as f32 * std::f32::consts::TAU / 16.0;
                        [
                            (cx + r * a.cos()).round() as u8,
                            (cy + r * a.sin()).round() as u8,
                        ]
                    })
                    .collect();
                stroke(&points, 3, detail)
            };
            vec![
                ring(24.0, 68.0, 17.0),
                ring(76.0, 68.0, 17.0),
                stroke(&[24, 68, 40, 40], 4, body),
                stroke(&[40, 40, 66, 40], 4, body),
                stroke(&[40, 40, 46, 68], 4, body),
                stroke(&[46, 68, 66, 40], 4, body),
                stroke(&[66, 40, 76, 68], 4, body),
                stroke(&[24, 68, 46, 68], 4, body),
                stroke(&[66, 40, 64, 30, 73, 30], 3, detail),
                stroke(&[33, 36, 45, 36], 5, detail),
                ellipse([46, 68, 3, 3], detail),
            ]
        }
        // Una tabla plana es demasiado baja para el tamaño mínimo del sujeto: se dibuja en perspectiva, con
        // la cubierta inclinada hacia quien mira y las ruedas grandes.
        "skateboard" => vec![
            polygon(&[14, 38, 86, 38, 96, 54, 4, 54], body),
            polygon(&[4, 54, 96, 54, 92, 61, 8, 61], detail),
            ellipse([22, 78, 12, 12], line),
            ellipse([78, 78, 12, 12], line),
            ellipse([22, 78, 5, 5], detail),
            ellipse([78, 78, 5, 5], detail),
            stroke(&[22, 66, 22, 61], 4, line),
            stroke(&[78, 66, 78, 61], 4, line),
        ],
        "butterfly" => vec![
            polygon(&[48, 46, 20, 12, 7, 30, 13, 49, 48, 53], body),
            polygon(&[52, 46, 80, 12, 93, 30, 87, 49, 52, 53], body),
            polygon(&[48, 53, 15, 57, 19, 77, 36, 82, 48, 62], body),
            polygon(&[52, 53, 85, 57, 81, 77, 64, 82, 52, 62], body),
            ellipse([22, 30, 5, 5], detail),
            ellipse([78, 30, 5, 5], detail),
            ellipse([29, 69, 4, 4], detail),
            ellipse([71, 69, 4, 4], detail),
            ellipse([50, 52, 3, 18], line),
            stroke(&[49, 36, 41, 22], 2, line),
            stroke(&[51, 36, 59, 22], 2, line),
        ],
        "giraffe" => vec![
            stroke(&[26, 64, 25, 90], 5, body),
            stroke(&[35, 66, 35, 90], 5, body),
            stroke(&[52, 66, 52, 90], 5, body),
            stroke(&[61, 64, 62, 90], 5, body),
            ellipse([43, 56, 24, 13], body),
            polygon(&[57, 52, 64, 20, 73, 22, 68, 58], body),
            ellipse([75, 17, 9, 5], body),
            stroke(&[72, 13, 71, 6], 2, detail),
            stroke(&[78, 13, 80, 6], 2, detail),
            ellipse([79, 16, 1, 1], line),
            stroke(&[19, 52, 11, 66], 2, detail),
            ellipse([34, 52, 4, 4], detail),
            ellipse([46, 59, 4, 4], detail),
            ellipse([54, 52, 3, 3], detail),
            ellipse([65, 38, 3, 4], detail),
            ellipse([68, 28, 2, 3], detail),
        ],
        "vehicle" => vec![
            polygon(
                &[9, 50, 29, 45, 41, 26, 65, 26, 78, 45, 91, 49, 93, 68, 7, 68],
                body,
            ),
            polygon(&[36, 45, 45, 31, 61, 31, 71, 45], detail),
            ellipse([26, 68, 11, 11], line),
            ellipse([75, 68, 11, 11], line),
            ellipse([26, 68, 5, 5], body),
            ellipse([75, 68, 5, 5], body),
        ],
        "machine" => vec![
            polygon(&[30, 36, 70, 36, 70, 73, 30, 73], body),
            polygon(&[34, 13, 66, 13, 66, 33, 34, 33], body),
            ellipse([43, 23, 3, 3], detail),
            ellipse([57, 23, 3, 3], detail),
            stroke(&[30, 41, 18, 52, 16, 66], 6, detail),
            stroke(&[70, 41, 83, 51, 89, 42], 6, detail),
            stroke(&[39, 73, 36, 88, 28, 88], 6, detail),
            stroke(&[60, 73, 64, 88, 73, 88], 6, detail),
        ],
        "instrument" => vec![
            ellipse([38, 69, 21, 19], body),
            ellipse([46, 54, 14, 13], body),
            stroke(&[46, 58, 73, 22], 7, body),
            polygon(&[68, 24, 74, 11, 83, 14, 77, 29], detail),
            ellipse([42, 62, 6, 6], line),
            stroke(&[34, 73, 73, 21], 1, detail),
        ],
        "insect" => {
            let mut layers = Vec::new();
            for x in [33, 48, 64] {
                layers.push(stroke(&[x, 47, x - 5, 31, x + 1, 19], 3, detail));
                layers.push(stroke(&[x, 53, x + 6, 67, x + 1, 81], 3, detail));
            }
            layers.extend([
                ellipse([30, 50, 18, 12], body),
                ellipse([53, 50, 10, 9], body),
                ellipse([71, 48, 10, 10], body),
                stroke(&[75, 42, 84, 27, 93, 25], 2, detail),
                stroke(&[78, 44, 91, 36, 96, 36], 2, detail),
                ellipse([76, 46, 2, 2], line),
            ]);
            layers
        }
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
