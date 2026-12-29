//! Edición puntual de JSON y JSONC: cambia solo el miembro pedido y deja el resto del archivo byte a byte
//! (orden, formato y comentarios). El orden importa: en OpenCode la última regla de permisos gana.

use serde_json::{Map, Value};

/// Copia de `text` con comentarios, comas finales y BOM convertidos en espacios. Mide lo mismo, así que
/// las posiciones halladas en ella sirven en el original.
fn blank(text: &str) -> Vec<u8> {
    let mut b = text.as_bytes().to_vec();
    if b.starts_with(&[0xef, 0xbb, 0xbf]) {
        b[..3].fill(b' ');
    }
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => i = string_end(&b, i),
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    b[i] = b' ';
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                // Sin cierre se deja como está y el análisis falla.
                if let Some(n) = b[i + 2..].windows(2).position(|w| w == b"*/") {
                    let end = i + 2 + n + 2;
                    b[i..end].fill(b' ');
                    i = end;
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'"' {
            i = string_end(&b, i);
            continue;
        }
        if b[i] == b',' && matches!(b.get(skip_ws(&b, i + 1)), Some(b'}' | b']')) {
            b[i] = b' ';
        }
        i += 1;
    }
    b
}

/// Posición siguiente a la comilla de cierre de la cadena que empieza en `i`.
fn string_end(b: &[u8], mut i: usize) -> usize {
    i += 1;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'"' => return i + 1,
            _ => i += 1,
        }
    }
    b.len()
}

fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while b.get(i).is_some_and(u8::is_ascii_whitespace) {
        i += 1;
    }
    i
}

fn value_end(b: &[u8], mut i: usize) -> usize {
    match b[i] {
        b'"' => string_end(b, i),
        b'{' | b'[' => {
            let mut depth = 0;
            while i < b.len() {
                match b[i] {
                    b'"' => {
                        i = string_end(b, i);
                        continue;
                    }
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return i + 1;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            b.len()
        }
        _ => {
            while i < b.len() && !matches!(b[i], b',' | b'}' | b']') && !b[i].is_ascii_whitespace()
            {
                i += 1;
            }
            i
        }
    }
}

/// Posiciones del valor de `key` en el objeto que abre en `open` (la última, como al analizar).
fn member(b: &[u8], open: usize, key: &str) -> Option<(usize, usize)> {
    let mut found = None;
    let mut i = skip_ws(b, open + 1);
    while b.get(i) == Some(&b'"') {
        let key_end = string_end(b, i);
        let name: String = serde_json::from_slice(&b[i..key_end]).ok()?;
        let start = skip_ws(b, skip_ws(b, key_end) + 1);
        let end = value_end(b, start);
        if name == key {
            found = Some((start, end));
        }
        i = skip_ws(b, end);
        if b.get(i) == Some(&b',') {
            i = skip_ws(b, i + 1);
        }
    }
    found
}

/// El objeto raíz, o `None` si el archivo no se entiende (no es JSON ni JSONC, o la raíz no es un objeto).
pub fn parse(text: &str) -> Option<Map<String, Value>> {
    let clean = blank(text);
    if clean.iter().all(u8::is_ascii_whitespace) {
        return Some(Map::new());
    }
    serde_json::from_slice(&clean).ok()
}

/// Pone `value` en `path` cambiando solo eso. Las claves intermedias que falten se crean; `None` si alguna
/// existe y no es un objeto, o el archivo no se entiende.
pub fn set(text: &str, path: &[&str], value: &Value) -> Option<String> {
    parse(text)?;
    let clean = blank(text);
    let mut open = skip_ws(&clean, 0);
    if clean.get(open) != Some(&b'{') {
        // Archivo vacío: se escribe entero.
        let whole = path.iter().rev().fold(value.clone(), |v, k| {
            Value::Object(Map::from_iter([((*k).to_owned(), v)]))
        });
        return Some(format!("{}\n", serde_json::to_string_pretty(&whole).ok()?));
    }
    let mut depth = 0;
    while depth + 1 < path.len() {
        match member(&clean, open, path[depth]) {
            Some((start, _)) if clean[start] == b'{' => open = start,
            Some(_) => return None,
            None => break,
        }
        depth += 1;
    }
    let indent = "  ".repeat(depth + 1);
    let mut wrapped = value.clone();
    for key in path[depth + 1..].iter().rev() {
        wrapped = Value::Object(Map::from_iter([((*key).to_owned(), wrapped)]));
    }
    let pretty = serde_json::to_string_pretty(&wrapped)
        .ok()?
        .replace('\n', &format!("\n{indent}"));
    let out = match member(&clean, open, path[depth]) {
        Some((start, end)) => format!("{}{pretty}{}", &text[..start], &text[end..]),
        None => {
            let next = skip_ws(&clean, open + 1);
            let tail = if clean.get(next) == Some(&b'}') {
                // Objeto vacío: la llave de cierre queda en su propia línea.
                let close = "  ".repeat(depth);
                if text[open + 1..next].contains('\n') {
                    ""
                } else {
                    &format!("\n{close}")
                }
            } else {
                ","
            };
            let key = serde_json::to_string(path[depth]).ok()?;
            format!(
                "{}\n{indent}{key}: {pretty}{tail}{}",
                &text[..=open],
                &text[open + 1..]
            )
        }
    };
    parse(&out)?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_requested_member_changes() {
        let original = "// mío\n{\n  \"z\": 1, /* bloque { */\n  \"permission\": {\"*\": \"ask\", \"bash\": \"a//b\"},\n  \"mcp\": {\n    // otro\n    \"a\": {\"x\": \"}\"},\n  },\n}\n";
        let added = set(original, &["mcp", "ferimenty"], &json!({"k": [1]})).unwrap();
        let inserted = "\n    \"ferimenty\": {\n      \"k\": [\n        1\n      ]\n    },";
        assert_eq!(added.replacen(inserted, "", 1), original);
        let changed = set(&added, &["mcp", "ferimenty"], &json!(2)).unwrap();
        assert_eq!(parse(&changed).unwrap()["mcp"]["ferimenty"], 2);
        assert!(changed.contains("// otro") && changed.contains("/* bloque { */"));
    }

    #[test]
    fn missing_parents_and_empty_files_are_created() {
        for text in ["", "{}", "{\n}\n", "{\"a\":true}"] {
            let out = set(text, &["mcp", "servers", "f"], &json!(1)).unwrap();
            assert_eq!(parse(&out).unwrap()["mcp"]["servers"]["f"], 1, "{out}");
        }
    }

    #[test]
    fn what_is_not_understood_is_not_edited() {
        for text in [
            "{ roto",
            "[1]",
            "{a: 1}",
            "{\"mcp\": 3}",
            "{} /* sin cierre",
        ] {
            assert_eq!(set(text, &["mcp", "f"], &json!(1)), None, "{text}");
        }
    }
}
