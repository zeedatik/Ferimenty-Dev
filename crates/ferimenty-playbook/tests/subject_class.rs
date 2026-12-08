//! La clase del sujeto que escribe el director: lista cerrada, rastro de lo desconocido y ninguna
//! rotura del esquema cerrado de la dirección aunque la bandera esté apagada.

use ferimenty_domain::SceneDirection;
use ferimenty_playbook::fidelity::fill_derived_fields;
use ferimenty_playbook::subject_class::{
    CLASSES, absorb_with, head_word, infer, is_non_person, normalize,
};
use serde_json::{Value, json};

fn raw(extra: Value) -> Value {
    let mut v = json!({
        "visual_action": {"subject":"pulpo","verb":"tocar el piano","must_show":["pulpo @dibujo","piano de cola"],"shot":"medio"},
        "action": "un pulpo toca el piano", "focal_point": "el pulpo", "composition": "centrada",
        "title": "EL PULPO TOCA EL PIANO", "cast": [], "props": [], "data_point": null,
        "emphasis": "«toca el piano» → el pulpo al piano"
    });
    v.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    v
}

fn direction(mut value: Value) -> Result<SceneDirection, serde_json::Error> {
    fill_derived_fields(&mut value);
    serde_json::from_value(value)
}

#[test]
fn the_list_is_closed_and_accepts_accents_case_and_spaces() {
    assert_eq!(CLASSES.len(), 15);
    assert_eq!(normalize("Cefalópodo"), Some("cefalopodo"));
    assert_eq!(
        normalize(" vehiculo terrestre "),
        Some("vehiculo_terrestre")
    );
    assert_eq!(normalize("REPTIL-ANFIBIO"), Some("reptil_anfibio"));
    assert_eq!(normalize("fenomeno_lugar"), Some("fenomeno_lugar"));
    assert_eq!(normalize("inventada"), None);
    assert_eq!(normalize(""), None);
}

#[test]
fn with_the_flag_on_the_class_becomes_subject_class_with_the_directors_name() {
    let mut value = raw(json!({"subject_class": "cefalopodo"}));
    absorb_with(&mut value, true);
    assert!(value.get("subject_class").is_none());
    let d: SceneDirection = serde_json::from_value(value).unwrap();
    let subject = d.subject.unwrap();
    assert_eq!(
        (subject.name.as_str(), subject.class.as_deref()),
        ("pulpo", Some("cefalopodo"))
    );
}

#[test]
fn an_unknown_class_leaves_a_trace_as_otro_and_never_a_made_up_class() {
    let mut value = raw(
        json!({"subject_class": "ser mitologico", "visual_action": {"subject": "dragon", "verb": "volar", "must_show": ["dragon"]}}),
    );
    absorb_with(&mut value, true);
    let d: SceneDirection = serde_json::from_value(value).unwrap();
    assert_eq!(d.subject.unwrap().class.as_deref(), Some("otro"));
    // Un valor que ni siquiera es texto también acaba en «otro».
    let mut value = raw(
        json!({"subject_class": 7, "visual_action": {"subject": "dragon", "verb": "volar", "must_show": ["dragon"]}}),
    );
    absorb_with(&mut value, true);
    assert_eq!(
        serde_json::from_value::<SceneDirection>(value)
            .unwrap()
            .subject
            .unwrap()
            .class
            .as_deref(),
        Some("otro")
    );
}

#[test]
fn with_the_flag_off_the_key_is_dropped_so_the_closed_schema_still_parses() {
    let mut value = raw(json!({"subject_class": "mamifero"}));
    absorb_with(&mut value, false);
    assert!(value.get("subject_class").is_none());
    assert!(
        serde_json::from_value::<SceneDirection>(value)
            .unwrap()
            .subject
            .is_none()
    );
    // Y por la ruta real de lectura (sin bandera en las pruebas) tampoco rompe.
    assert!(
        direction(raw(json!({"subject_class": "mamifero"})))
            .unwrap()
            .subject
            .is_none()
    );
}

#[test]
fn an_explicit_subject_is_never_overwritten() {
    let mut value =
        raw(json!({"subject_class": "ave", "subject": {"name": "gaviota", "class": "mamifero"}}));
    absorb_with(&mut value, true);
    let subject = serde_json::from_value::<SceneDirection>(value)
        .unwrap()
        .subject
        .unwrap();
    assert_eq!(
        (subject.name.as_str(), subject.class.as_deref()),
        ("gaviota", Some("mamifero"))
    );
}

#[test]
fn the_prompt_module_lists_exactly_the_closed_classes() {
    let module = ferimenty_playbook::asset_str("prompts/director_v2_mod_clase.md").unwrap();
    for class in CLASSES {
        assert!(module.contains(class), "{class}");
    }
    assert!(module.contains("fenomeno_lugar") && module.contains("deja `cast` vacío"));
    // Sin la bandera (las pruebas), el módulo no se inyecta.
    assert!(!ferimenty_playbook::subject_class::enabled());
}

#[test]
fn a_missing_class_still_declares_the_subject_so_the_cascade_can_infer_it() {
    let mut value = raw(
        json!({"visual_action": {"subject": "dragon", "verb": "volar", "must_show": ["dragon"]}}),
    );
    absorb_with(&mut value, true);
    let subject = serde_json::from_value::<SceneDirection>(value)
        .unwrap()
        .subject
        .unwrap();
    assert_eq!((subject.name.as_str(), subject.class), ("dragon", None));
    // Sin sujeto en la acción visual no se inventa uno.
    let mut empty = raw(json!({"visual_action": {"subject": "", "verb": "x", "must_show": []}}));
    absorb_with(&mut empty, true);
    assert!(
        serde_json::from_value::<SceneDirection>(empty)
            .unwrap()
            .subject
            .is_none()
    );
}

#[test]
fn a_non_person_class_empties_the_cast_and_a_person_or_place_keeps_it() {
    let cast = json!([{"who": "cuerpo", "intent": "de pie", "size": "large"}]);
    for (class, kept) in [
        ("cefalopodo", false),
        ("instrumento", false),
        ("persona", true),
        ("fenomeno_lugar", true),
        ("otro", true),
    ] {
        let mut value = raw(
            json!({"subject_class": class, "cast": cast, "visual_action": {"subject": "dragon", "verb": "volar", "must_show": ["dragon"]}}),
        );
        absorb_with(&mut value, true);
        let d = serde_json::from_value::<SceneDirection>(value).unwrap();
        assert_eq!(!d.cast.is_empty(), kept, "{class}");
    }
}

#[test]
fn known_nouns_have_a_class_in_singular_plural_and_with_noise() {
    for (name, class) in [
        ("tortuga", "reptil_anfibio"),
        ("La mariposa naranja", "insecto"),
        ("mariposas", "insecto"),
        ("Pulpo @dibujo", "cefalopodo"),
        ("bicicleta roja", "vehiculo_terrestre"),
        ("jirafas", "mamifero"),
        ("faro", "edificio"),
        ("robot", "maquina"),
        ("el piano de cola", "instrumento"),
    ] {
        assert_eq!(infer(name), Some(class), "{name}");
    }
    // Nombres de persona del reparto y palabras sueltas no son especies.
    for name in [
        "León",
        "Paloma",
        "Lía",
        "gris @dibujo",
        "ella",
        "sol",
        "público",
        "",
    ] {
        assert_eq!(infer(name), None, "{name}");
    }
    assert_eq!(head_word("gris @dibujo").as_deref(), Some("gris"));
    assert_eq!(head_word("@dibujo"), None);
}

#[test]
fn the_code_class_beats_the_model_class_for_a_known_noun() {
    // El 4B llamó «persona» a una tortuga y «ave» a una mariposa (F0.2): manda el sustantivo.
    for (subject, model, expected, cast_is_empty) in [
        ("tortuga", "persona", "reptil_anfibio", true),
        ("mariposa naranja", "ave", "insecto", true),
        ("lila", "mamifero", "mamifero", true),
        ("Lía", "persona", "persona", false),
    ] {
        let mut value = raw(json!({
            "subject_class": model,
            "cast": [{"who": "cuerpo", "intent": "de pie", "size": "large"}],
            "visual_action": {"subject": subject, "verb": "mirar", "must_show": [subject]}
        }));
        absorb_with(&mut value, true);
        let d = serde_json::from_value::<SceneDirection>(value).unwrap();
        assert_eq!(
            d.subject.unwrap().class.as_deref(),
            Some(expected),
            "{subject}"
        );
        assert_eq!(d.cast.is_empty(), cast_is_empty, "{subject}");
    }
    // Sin clase del modelo, un sustantivo conocido recibe la suya; uno desconocido queda sin clase.
    let mut missing = raw(
        json!({"visual_action": {"subject": "jirafa", "verb": "comer", "must_show": ["jirafa"]}}),
    );
    absorb_with(&mut missing, true);
    assert_eq!(
        serde_json::from_value::<SceneDirection>(missing)
            .unwrap()
            .subject
            .unwrap()
            .class
            .as_deref(),
        Some("mamifero")
    );
}

#[test]
fn only_species_vehicles_machines_instruments_and_buildings_are_non_person() {
    for class in CLASSES {
        let expected = !matches!(class, "persona" | "fenomeno_lugar" | "otro");
        assert_eq!(is_non_person(class), expected, "{class}");
    }
}
