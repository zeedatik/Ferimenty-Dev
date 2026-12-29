//! FI.2.4: el prompt v2 del director. Fija su tamaño, sus módulos, que sus ejemplos sean válidos y
//! variados, y que no repita las contradicciones que documenta la auditoría de prompts.

use ferimenty_domain::*;
use ferimenty_playbook::StyleTokens;
use ferimenty_playbook::brief::{BriefInput, BriefOptions, compose_with};
use ferimenty_playbook::prompts::{V2_PARTS, director_modules, director_system_v2, v2_part};
use serde_json::{Value, json};

fn tokens(text: &str) -> usize {
    text.chars().count().div_ceil(3)
}

fn project(narration: &str, kind: &str) -> Project {
    let t = "2026-11-19T08:00:00Z";
    serde_json::from_value(json!({
        "id":"p1","nombre":"demo","prompt_inicial":"idea","duracion_objetivo_seg":60.0,
        "estado":"SEGMENTADO","version":1,"ajustes":ProjectSettings::default(),
        "guion":{"versiones":[],"aprobado_por_usuario":false,"version_aprobada":null},
        "personajes":[],
        "beats":[{"id":"b01","texto_narracion":narration,"concepto":"c","tipo":kind,"emocion":"calm",
                  "fase":"mecanismo","personajes_presentes":[],"duracion_estimada_seg":3.0}],
        "siguiente_beat":2,"creado_en":t,"actualizado_en":t
    }))
    .unwrap()
}

fn brief(narration: &str, kind: &str, shot: ShotKind, sequence: bool) -> SceneBrief {
    let p = project(narration, kind);
    let tokens = StyleTokens::load(&p.ajustes.estilo.preset, None).unwrap();
    compose_with(
        &BriefInput {
            project: &p,
            beat: &p.beats[0],
            shot,
            tokens: &tokens,
            findings: &[],
        },
        BriefOptions {
            sequence,
            ..BriefOptions::default()
        },
    )
}

#[test]
fn the_v2_prompt_is_a_fraction_of_the_old_one_and_each_part_has_a_ceiling() {
    let old = tokens(&format!(
        "{}{}",
        ferimenty_playbook::asset_str("prompts/criterio_visual.md").unwrap(),
        ferimenty_playbook::asset_str("prompts/director_escena.md").unwrap()
    ));
    let plain = director_system_v2(&brief(
        "Una niña lee un libro.",
        "solo",
        ShotKind::Single,
        false,
    ));
    assert!(
        director_modules(&brief(
            "Una niña lee un libro.",
            "solo",
            ShotKind::Single,
            false
        ))
        .is_empty()
    );
    assert!(
        tokens(&plain) <= 1900,
        "núcleo y ejemplos: {} tokens",
        tokens(&plain)
    );
    assert!(
        tokens(&plain) * 2 < old,
        "v2 {} frente a {old}",
        tokens(&plain)
    );
    assert!(
        // Creció con la regla de que la voz en off nunca es un personaje.
        tokens(v2_part("nucleo")) <= 850,
        "núcleo {}",
        tokens(v2_part("nucleo"))
    );
    assert!(tokens(v2_part("ejemplos")) <= 1050);
    for module in V2_PARTS.iter().filter(|p| p.starts_with("mod_")) {
        assert!(
            tokens(v2_part(module)) <= 150,
            "{module}: {}",
            tokens(v2_part(module))
        );
    }
    // Con todos los módulos sigue por debajo de la mitad del prompt de siempre.
    let all: usize = V2_PARTS.iter().map(|p| tokens(v2_part(p))).sum();
    assert!(all * 2 < old + 600, "todo junto {all} frente a {old}");
}

#[test]
fn modules_are_injected_only_by_their_deterministic_triggers() {
    let modules =
        |text: &str, kind: &str, shot, seq| director_modules(&brief(text, kind, shot, seq));
    assert_eq!(
        modules("El tren cruza el puente.", "solo", ShotKind::Single, false),
        ["recorrido"]
    );
    assert_eq!(
        modules(
            "Un dragón sobrevuela la aldea.",
            "solo",
            ShotKind::Single,
            false
        ),
        ["criatura"]
    );
    assert_eq!(
        modules(
            "La piedra cae sobre el riel.",
            "solo",
            ShotKind::Single,
            false
        ),
        ["relacion"]
    );
    assert_eq!(
        modules("El sello roto.", "prop", ShotKind::Single, false),
        ["elipsis"]
    );
    assert_eq!(
        modules("Ella mira.", "solo", ShotKind::Before, false),
        ["montaje"]
    );
    // «continuidad» solo si el mensaje trae planos anteriores.
    assert!(!modules("Ella mira.", "solo", ShotKind::Single, true).contains(&"continuidad"));
    let system = director_system_v2(&brief(
        "Un robot cruza el puente.",
        "solo",
        ShotKind::Single,
        false,
    ));
    assert!(system.contains("CRIATURA O MÁQUINA") && system.contains("RECORRIDO Y PERSPECTIVA"));
    assert!(!system.contains("MONTAJE") && !system.contains("ELIPSIS"));
    // Orden fijo: núcleo, módulos, ejemplos.
    assert!(
        system.find("QUÉ MOSTRAR") < system.find("RECORRIDO")
            && system.find("CRIATURA") < system.find("EJEMPLOS")
    );
}

#[test]
fn the_v2_prompt_does_not_repeat_the_documented_contradictions() {
    let nucleo = v2_part("nucleo");
    for banned in [
        "Catálogo cerrado",
        "aunque el elemento no exista",
        "Cambia respecto de lo anterior",
        "fondo ambiental del catálogo",
    ] {
        assert!(!nucleo.contains(banned), "{banned}");
    }
    // C1: dos listas distintas, dichas una vez. C2: la metáfora no va en props. C3: lo anterior es
    // condicional a que el mensaje lo traiga. C4: el lugar es libre.
    assert!(
        nucleo.contains("Vocabulario libre")
            && nucleo.contains("Solo `cast[].who` y `props` salen del CATÁLOGO")
    );
    assert!(nucleo.contains("Atuendos y metáforas van aquí, no en props"));
    assert!(nucleo.contains("Si viene «plano anterior»"));
    assert!(nucleo.contains("con tus palabras") && nucleo.contains("lugares de la historia"));
    assert!(
        nucleo.contains("nunca un lugar"),
        "el sujeto nunca es un lugar"
    );
}

#[test]
fn the_six_examples_parse_and_cover_the_cases_the_old_ones_missed() {
    let text = v2_part("ejemplos");
    let jsons: Vec<Value> = text
        .lines()
        .filter(|l| l.starts_with('{'))
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect();
    assert_eq!(jsons.len(), 6);
    for example in &jsons {
        let action: VisualAction =
            serde_json::from_value(example["visual_action"].clone()).unwrap();
        assert!((1..=4).contains(&action.must_show.len()));
        assert!(
            action
                .must_show
                .iter()
                .all(|m| m.chars().count() <= 24 + " @dibujo".len())
        );
        assert!(action.subject.chars().count() <= 40);
        let figures: Vec<DirectedFigure> = serde_json::from_value(example["cast"].clone()).unwrap();
        assert!(figures.len() <= 3);
        let title = example["title"].as_str().unwrap();
        assert!(title.split_whitespace().count() <= 7 && title.chars().count() <= 64);
    }
    let any = |f: &dyn Fn(&Value) -> bool| jsons.iter().any(f);
    // sujeto no humano sin símbolo, lugar fuera del catálogo, negación, dato numérico, diálogo, continuación
    assert!(any(&|e| e["cast"].as_array().unwrap().is_empty()
        && e["visual_action"]["must_show"][0]
            .as_str()
            .unwrap()
            .ends_with("@dibujo")));
    assert!(any(&|e| e["visual_action"]["place"] == "faro en la costa"));
    assert!(any(&|e| e["emphasis"]
        .as_str()
        .unwrap()
        .contains("sin llave")
        && !e["visual_action"]["must_show"]
            .to_string()
            .contains("llave")));
    assert!(any(&|e| e["data_point"].is_string()));
    assert!(any(&|e| e["cast"].as_array().unwrap().len() == 2));
    assert!(text.contains("plano anterior b01"));
}
