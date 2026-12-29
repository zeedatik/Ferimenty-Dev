//! The example library and every scene in docs/biblioteca-3d.md stay valid.
use ferimenty_scene::{direction_3d, models_3d};
use serde_json::{Value, json};

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}
fn library() -> models_3d::Library {
    macro_rules! example {
        ($file:literal) => {
            parse(include_str!(concat!(
                "../../../tools/ferimenty-3d/examples/biblioteca/",
                $file
            )))
        };
    }
    models_3d::Library::from_value(&json!({
        "models":{"hamburguesa":example!("modelo-hamburguesa.json"),"dragon":example!("modelo-dragon.json")},
        "sets":{"cocina":example!("escenario-cocina.json"),"faro":example!("escenario-faro.json")}}))
    .unwrap()
}

#[test]
fn examples_are_clean_and_documented_scenes_compile() {
    let library = library();
    for name in library.models.keys() {
        models_3d::review::model_sheet(name, &library).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    for name in library.sets.keys() {
        models_3d::review::set_sheet(name, &library).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    let schema = parse(include_str!(
        "../../../tools/ferimenty-3d/story.schema.json"
    ));
    let validator = jsonschema::validator_for(&schema).unwrap();
    let text = include_str!("../../../docs/biblioteca-3d.md");
    for (i, block) in text.split("```json\n").skip(1).enumerate() {
        let mut doc = parse(block.split("```").next().unwrap());
        if let Some(e) = validator.iter_errors(&doc).next() {
            panic!("example {i} {} {e}", e.instance_path());
        }
        models_3d::expand_with(&mut doc, &library).unwrap_or_else(|e| panic!("example {i}: {e}"));
        direction_3d::compile(&mut doc).unwrap_or_else(|e| panic!("example {i}: {e}"));
    }
}

#[test]
fn every_problem_is_reported_at_once() {
    let mut doc = json!({"v":2,"models":{"x":{"parts":[{"shape":"estrella"},{"shape":"ball","size":1,"color":"rojo"}]}},
        "performance":[{"id":"a","model":"x"},{"id":"b","model":"nadie"}]});
    let error = models_3d::expand(&mut doc).unwrap_err();
    for part in ["parts[0]", "parts[1]", "nadie"] {
        assert!(error.contains(part), "{error}");
    }
}

#[test]
fn objects_without_limbs_have_a_sheet_and_pieces_keep_real_sizes() {
    use ferimenty_scene::models_3d::{Library, review};
    let library = Library::from_value(&serde_json::json!({"models":{
        "nube":{"colors":{"color":"#FFFFFF"},"parts":[{"shape":"ball","size":0.5,"at":[0,0.5,0]}],
            "face":{"at":[0,0.5,0.49]}},
        "poste":{"parts":[{"color":"#AA5522","parts":[{"shape":"capsule","at":[0,1,0],"size":[0.4,1,0.4]}]}]}}}))
    .unwrap();
    let sheet = review::model_sheet("nube", &library).unwrap();
    assert_eq!(sheet.len(), 4);
    let curve = sheet[0].doc["performance"][0]["face_at"][4]
        .as_f64()
        .unwrap();
    assert!((curve - 0.5).abs() < 0.02, "{curve}");
    let post = review::model_sheet("poste", &library).unwrap();
    let part = &post[0].doc["performance"][0]["parts"][0];
    assert_eq!(part["color"], "#AA5522");
    assert!((part["size"][0].as_f64().unwrap() - 0.889).abs() < 0.01);
}

#[test]
fn glowing_colors_of_models_and_sets_become_lamps() {
    let mut doc = json!({
        "models":{"farol":{"glow":["$luz"],
            "parts":[{"shape":"box","at":[0,0.5,0],"size":[0.1,0.5,0.1]},
                     {"shape":"ball","at":[0,1.1,0],"size":0.2,"color":"$luz"}],
            "colors":{"color":"#444444","luz":"#FFE9A0"}}},
        "sets":{"dia":{"sky":"#AACCEE","colors":{"sol":"#FFF1B0"},"glow":["$sol"],
            "nodes":[{"shape":"ball","at":[0,2,0],"size":0.4,"color":"$sol"}]}},
        "performance":[{"id":"F","model":"farol"}],"direct":{"set":"dia"}});
    models_3d::expand_with(&mut doc, &models_3d::Library::default()).unwrap();
    assert_eq!(
        doc["effects"]["materials"],
        json!({"#FFE9A0":"lamp","#FFF1B0":"lamp"})
    );
    assert!(doc["performance"][0].get("glow").is_none());
}
