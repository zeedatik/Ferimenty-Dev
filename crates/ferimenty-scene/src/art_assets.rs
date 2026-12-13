//! Piezas reutilizables de un proyecto (personajes con sus expresiones, fondos, objetos). La IA de pago las define UNA
//! vez (`define_art_assets`) y cada escena las compone con `<use href="#pieza">`: la escena que escribe pesa 2 a 4 KB en
//! lugar de 20 a 60. Al entregar la escena, el servidor copia dentro de ella las piezas que usa, de modo que lo que se
//! guarda y se dibuja es autosuficiente (el render, el hash y la caché no cambian).

use ferimenty_domain::ValidationIssue;
use quick_xml::Reader;
use quick_xml::events::Event;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

fn href_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r##"(?:href="#|url\(#)([A-Za-z][A-Za-z0-9_-]*)"##).expect("regex"))
}

fn id_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r#"\bid="([A-Za-z][A-Za-z0-9_-]*)""#).expect("regex"))
}

fn issue(code: &str, message: String, hint: String) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        path: "/svg".into(),
        message,
        hint: Some(hint),
        fix: None,
    }
}

/// Elementos con `id` de la biblioteca (ya saneada): los que cuelgan de la raíz o de un `<defs>`.
pub fn split_assets(inner: &str) -> BTreeMap<String, String> {
    let doc = format!("<svg>{inner}</svg>");
    let mut reader = Reader::from_str(&doc);
    let mut found = BTreeMap::new();
    let mut depth = 0usize;
    let mut in_defs = false;
    let mut current: Option<(String, usize, usize)> = None;
    let id_of = |e: &quick_xml::events::BytesStart<'_>| -> Option<String> {
        e.attributes()
            .flatten()
            .find(|a| a.key.as_ref() == "id")
            .map(|a| a.value.to_string())
    };
    loop {
        let before = reader.buffer_position() as usize;
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                depth += 1;
                let name = e.name().as_ref().to_string();
                if depth == 2 && name == "defs" {
                    in_defs = true;
                } else if current.is_none()
                    && (depth == 2 || (depth == 3 && in_defs))
                    && let Some(id) = id_of(&e)
                {
                    current = Some((id, before, depth));
                }
            }
            Ok(Event::Empty(e)) => {
                let d = depth + 1;
                if (d == 2 || (d == 3 && in_defs))
                    && current.is_none()
                    && let Some(id) = id_of(&e)
                {
                    found.insert(
                        id,
                        doc[before..reader.buffer_position() as usize].to_owned(),
                    );
                }
            }
            Ok(Event::End(e)) => {
                if let Some((id, start, d)) = &current
                    && depth == *d
                {
                    found.insert(
                        id.clone(),
                        doc[*start..reader.buffer_position() as usize].to_owned(),
                    );
                    current = None;
                }
                if depth == 2 && e.name().as_ref() == "defs" {
                    in_defs = false;
                }
                depth = depth.saturating_sub(1);
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    found
}

/// Ids de piezas (o filtros, degradados, patrones) a los que la escena hace referencia, sin repetir.
pub fn used_assets(scene_inner: &str) -> Vec<String> {
    let mut out: Vec<String> = href_re()
        .captures_iter(scene_inner)
        .filter_map(|c| c.get(1).map(|m| m.as_str().to_owned()))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Copia dentro de la escena (ya saneada) las piezas de la biblioteca a las que hace referencia con `<use>`, y las
/// que esas piezas usan a su vez. Una pieza con el mismo `id` definida en la propia escena manda.
pub fn expand_assets(
    scene_inner: &str,
    assets: &BTreeMap<String, String>,
    max_bytes: usize,
) -> Result<String, Vec<ValidationIssue>> {
    let defined: BTreeSet<&str> = id_re()
        .captures_iter(scene_inner)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .collect();
    let refs = |text: &str| -> Vec<String> {
        href_re()
            .captures_iter(text)
            .filter_map(|c| c.get(1).map(|m| m.as_str().to_owned()))
            .collect()
    };
    let mut needed: Vec<String> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let mut queue = refs(scene_inner);
    while let Some(id) = queue.pop() {
        if defined.contains(id.as_str()) || needed.contains(&id) || missing.contains(&id) {
            continue;
        }
        match assets.get(&id) {
            Some(xml) => {
                queue.extend(refs(xml));
                needed.push(id);
            }
            None => missing.push(id),
        }
    }
    if !missing.is_empty() {
        let available: Vec<&str> = assets.keys().map(String::as_str).take(40).collect();
        return Err(vec![issue(
            "art_asset_missing",
            format!(
                "la escena usa piezas que no están en la biblioteca: {}",
                missing.join(", ")
            ),
            format!(
                "define esas piezas con define_art_assets o corrige el id; disponibles: {}",
                if available.is_empty() {
                    "ninguna".into()
                } else {
                    available.join(", ")
                }
            ),
        )]);
    }
    if needed.is_empty() {
        return Ok(scene_inner.to_owned());
    }
    needed.sort();
    let defs: String = needed
        .iter()
        .filter_map(|id| assets.get(id))
        .cloned()
        .collect();
    let out = format!("<defs>{defs}</defs>{scene_inner}");
    if out.len() > max_bytes {
        return Err(vec![issue(
            "art_too_large",
            format!(
                "la escena con sus piezas pesa {} bytes (máximo {max_bytes})",
                out.len()
            ),
            "usa menos piezas pesadas o simplifícalas en la biblioteca".into(),
        )]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIB: &str = r##"<defs><g id="ana"><circle cx="0" cy="0" r="40"/><use href="#ojos"/></g><g id="ojos"><circle cx="-10" cy="0" r="4"/><circle cx="10" cy="0" r="4"/></g></defs><rect id="fondo" width="10" height="10"/>"##;

    #[test]
    fn the_library_is_split_by_id_including_nested_groups() {
        let found = split_assets(LIB);
        assert_eq!(found.keys().collect::<Vec<_>>(), ["ana", "fondo", "ojos"]);
        assert!(found["ana"].starts_with("<g id=\"ana\">") && found["ana"].ends_with("</g>"));
    }

    #[test]
    fn gradients_filters_and_patterns_used_with_url_are_copied_too() {
        let lib = r##"<defs><filter id="bloom"><feGaussianBlur stdDeviation="8"/></filter><linearGradient id="cielo"><stop offset="0" stop-color="#123"/></linearGradient><g id="farola" filter="url(#bloom)"><rect fill="url(#cielo)" width="4" height="40"/></g><filter id="otro"/></defs>"##;
        let assets = split_assets(lib);
        assert_eq!(assets.len(), 4);
        let out = expand_assets(r##"<use href="#farola"/>"##, &assets, 10_000).unwrap();
        assert!(
            out.contains("id=\"bloom\"") && out.contains("id=\"cielo\""),
            "{out}"
        );
        assert!(!out.contains("id=\"otro\""));
        let scene = r##"<rect filter="url(#bloom)" width="9" height="9"/>"##;
        assert!(
            expand_assets(scene, &assets, 10_000)
                .unwrap()
                .contains("id=\"bloom\"")
        );
        // Una referencia a algo que no existe en ninguna parte se reporta.
        assert!(expand_assets(r##"<rect fill="url(#nada)"/>"##, &assets, 10_000).is_err());
    }

    #[test]
    fn a_scene_gets_only_the_pieces_it_uses_and_what_those_use() {
        let assets = split_assets(LIB);
        let scene = r##"<g id="p1"><use href="#ana" x="100" y="200"/></g>"##;
        let out = expand_assets(scene, &assets, 10_000).unwrap();
        assert!(
            out.starts_with("<defs>") && out.contains("id=\"ana\"") && out.contains("id=\"ojos\"")
        );
        assert!(!out.contains("id=\"fondo\""), "lo que no usa no entra");
        assert!(out.ends_with(scene));
        // Sin referencias no cambia nada; una pieza que no existe se reporta con las disponibles.
        assert_eq!(expand_assets("<g/>", &assets, 10_000).unwrap(), "<g/>");
        let e = expand_assets(r##"<use href="#nadie"/>"##, &assets, 10_000).unwrap_err();
        assert!(e[0].message.contains("nadie") && e[0].hint.as_deref().unwrap().contains("ana"));
        // Una pieza definida en la propia escena manda y no se copia.
        let own = r##"<g id="ana"/><use href="#ana"/>"##;
        assert_eq!(expand_assets(own, &assets, 10_000).unwrap(), own);
    }
}
