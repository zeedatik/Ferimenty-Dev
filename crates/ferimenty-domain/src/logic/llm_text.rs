//! Limpieza pura de la salida del LLM (docs/14 §2: `_limpiar_texto_guion`, `_extraer_json`, y el
//! quitado de `[sonido: ...]` del segmentador). Sin regex: escáneres a mano, deterministas.
//!
//! Mejoras sobre el original (todas conservadoras): `<think>` sin cerrar (respuesta cortada) y
//! `</think>` huérfano; fences en cualquier posición; JSON rodeado de prosa; detección de
//! truncado que ignora llaves dentro de cadenas; la regla `---` también corta al final del texto.

use crate::error::FerimentyError;
use serde_json::Value;

const THINK_OPEN: &str = "<think>";
const THINK_CLOSE: &str = "</think>";

/// Quita los bloques `<think>...</think>` (multilínea). Un `<think>` sin cierre (salida truncada)
/// descarta hasta el final; un `</think>` huérfano (el modelo abrió el razonamiento en el prompt)
/// descarta todo lo anterior. No recorta espacios (hazlo con `trim` si hace falta).
pub fn strip_think(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(THINK_OPEN) {
        out.push_str(&rest[..i]);
        let after = &rest[i + THINK_OPEN.len()..];
        match after.find(THINK_CLOSE) {
            Some(j) => rest = &after[j + THINK_CLOSE.len()..],
            None => return strip_orphan_close(out),
        }
    }
    out.push_str(rest);
    strip_orphan_close(out)
}

fn strip_orphan_close(s: String) -> String {
    match s.rfind(THINK_CLOSE) {
        Some(i) => s[i + THINK_CLOSE.len()..].to_string(),
        None => s,
    }
}

/// Contenido del primer bloque ```...``` (sin la línea de info tipo `json`). Si no hay fence se
/// devuelve el texto tal cual; si el fence no cierra (truncado) se devuelve lo que haya tras abrir.
pub fn strip_code_fences(text: &str) -> String {
    let Some(open) = text.find("```") else {
        return text.to_string();
    };
    let mut body = &text[open + 3..];
    // Línea de info: ```json\n  (o ```json{...} todo en una línea).
    let first_line_end = body.find('\n').unwrap_or(body.len());
    let first_line = body[..first_line_end].trim();
    if !first_line.is_empty()
        && first_line.len() <= 12
        && first_line.chars().all(|c| c.is_ascii_alphanumeric())
    {
        body = &body[first_line_end..];
    } else if body.len() >= 4 && body[..4].eq_ignore_ascii_case("json") {
        body = &body[4..];
    }
    let end = body.find("```").unwrap_or(body.len());
    body[..end].trim().to_string()
}

/// Corta en la primera línea horizontal de markdown (`---`, 3 o más guiones, sola en su línea),
/// salvo que sea la primera línea del texto. Devuelve lo anterior.
fn cut_at_horizontal_rule(text: &str) -> &str {
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        if offset > 0 {
            let t = line.trim();
            if t.len() >= 3 && t.bytes().all(|b| b == b'-') {
                return &text[..offset];
            }
        }
        offset += line.len();
    }
    text
}

/// Limpieza defensiva de un guion devuelto por el escritor: sin `<think>`, cortado en la primera
/// línea `---` (casi siempre es el LLM documentando su proceso) y recortado.
pub fn clean_script_text(text: &str) -> String {
    let t = strip_think(text);
    cut_at_horizontal_rule(&t).trim().to_string()
}

/// Quita toda anotación entre corchetes (`[sonido: sirena]`) de un texto de narración: un narrador
/// no puede "decir" un sonido. Colapsa los espacios que deja y recorta.
pub fn strip_sound_annotations(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('[') {
        match rest[i..].find(']') {
            Some(j) => {
                out.push_str(&rest[..i]);
                rest = &rest[i + j + 1..];
                // "Suena [x]." -> "Suena." (sin espacio colgando antes de la puntuación).
                if rest.starts_with(['.', ',', ';', ':', '!', '?', '…']) {
                    while out.ends_with([' ', '\t']) {
                        out.pop();
                    }
                }
            }
            None => break, // '[' sin cierre: se deja como está, igual que `\[[^\]]*\]`.
        }
    }
    out.push_str(rest);
    tidy_whitespace(&out)
}

/// Contenido de las anotaciones `[...]` (sin el prefijo `sonido:`), en orden de aparición. Sirve
/// para pasarlas como pista a la escena en vez de a la voz.
pub fn extract_sound_notes(text: &str) -> Vec<String> {
    let mut notes = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find('[') {
        let Some(j) = rest[i..].find(']') else { break };
        let inner = rest[i + 1..i + j].trim();
        let lower = inner.to_lowercase();
        let note = if let Some(r) = lower.strip_prefix("sonido") {
            let skip = inner.len() - r.len();
            inner[skip..].trim_start_matches([':', ' ', '-']).trim()
        } else {
            inner
        };
        if !note.is_empty() {
            notes.push(note.to_string());
        }
        rest = &rest[i + j + 1..];
    }
    notes
}

/// Espacios/tabs repetidos -> uno; recorta cada línea; no más de una línea en blanco seguida.
fn tidy_whitespace(s: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut blank_run = 0;
    for line in s.lines() {
        let collapsed = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if collapsed.is_empty() {
            blank_run += 1;
            if blank_run > 1 {
                continue;
            }
        } else {
            blank_run = 0;
        }
        lines.push(collapsed);
    }
    lines.join("\n").trim().to_string()
}

/// `true` si el texto parece JSON cortado a medias: queda una cadena abierta o llaves/corchetes
/// sin cerrar (se ignoran los que están dentro de cadenas, a diferencia del conteo del original).
pub fn json_looks_truncated(text: &str) -> bool {
    let mut stack: Vec<char> = Vec::new();
    let mut in_str = false;
    let mut escaped = false;
    for c in text.chars() {
        if in_str {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '{' | '[' => stack.push(c),
            '}' | ']' => {
                stack.pop();
            }
            _ => {}
        }
    }
    in_str || !stack.is_empty()
}

/// Parseo tolerante del JSON que devuelven crítico/segmentador/autor de escena: quita `<think>` y
/// fences, y si hay prosa alrededor toma el primer valor JSON que empiece en `{` o `[`. El error
/// (`LlmOutput`, reintentable con feedback) lleva un fragmento crudo y, si procede, la pista de
/// truncado por límite de contexto.
pub fn extract_json(content: &str, label: &str) -> Result<Value, FerimentyError> {
    let no_think = strip_think(content);
    let mut text = no_think.trim().to_string();
    if text.contains("```") {
        text = strip_code_fences(&text);
    }
    if let Ok(v) = serde_json::from_str::<Value>(&text) {
        return Ok(v);
    }
    if let Some(start) = text.find(['{', '[']) {
        let mut it = serde_json::Deserializer::from_str(&text[start..]).into_iter::<Value>();
        if let Some(Ok(v)) = it.next() {
            return Ok(v);
        }
    }
    let fragment: String = content
        .chars()
        .take(400)
        .collect::<String>()
        .replace('\n', " ");
    let hint = if json_looks_truncated(&text[text.find(['{', '[']).unwrap_or(0)..]) {
        " Las llaves/corchetes no cierran parejo: la respuesta se CORTO a medio camino por límite de contexto/tokens, no es un JSON mal formado. Sube el tope de contexto o baja la densidad de nodos."
    } else {
        ""
    };
    Err(FerimentyError::LlmOutput(format!(
        "El {label} (LLM) no devolvió JSON válido.{hint} Respuesta cruda (primeros 400 caracteres): {fragment:?}"
    )))
}
