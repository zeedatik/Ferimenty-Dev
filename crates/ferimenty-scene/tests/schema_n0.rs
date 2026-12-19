//! N0 (andamiaje del slice A, cedido a C en N1): el esquema normativo acepta los JSON de ejemplo
//! de docs/14 y rechaza los campos fuera de contrato. Valida contra el MISMO JSON que usa el dominio.

use ferimenty_domain::SceneSpec;
use ferimenty_playbook::SCENE_SCHEMA;
use serde_json::{Value, json};

const DUO: &str = include_str!("../../ferimenty-domain/src/model/fixtures/scene_spec_duo.json");
const FRAGMENT: &str =
    include_str!("../../ferimenty-domain/src/model/fixtures/scene_spec_fragment.json");

fn validator() -> jsonschema::Validator {
    let schema: Value = serde_json::from_str(SCENE_SCHEMA).unwrap();
    jsonschema::validator_for(&schema).unwrap()
}

#[test]
fn examples_are_valid() {
    let v = validator();
    for raw in [DUO, FRAGMENT] {
        let doc: Value = serde_json::from_str(raw).unwrap();
        assert!(
            v.is_valid(&doc),
            "{:?}",
            v.iter_errors(&doc)
                .map(|e| e.to_string())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn rust_type_serializes_to_schema_valid_json() {
    let v = validator();
    for raw in [DUO, FRAGMENT] {
        let spec: SceneSpec = serde_json::from_str(raw).unwrap();
        let doc = serde_json::to_value(&spec).unwrap();
        assert!(v.is_valid(&doc));
    }
}

#[test]
fn schema_rejects_out_of_contract() {
    let v = validator();
    let base: Value = serde_json::from_str(DUO).unwrap();
    let mutate = |f: &dyn Fn(&mut Value)| {
        let mut d = base.clone();
        f(&mut d);
        d
    };
    assert!(
        !v.is_valid(&mutate(&|d| d["sfx"] = json!([]))),
        "additionalProperties"
    );
    assert!(
        !v.is_valid(&mutate(&|d| d["template"] = json!("inventada"))),
        "template cerrado"
    );
    assert!(
        !v.is_valid(&mutate(&|d| d["est_duration"] = json!(9))),
        "est_duration <= 8"
    );
    assert!(
        !v.is_valid(&mutate(&|d| d["title"]["text"] = json!("X".repeat(65)))),
        "title <= 64"
    );
    assert!(
        !v.is_valid(&mutate(&|d| d["chip"] = json!("X".repeat(29)))),
        "chip <= 28"
    );
    assert!(
        !v.is_valid(&mutate(&|d| d["marks"] = json!(["a", "b", "c", "d", "e"]))),
        "marks <= 4"
    );
    assert!(
        !v.is_valid(&mutate(&|d| d["props"] = json!([
            {"id":"a","slot":"x"},{"id":"b","slot":"x"},{"id":"c","slot":"x"},{"id":"d","slot":"x"}
        ]))),
        "props <= 3"
    );
    assert!(
        !v.is_valid(&mutate(&|d| d["camera"]["move"] = json!("spin"))),
        "camera.move cerrado"
    );
    assert!(
        !v.is_valid(&mutate(&|d| {
            d.as_object_mut().unwrap().remove("hero");
        })),
        "hero requerido"
    );
}

#[test]
fn perspective_and_atmosphere_are_closed_and_optional() {
    let v = validator();
    let mut doc: Value = serde_json::from_str(include_str!(
        "../../../bench/fidelidad/iluminacion/P01.json"
    ))
    .unwrap();
    assert!(v.is_valid(&doc));
    doc["viewpoint"] = json!("turn-away");
    doc["elevation"] = json!("high");
    doc["atmosphere"] = json!(["rain", "water", "wind", "smoke", "vegetation"]);
    assert!(v.is_valid(&doc));
    let spec: SceneSpec = serde_json::from_value(doc.clone()).unwrap();
    assert_eq!(spec.atmosphere.len(), 5);
    for (key, invalid) in [
        ("viewpoint", json!("orbit")),
        ("elevation", json!("overhead")),
        ("atmosphere", json!(["wind", "wind"])),
        ("atmosphere", json!(["script"])),
    ] {
        let mut bad = doc.clone();
        bad[key] = invalid;
        assert!(!v.is_valid(&bad));
    }
}
