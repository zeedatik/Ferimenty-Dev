//! Huella del fondo de una escena dibujada por una IA: para detectar que el mismo dibujo (ventanal, skyline, suelo)
//! se reutiliza en lugares distintos aunque no esté definido como pieza de la biblioteca.
//!
//! Se cuentan solo los elementos que la escena dibuja por su cuenta (fuera de `<defs>`, sin `<g>` ni `<use>`): sus
//! piezas reutilizables (personajes) comparten forma entre escenas y no dicen nada del lugar. Cada elemento se reduce a
//! su etiqueta y sus atributos con los decimales redondeados.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use sha2::{Digest, Sha256};

/// Con menos elementos propios que esto la huella no es fiable (una escena casi vacía).
pub const MIN_SIGNATURE_ELEMENTS: usize = 20;
/// Parecido a partir del cual dos escenas comparten el mismo dibujo de fondo.
pub const SAME_BACKGROUND: f32 = 0.45;

fn round_decimals(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '.' {
            // Se descartan los decimales: la huella tolera desplazamientos de una fracción.
            while chars.peek().is_some_and(char::is_ascii_digit) {
                chars.next();
            }
        }
    }
    out
}

fn element_hash(e: &BytesStart<'_>) -> u64 {
    let mut attrs: Vec<(String, String)> = e
        .attributes()
        .flatten()
        .map(|a| (a.key.as_ref().to_string(), round_decimals(a.value.as_ref())))
        .collect();
    attrs.sort();
    let mut h = Sha256::new();
    h.update(e.name().as_ref().as_bytes());
    for (k, v) in attrs {
        h.update(b" ");
        h.update(k.as_bytes());
        h.update(b"=");
        h.update(v.as_bytes());
    }
    let d = h.finalize();
    u64::from_be_bytes([d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]])
}

/// Huella ordenada y sin repetidos. Vacía si el SVG no se puede leer.
pub fn background_signature(scene_svg: &str) -> Vec<u64> {
    let doc = format!("<svg>{scene_svg}</svg>");
    let mut reader = Reader::from_str(&doc);
    let (mut defs_depth, mut depth) = (0usize, 0usize);
    let mut out: Vec<u64> = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                depth += 1;
                let name = e.name().as_ref().to_string();
                if name == "defs" {
                    defs_depth += 1;
                } else if defs_depth == 0 && name != "g" && name != "use" && depth > 1 {
                    out.push(element_hash(&e));
                }
            }
            Ok(Event::Empty(e)) => {
                let name = e.name().as_ref().to_string();
                if defs_depth == 0 && name != "g" && name != "use" && name != "defs" {
                    out.push(element_hash(&e));
                }
            }
            Ok(Event::End(e)) => {
                if e.name().as_ref() == "defs" {
                    defs_depth = defs_depth.saturating_sub(1);
                }
                depth = depth.saturating_sub(1);
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Parecido entre dos huellas (Jaccard, de 0 a 1). Cero si alguna es demasiado pequeña.
pub fn signature_similarity(a: &[u64], b: &[u64]) -> f32 {
    if a.len() < MIN_SIGNATURE_ELEMENTS || b.len() < MIN_SIGNATURE_ELEMENTS {
        return 0.0;
    }
    let (mut i, mut j, mut common) = (0, 0, 0usize);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => {
                common += 1;
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    common as f32 / (a.len() + b.len() - common) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(windows: usize, extra: &str) -> String {
        let wall: String = (0..windows)
            .map(|i| {
                format!(
                    r##"<rect x="{}.4" y="40" width="80" height="300" fill="#456"/>"##,
                    i * 90
                )
            })
            .collect();
        format!(
            r##"<defs><g id="pieza"><circle r="30"/></g></defs><g id="fondo">{wall}<path d="M0 500 L1920 500" stroke="#9cf"/>{extra}</g><g id="ana"><use href="#pieza"/></g>"##
        )
    }

    #[test]
    fn the_same_drawn_room_is_recognised_with_different_props_and_other_rooms_are_not() {
        let a = background_signature(&room(24, r##"<rect x="5" y="5" width="9" height="9"/>"##));
        let b = background_signature(&room(24, r##"<circle cx="9" cy="9" r="30"/>"##));
        let other: Vec<u64> = background_signature(
            &(0..30)
                .map(|i| format!(r##"<polygon points="{i} 0 {} 90 0 {}"/>"##, i + 5, i + 7))
                .collect::<String>(),
        );
        assert!(
            signature_similarity(&a, &b) > SAME_BACKGROUND,
            "{}",
            signature_similarity(&a, &b)
        );
        assert!(signature_similarity(&a, &other) < 0.1);
        // Lo que está en <defs> y los <use> no cuentan.
        let only_defs =
            background_signature(r##"<defs><rect width="1"/></defs><g><use href="#x"/></g>"##);
        assert!(only_defs.is_empty());
        // Una escena demasiado pequeña no se compara.
        assert_eq!(signature_similarity(&only_defs, &a), 0.0);
    }
}
