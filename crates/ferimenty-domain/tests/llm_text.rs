use ferimenty_domain::FerimentyError;
use ferimenty_domain::logic::llm_text::*;
use serde_json::json;

// ---------- <think> ----------
#[test]
fn think_blocks_are_removed() {
    assert_eq!(strip_think("<think>razono\nmucho</think>Hola"), "Hola");
    assert_eq!(strip_think("a<think>x</think>b<think>y</think>c"), "abc");
    assert_eq!(strip_think("sin bloques"), "sin bloques");
    assert_eq!(strip_think("<think></think>"), "");
}

#[test]
fn think_unclosed_and_orphan_close() {
    assert_eq!(strip_think("Hola <think>me quedé sin tokens"), "Hola ");
    assert_eq!(
        strip_think("razonamiento previo</think>\nRespuesta"),
        "\nRespuesta"
    );
    assert_eq!(strip_think("<think>a</think>x</think>y"), "y");
}

// ---------- fences ----------
#[test]
fn fences() {
    assert_eq!(strip_code_fences("```json\n{\"a\":1}\n```"), "{\"a\":1}");
    assert_eq!(strip_code_fences("```\n{\"a\":1}\n```"), "{\"a\":1}");
    assert_eq!(strip_code_fences("```JSON {\"a\":1}```"), "{\"a\":1}");
    assert_eq!(strip_code_fences("```json{\"a\":1}```"), "{\"a\":1}");
    assert_eq!(
        strip_code_fences("Aquí va:\n```json\n[1,2]\n```\nListo"),
        "[1,2]"
    );
    assert_eq!(
        strip_code_fences("```json\n{\"a\":1"),
        "{\"a\":1",
        "fence sin cerrar"
    );
    assert_eq!(strip_code_fences("sin fences"), "sin fences");
}

// ---------- guion ----------
#[test]
fn script_cut_at_horizontal_rule() {
    let raw = "Había una vez un ladrón.\nEntró por la ventana.\n\n---\n**Revisión implementada**\n- cambié el final";
    assert_eq!(
        clean_script_text(raw),
        "Había una vez un ladrón.\nEntró por la ventana."
    );
    assert_eq!(clean_script_text("a\n  ------  \nb"), "a");
    assert_eq!(clean_script_text("a\n---"), "a", "también al final");
    assert_eq!(
        clean_script_text("---\nTexto"),
        "---\nTexto",
        "primera línea no corta (como el original)"
    );
    assert_eq!(
        clean_script_text("a -- b\nc - d\n--\nx"),
        "a -- b\nc - d\n--\nx",
        "menos de 3 guiones o dentro de línea"
    );
    assert_eq!(clean_script_text("a\n--- nota\nb"), "a\n--- nota\nb");
    assert_eq!(clean_script_text("a\r\n---\r\nb"), "a");
}

#[test]
fn script_think_plus_rule_plus_trim() {
    let raw = "<think>Debo escribir...\n---\nok</think>\n\n  La noche cayó.\n\nFin.  \n---\nNotas del autor";
    assert_eq!(clean_script_text(raw), "La noche cayó.\n\nFin.");
    assert_eq!(clean_script_text("   \n"), "");
}

#[test]
fn script_keeps_sound_lines_for_the_segmenter() {
    let raw = "Se oye la calle.\n[sonido: sirena de policía]\nCorre.";
    assert_eq!(clean_script_text(raw), raw);
}

// ---------- [sonido:] ----------
#[test]
fn sound_annotations_removed() {
    assert_eq!(
        strip_sound_annotations("Corre [sonido: sirena de policía] rápido"),
        "Corre rápido"
    );
    assert_eq!(strip_sound_annotations("Suena [sirena]."), "Suena.");
    assert_eq!(
        strip_sound_annotations("[sonido: lluvia] Llueve."),
        "Llueve."
    );
    assert_eq!(
        strip_sound_annotations("Uno [a] dos [b] tres"),
        "Uno dos tres"
    );
    assert_eq!(
        strip_sound_annotations("Hola\n[sonido: viento]\nAdiós"),
        "Hola\n\nAdiós"
    );
    assert_eq!(
        strip_sound_annotations("sin corchete [abierto"),
        "sin corchete [abierto"
    );
    assert_eq!(strip_sound_annotations("[solo]"), "");
    assert_eq!(strip_sound_annotations("  limpio  "), "limpio");
}

#[test]
fn sound_notes_extracted() {
    assert_eq!(
        extract_sound_notes("Hola [sonido: sirena] y [Sonido - eco] [lluvia] [] [sonido:]"),
        ["sirena", "eco", "lluvia"]
    );
    assert!(extract_sound_notes("nada").is_empty());
}

// ---------- JSON ----------
fn ok(s: &str) -> serde_json::Value {
    extract_json(s, "crítico").unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn json_plain_think_fences_prose() {
    let want = json!({"score": 7.5, "comentarios": "bien"});
    assert_eq!(ok(r#"{"score": 7.5, "comentarios": "bien"}"#), want);
    assert_eq!(
        ok("<think>hmm {no} json</think>\n{\"score\": 7.5, \"comentarios\": \"bien\"}"),
        want
    );
    assert_eq!(
        ok("```json\n{\"score\": 7.5, \"comentarios\": \"bien\"}\n```"),
        want
    );
    assert_eq!(
        ok("<think>x</think>```json\n{\"score\": 7.5, \"comentarios\": \"bien\"}\n```"),
        want
    );
    assert_eq!(
        ok("Claro, aquí está:\n{\"score\": 7.5, \"comentarios\": \"bien\"}\nEspero que sirva."),
        want
    );
    assert_eq!(
        ok("```\n{\"score\": 7.5, \"comentarios\": \"bien\"}\n```\nNota final"),
        want
    );
    assert_eq!(ok("[1, 2, 3]"), json!([1, 2, 3]));
    assert_eq!(ok("texto [1,2] más"), json!([1, 2]));
}

#[test]
fn json_braces_inside_strings_do_not_confuse() {
    assert_eq!(
        ok(r#"{"t": "abre { y cierra ] raro \" fin"}"#),
        json!({"t": "abre { y cierra ] raro \" fin"})
    );
}

#[test]
fn json_truncated_reports_hint_and_fragment() {
    let cut =
        "<think>x</think>```json\n{\"nodos\": [{\"id\": \"b01\", \"texto_narracion\": \"Hola mun";
    let Err(FerimentyError::LlmOutput(m)) = extract_json(cut, "segmentador") else {
        panic!("debía fallar")
    };
    assert!(
        m.starts_with("El segmentador (LLM) no devolvió JSON válido."),
        "{m}"
    );
    assert!(m.contains("CORTO a medio camino"), "{m}");
    assert!(
        m.contains("Respuesta cruda (primeros 400 caracteres)"),
        "{m}"
    );
    assert!(m.contains("b01"));
    assert_eq!(FerimentyError::LlmOutput(m).code(), "LLM_OUTPUT");
}

#[test]
fn json_malformed_but_balanced_has_no_truncation_hint() {
    let Err(FerimentyError::LlmOutput(m)) = extract_json("{\"a\": }", "crítico") else {
        panic!()
    };
    assert!(!m.contains("CORTO"), "{m}");
    let Err(FerimentyError::LlmOutput(m)) = extract_json("no hay json aquí", "crítico") else {
        panic!()
    };
    assert!(!m.contains("CORTO"));
    assert!(extract_json("", "x").is_err());
    assert!(extract_json("<think>solo razonamiento", "x").is_err());
}

#[test]
fn json_fragment_limited_to_400_chars() {
    let big = format!("{{\"a\": \"{}", "z".repeat(2000));
    let Err(FerimentyError::LlmOutput(m)) = extract_json(&big, "x") else {
        panic!()
    };
    assert!(m.len() < 800, "{}", m.len());
}

#[test]
fn truncation_detector() {
    assert!(json_looks_truncated("{\"a\": [1, 2"));
    assert!(json_looks_truncated("{\"a\": \"abierta"));
    assert!(!json_looks_truncated("{\"a\": \"}\"}"));
    assert!(!json_looks_truncated("{\"a\": [1]}"));
    assert!(!json_looks_truncated("texto plano"));
}

#[test]
fn unicode_safe() {
    assert_eq!(
        clean_script_text("<think>ñ</think>Él dijo «sí» 🙂\n---\nñandú"),
        "Él dijo «sí» 🙂"
    );
    assert_eq!(strip_sound_annotations("Sí [sonido: ñu] 🙂."), "Sí 🙂.");
    let long = "é".repeat(500);
    assert!(extract_json(&format!("{{{long}"), "x").is_err());
}
