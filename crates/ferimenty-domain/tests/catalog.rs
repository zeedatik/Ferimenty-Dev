mod common;
use common::*;
use ferimenty_domain::logic::catalog::*;
use serde_json::Value;

fn original() -> Value {
    serde_json::from_str(include_str!("fixtures/original_catalog.json")).unwrap()
}

/// El fixture se generó ejecutando el Python original (`presets_tono_guion.py`, `presets_estilo.py`).
fn pairs(v: &Value) -> Vec<(String, String)> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_str().unwrap().into(), p[1].as_str().unwrap().into()))
        .collect()
}

#[test]
fn tones_are_byte_identical_to_the_original_and_in_order() {
    let got: Vec<(String, String)> = SCRIPT_TONES
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    assert_eq!(got, pairs(&original()["tonos"]));
    assert_eq!(got.len(), 11);
}

#[test]
fn constraints_are_byte_identical_to_the_original_and_in_order() {
    let got: Vec<(String, String)> = SCRIPT_CONSTRAINTS
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    assert_eq!(got, pairs(&original()["restricciones"]));
    assert_eq!(got.len(), 12);
}

#[test]
fn legacy_style_presets_are_byte_identical() {
    let o = original();
    let arr = o["estilos"].as_array().unwrap();
    assert_eq!(arr.len(), LEGACY_STYLE_PRESETS.len());
    for (p, e) in LEGACY_STYLE_PRESETS.iter().zip(arr) {
        assert_eq!(p.slug, e[0].as_str().unwrap());
        assert_eq!(p.prefijo_positivo, e[1].as_str().unwrap());
        assert_eq!(p.negativo_extra, e[2].as_str().unwrap());
        assert_eq!(p.requisito_base_rostro, e[3].as_str());
    }
}

#[test]
fn joins_match_original_functions() {
    let o = original();
    assert_eq!(
        tones_description(&["misterio", "nope", "crimen"]),
        o["desc_tonos"].as_str().unwrap()
    );
    assert_eq!(
        constraints_description(&["sin_gore", "x", "sin_drogas"]),
        o["desc_restr"].as_str().unwrap()
    );
    assert_eq!(tones_description::<&str>(&[]), "");
    assert_eq!(constraints_description(&["nada"]), "");
}

#[test]
fn combined_constraints_merges_catalog_and_free_text() {
    let mut s = ferimenty_domain::ProjectSettings::default();
    assert_eq!(combined_constraints(&s), "");
    s.restricciones_guion = "  sin mencionar marcas ".into();
    assert_eq!(combined_constraints(&s), "sin mencionar marcas");
    s.restricciones_guion_catalogo = vec!["sin_drogas".into(), "sin_gore".into()];
    assert_eq!(
        combined_constraints(&s),
        "consumo de drogas o alcohol como parte de la trama, mutilación, cuerpos mutilados o descripciones de tortura explícita, sin mencionar marcas"
    );
    s.restricciones_guion.clear();
    assert!(!combined_constraints(&s).ends_with(", "));
    let _ = project; // helper compartido
}

#[test]
fn lookups_and_unknowns() {
    assert!(
        tone_description("terror")
            .unwrap()
            .starts_with("Atmósfera de amenaza")
    );
    assert!(tone_description("zzz").is_none());
    assert!(constraint_description("sin_gore").is_some());
    assert_eq!(unknown_tones(&["accion", "x"]), ["x"]);
    assert_eq!(unknown_constraints(&["sin_gore", "y"]), ["y"]);
}

#[test]
fn style_presets_migration() {
    assert_eq!(migrate_legacy_style("stickman"), Some("simple-eficaz"));
    assert_eq!(migrate_legacy_style("hud-dark"), Some("hud-dark"));
    assert_eq!(migrate_legacy_style("realista"), None);
    assert_eq!(migrate_legacy_style("anime"), None);
    assert!(is_core_style_preset(DEFAULT_STYLE_PRESET));
    assert!(
        legacy_style_preset("stickman")
            .unwrap()
            .requisito_base_rostro
            .is_some()
    );
}
