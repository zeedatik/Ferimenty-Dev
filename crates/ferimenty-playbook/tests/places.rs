//! FI.2.3: lugares de la historia para el director. Con la bandera apagada el brief y su `hash` no
//! cambian; encendida, el director lee los lugares de la memoria con su luz, hora y clima.

use ferimenty_domain::*;
use ferimenty_playbook::StyleTokens;
use ferimenty_playbook::brief::{
    BriefInput, BriefOptions, compose_with, estimate_tokens, places_text, render_director_input,
    story_places,
};
use serde_json::json;

fn project(locations: serde_json::Value, approved: bool) -> Project {
    let t = "2026-11-19T08:00:00Z";
    let continuity = json!({
        "protagonist": {"name":"Mara"}, "characters": [], "locations": locations, "recurring_props": [],
        "tone": "", "motifs": [],
        "meta": {"text_sha256":"x","depth":"basica","extractor":"t","architecture":"B","created_at":t}
    });
    serde_json::from_value(json!({
        "id":"p1","nombre":"demo","prompt_inicial":"idea","duracion_objetivo_seg":60.0,
        "estado":"SEGMENTADO","version":1,"ajustes":ProjectSettings::default(),
        "guion":{"versiones":[{"version":1,"texto":"x","feedback":null,"continuity":continuity,"creado_en":t}],
                 "aprobado_por_usuario":approved,"version_aprobada":1},
        "personajes":[],
        "beats":[{"id":"b01","texto_narracion":"El farero sube la escalera.","concepto":"farero",
                  "tipo":"solo","emocion":"calm","fase":"mecanismo","personajes_presentes":[],
                  "duracion_estimada_seg":3.0}],
        "siguiente_beat":2,"creado_en":t,"actualizado_en":t
    }))
    .unwrap()
}

fn locations() -> serde_json::Value {
    json!([
        {"id":"l2","name":"puerto","kind":"secundaria","description":"muelle de madera","light":"gris","time_of_day":"amanecer","weather":"niebla"},
        {"id":"l1","name":"faro de la costa","kind":"principal","description":"torre blanca sobre un acantilado","light":"cálida","time_of_day":"noche","weather":"tormenta"}
    ])
}

fn brief_of(p: &Project, places: bool) -> SceneBrief {
    let tokens = StyleTokens::load(&p.ajustes.estilo.preset, None).unwrap();
    compose_with(
        &BriefInput {
            project: p,
            beat: &p.beats[0],
            shot: ShotKind::Single,
            tokens: &tokens,
            findings: &[],
        },
        BriefOptions {
            places,
            ..BriefOptions::default()
        },
    )
}

#[test]
fn the_director_reads_the_story_places_with_light_time_and_weather() {
    let p = project(locations(), true);
    let places = story_places(&p);
    assert_eq!(
        places[0].name, "faro de la costa",
        "el principal va primero"
    );
    assert_eq!(
        places_text(&places),
        "lugares de la historia: faro de la costa (cálida, noche, tormenta); puerto (gris, amanecer, niebla)\n"
    );
}

#[test]
fn flag_off_keeps_the_brief_and_its_hash_and_flag_on_adds_the_line() {
    let p = project(locations(), true);
    let off = brief_of(&p, false);
    assert!(off.places.is_empty());
    assert!(!render_director_input(&off).contains("lugares de la historia"));
    let on = brief_of(&p, true);
    assert_eq!(on.places.len(), 2);
    assert_ne!(off.hash, on.hash);
    let text = render_director_input(&on);
    assert!(text.contains("lugares de la historia: faro de la costa"));
    assert!(text.find("lugares de la historia") < text.find("CATÁLOGO"));
    // Solo el director los lee.
    let direction = SceneDirection::basic("a", "f", "c");
    assert_eq!(
        ferimenty_playbook::brief::render_author_input(&off, &direction),
        ferimenty_playbook::brief::render_author_input(&on, &direction)
    );
    assert_eq!(brief_of(&p, true).hash, on.hash);
}

#[test]
fn without_an_approved_memory_there_are_no_places_and_nothing_changes() {
    let p = project(locations(), false);
    assert!(story_places(&p).is_empty());
    assert_eq!(brief_of(&p, true).hash, brief_of(&p, false).hash);
}

#[test]
fn long_memory_text_is_clipped_and_stays_inside_the_budget() {
    let long = "palabra ".repeat(40);
    let many: Vec<_> = (0..8)
        .map(|i| json!({"id":format!("l{i}"),"name":long,"kind":"secundaria","description":long,"light":long,"time_of_day":long,"weather":long}))
        .collect();
    let p = project(json!(many), true);
    assert_eq!(story_places(&p).len(), 3);
    let off = estimate_tokens(&render_director_input(&brief_of(&p, false)));
    let on = estimate_tokens(&render_director_input(&brief_of(&p, true)));
    assert!(
        on - off <= 130,
        "los lugares añaden {} tokens estimados",
        on - off
    );
}
