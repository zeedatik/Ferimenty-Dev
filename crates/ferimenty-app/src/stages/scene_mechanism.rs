//! Composición de un cierre con bisagra, con el mismo encuadre para cada estado.

use ferimenty_domain::{Fragment, VisualSplit};
use ferimenty_playbook::brief::fold;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Closure {
    Open,
    Closed,
    Blocked,
}

fn terms(text: &str) -> Vec<String> {
    fold(&text.to_lowercase())
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

fn has(words: &[String], choices: &[&str]) -> bool {
    words.iter().any(|word| choices.contains(&word.as_str()))
}

fn closure_states(words: &[String]) -> impl Iterator<Item = (usize, Closure)> + '_ {
    words.iter().enumerate().filter_map(|(index, word)| {
        let before = &words[index.saturating_sub(2)..index];
        let state = match word.as_str() {
            "abierta" | "abierto" | "abre" | "abrio" | "abren" if !has(before, &["no"]) => {
                Closure::Open
            }
            "cerrada" | "cerrado" | "cierra" | "cerro" | "cierran"
                if !has(before, &["no", "casi"]) =>
            {
                Closure::Closed
            }
            "cerrada" | "cerrado" | "cierra" | "cerro" if has(before, &["casi"]) => {
                Closure::Blocked
            }
            _ => return None,
        };
        Some((index, state))
    })
}

fn has_leaf(words: &[String]) -> bool {
    leaf(words).is_some()
}

fn leaf(words: &[String]) -> Option<&str> {
    words.iter().map(String::as_str).find(|word| {
        matches!(
            *word,
            "puerta" | "porton" | "compuerta" | "tapa" | "escotilla" | "ventana"
        )
    })
}

/// Usa la pausa entre dos cláusulas que narran estados opuestos del mismo tipo de cierre.
pub(super) fn closure_split(narration: &str) -> Option<VisualSplit> {
    let spoken: Vec<_> = narration.split_whitespace().collect();
    if spoken.len() < 10 {
        return None;
    }
    for after_word in 5..=spoken.len() - 5 {
        let pause = spoken[after_word - 1].trim_end_matches(['»', '"', '”']);
        if !pause.ends_with(['.', ';', ',', ':']) {
            continue;
        }
        let before = spoken[..after_word].join(" ");
        let after = spoken[after_word..].join(" ");
        let left = terms(&before);
        let right = terms(&after);
        if let Some(first_leaf) = leaf(&left)
            && leaf(&right).is_none_or(|next_leaf| next_leaf == first_leaf)
            && let Some((_, first)) = closure_states(&left).last()
            && let Some((_, second)) = closure_states(&right).next()
            && first != second
        {
            return Some(VisualSplit {
                after_word,
                before,
                after,
                scene_after: None,
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paired_states_keep_the_narration_and_same_subject() {
        let spoken =
            "La escotilla de carga estaba abierta. Luego la cerró para detener la corriente.";
        let split = closure_split(spoken).unwrap();
        assert_eq!(split.after_word, 6);
        assert!(
            closure_split(
                "La ventana del taller estaba abierta. Luego la puerta del patio se cerró."
            )
            .is_none()
        );
        assert!(
            closure_split(
                "La escotilla de carga estaba abierta. Pese al viento todavía no se cierra."
            )
            .is_none()
        );
    }

    #[test]
    fn seal_blocks_flow_and_an_obstructed_edge_shows_the_gap() {
        let open = closure_illustration("La puerta está abierta.", "").unwrap();
        let sealed = closure_illustration(
            "La puerta se cierra y comprime la junta contra el aire cálido.",
            "",
        )
        .unwrap();
        let obstacle = closure_illustration(
            "Un papel rojo queda atrapado en la junta y pasa el aire.",
            "",
        )
        .unwrap();
        assert!(open.svg.contains("67,14 93,24"));
        assert!(sealed.svg.contains("M70 43 V55"));
        assert!(obstacle.svg.contains("var(--tok-rojo)"));
        assert!(obstacle.svg.contains("H42"));
        for view in [open, sealed, obstacle] {
            assert!(ferimenty_scene::sanitize_svg(&view.svg).is_ok());
        }
    }
}

/// Dibuja una hoja y su marco. El detalle del borde distingue contacto, paso y obstrucción.
pub(super) fn closure_illustration(narration: &str, context: &str) -> Option<Fragment> {
    let words = terms(narration);
    let context = terms(context);
    let seal = has(&words, &["sello", "junta", "burlete", "empaque", "sellado"]);
    let flow = has(&words, &["aire", "agua", "frio", "filtracion", "corriente"]);
    let obstacle = has(
        &words,
        &[
            "atrapada", "atrapado", "atorada", "atorado", "atascada", "atascado",
        ],
    );
    let blocked = (has_leaf(&words) || seal)
        && obstacle
        && has(
            &words,
            &[
                "servilleta",
                "papel",
                "trapo",
                "tela",
                "carton",
                "cable",
                "cuerda",
            ],
        );
    let stated = closure_states(&words).last().map(|(_, state)| state);
    let leaking = seal && flow && words.windows(2).any(|w| w == ["no", "cierra"]);
    let state = if blocked || leaking {
        Closure::Blocked
    } else if seal && flow && has(&words, &["sellando", "sellado", "comprimiendo", "comprime"]) {
        Closure::Closed
    } else if has_leaf(&context) || has_leaf(&words) {
        stated?
    } else {
        return None;
    };

    let mut svg = String::from(concat!(
        r#"<rect x="14" y="12" width="55" height="74" rx="5" fill="var(--tok-gris)" stroke="var(--tok-ink)" stroke-width="3"/>"#,
        r#"<rect x="21" y="19" width="41" height="60" rx="2" fill="var(--tok-celeste)" stroke="var(--tok-ink)" stroke-width="2"/>"#,
    ));
    if has(&context, &["refrigerador", "nevera", "armario", "gabinete"])
        || (seal && has(&words, &["calido", "frio"]))
    {
        svg.push_str(r#"<path d="M26 66 H56 M26 45 H56" fill="none" stroke="var(--tok-blanco)" stroke-width="2"/>"#);
    }
    match state {
        Closure::Open => svg.push_str(concat!(
            r#"<polygon points="67,14 93,24 93,76 67,84" fill="var(--tok-blanco-d)" stroke="var(--tok-ink)" stroke-width="3"/>"#,
            r#"<path d="M72 22 L87 28 V71 L72 77 Z M86 45 V53" fill="none" stroke="var(--tok-ink)" stroke-width="2"/>"#,
        )),
        Closure::Closed => svg.push_str(concat!(
            r#"<rect x="19" y="17" width="45" height="64" rx="3" fill="var(--tok-blanco)" stroke="var(--tok-ink)" stroke-width="2"/>"#,
            r#"<path d="M27 43 V54 M60 23 V75" fill="none" stroke="var(--tok-ink)" stroke-width="3" stroke-linecap="round"/>"#,
        )),
        Closure::Blocked => svg.push_str(concat!(
            r#"<polygon points="60,15 80,23 80,78 60,84" fill="var(--tok-blanco-d)" stroke="var(--tok-ink)" stroke-width="3"/>"#,
            r#"<path d="M63 22 V76 M75 44 V51" fill="none" stroke="var(--tok-ink)" stroke-width="2"/>"#,
        )),
    }
    if blocked {
        let material = if has(&words, &["roja", "rojo"]) {
            "rojo"
        } else {
            "naranja"
        };
        if has(&words, &["cable", "cuerda"]) {
            svg.push_str(&format!(
                r#"<path d="M47 61 Q53 47 65 53 Q74 60 87 53" fill="none" stroke="var(--tok-ink)" stroke-width="6" stroke-linecap="round"/><path d="M47 61 Q53 47 65 53 Q74 60 87 53" fill="none" stroke="var(--tok-{material})" stroke-width="3" stroke-linecap="round"/>"#
            ));
        } else {
            svg.push_str(&format!(
                r#"<path d="M55 55 L66 49 L77 53 L73 65 L63 61 L55 65 Z" fill="var(--tok-{material})" stroke="var(--tok-ink)" stroke-width="2"/><path d="M66 49 L65 57 L75 57" fill="none" stroke="var(--tok-ink)" stroke-width="1.5"/>"#
            ));
        }
    }
    if flow && state == Closure::Closed {
        svg.push_str(r#"<path d="M92 49 H73 M79 44 L73 49 L79 54 M70 43 V55" fill="none" stroke="var(--tok-naranja)" stroke-width="3" stroke-linecap="round"/>"#);
    } else if flow && state == Closure::Blocked {
        let arrows = if has(&words, &["sale", "escapa"]) && !has(&words, &["entra"]) {
            "M42 74 H64 L72 70 H95 M90 65 L95 70 L90 75"
        } else {
            "M95 70 H72 L64 74 H42 M47 69 L42 74 L47 79"
        };
        let color = if has(&words, &["agua"]) {
            "azul"
        } else {
            "naranja"
        };
        svg.push_str(&format!(
            r#"<path d="{arrows}" fill="none" stroke="var(--tok-{color})" stroke-width="3" stroke-linecap="round"/>"#
        ));
    }
    Some(Fragment {
        slot: "center".into(),
        viewbox: "0 0 100 100".into(),
        svg,
    })
}
