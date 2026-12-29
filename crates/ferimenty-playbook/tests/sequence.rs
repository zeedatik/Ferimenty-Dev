//! FI.2.1: contexto de secuencia del brief. Fija el mensaje exacto que lee el director y su
//! presupuesto de tokens; con la bandera apagada el brief y su `hash` no cambian.

use ferimenty_domain::*;
use ferimenty_playbook::StyleTokens;
use ferimenty_playbook::brief::{
    BriefInput, BriefOptions, compose_with, estimate_tokens, render_director_input,
};
use ferimenty_playbook::sequence;
use serde_json::json;

const SPEC: &str = include_str!("../../ferimenty-domain/src/model/fixtures/scene_spec_duo.json");

fn scene(subject: &str, place: &str, props: &[&str]) -> SceneState {
    let mut spec: SceneSpec = serde_json::from_str(SPEC).unwrap();
    spec.props = props
        .iter()
        .enumerate()
        .map(|(i, id)| PropRef {
            id: (*id).into(),
            slot: ["above-left", "above-right", "below-left"][i % 3].into(),
            tint: None,
            count: None,
            size: None,
            faces: None,
        })
        .collect();
    let direction: SceneDirection = serde_json::from_value(json!({
        "action":"a","focal_point":"f","composition":"c",
        "visual_action":{"subject":subject,"verb":"mirar","place":place,"must_show":[subject]}
    }))
    .unwrap();
    SceneState {
        spec,
        direction: Some(direction),
        spec_hash: String::new(),
        origen: SceneOrigin::Llm,
        intentos: 1,
        estado: SceneStatus::Capturada,
        informe: None,
        png: None,
        historial: vec![],
    }
}

fn beat(n: u32, text: &str, concept: &str, scene: Option<SceneState>) -> Beat {
    Beat {
        id: BeatId::new(format!("b{n:02}")),
        texto_narracion: text.into(),
        concepto: concept.into(),
        tipo: BeatType::Solo,
        emocion: Emotion::Calm,
        fase: Phase::Mecanismo,
        personajes_presentes: vec![],
        duracion_estimada_seg: 3.0,
        audio: None,
        escena: scene,
        visual_split: None,
        voz: None,
    }
}

fn project(beats: Vec<Beat>) -> Project {
    let t = "2026-11-19T08:00:00Z";
    serde_json::from_value(json!({
        "id":"p1","nombre":"demo",
        "prompt_inicial":"Un pangolín se enrolla como una bola cuando un leopardo se acerca en la sabana.",
        "duracion_objetivo_seg":60.0,"estado":"SEGMENTADO","version":1,
        "ajustes":ProjectSettings::default(),
        "guion":{"versiones":[],"aprobado_por_usuario":false,"version_aprobada":null},
        "personajes":[],"beats":beats,"siguiente_beat":9,"creado_en":t,"actualizado_en":t
    }))
    .unwrap()
}

fn four_beats() -> Project {
    project(vec![
        beat(
            1,
            "El pangolín camina por la sabana al atardecer.",
            "pangolín camina",
            Some(scene("pangolín", "sabana", &["ic-sun"])),
        ),
        beat(
            2,
            "Un leopardo se acerca entre la hierba alta.",
            "leopardo se acerca",
            Some(scene("leopardo", "sabana", &["ic-grass"])),
        ),
        beat(
            3,
            "El pangolín se enrolla como una bola.",
            "pangolín enrollado",
            Some(scene("pangolín", "sabana", &[])),
        ),
        beat(
            4,
            "El leopardo se aleja confundido.",
            "leopardo se aleja",
            None,
        ),
    ])
}

fn brief_of(p: &Project, idx: usize, on: bool) -> SceneBrief {
    let tokens = StyleTokens::load(&p.ajustes.estilo.preset, None).unwrap();
    compose_with(
        &BriefInput {
            project: p,
            beat: &p.beats[idx],
            shot: ShotKind::Single,
            tokens: &tokens,
            findings: &[],
        },
        BriefOptions {
            sequence: on,
            ..BriefOptions::default()
        },
    )
}

#[test]
fn the_director_reads_exactly_this_sequence_block() {
    let p = four_beats();
    let seq = sequence::context(&p, "b03", ShotKind::Single).unwrap();
    let text = sequence::render(&seq);
    let expected = "\
secuencia: plano 3 de 4 · fase mecanismo
idea del video: «Un pangolín se enrolla como una bola cuando un leopardo se acerca en la sabana.»
plano anterior b02: «Un leopardo se acerca entre la hierba alta.» · se vio: sujeto leopardo; lugar sabana; elementos cuerpo, defensa, grass; plantilla duo-dialogue
antes b01: «El pangolín camina por la sabana al atardecer.» · se vio: sujeto pangolín; lugar sabana; elementos cuerpo, defensa, sun; plantilla duo-dialogue
plano siguiente: «leopardo se aleja»
ya mostrado en los últimos planos: sujetos leopardo, pangolín; lugares sabana; objetos cuerpo, defensa, grass, sun
";
    assert_eq!(text, expected);
}

#[test]
fn the_block_fits_its_token_budget_even_with_long_text() {
    let long = "palabra ".repeat(60);
    let many = ["ic-a", "ic-b", "ic-c", "ic-d", "ic-e", "ic-f", "ic-g"];
    let p = project(vec![
        beat(1, &long, &long, Some(scene(&long, &long, &many))),
        beat(2, &long, &long, Some(scene(&long, &long, &many))),
        beat(3, &long, &long, Some(scene(&long, &long, &many))),
        beat(4, &long, &long, None),
    ]);
    let text = sequence::render(&sequence::context(&p, "b03", ShotKind::Single).unwrap());
    assert!(
        estimate_tokens(&text) <= 450,
        "{} tokens estimados: {text}",
        estimate_tokens(&text)
    );
    assert!(
        estimate_tokens(&text) >= 100,
        "el caso largo sí llena el bloque"
    );
}

#[test]
fn the_current_scene_of_the_same_plane_is_never_its_own_previous() {
    // Al regenerar b02, su escena vigente no cuenta; b04 aún no se generó y no aparece como previo.
    let p = four_beats();
    let seq = sequence::context(&p, "b02", ShotKind::Single).unwrap();
    assert_eq!(seq.previous.len(), 1);
    assert_eq!(seq.previous[0].beat_id, "b01");
    assert_eq!(seq.position.as_ref().unwrap().index, 2);
    assert_eq!(seq.next.as_deref(), Some("pangolín enrollado"));
    let first = sequence::context(&p, "b01", ShotKind::Single).unwrap();
    assert!(first.previous.is_empty() && first.already_shown.is_none());
    // sin plano posterior, no hay «siguiente»
    assert!(
        sequence::context(&p, "b04", ShotKind::Single)
            .unwrap()
            .next
            .is_none()
    );
}

#[test]
fn unknown_beats_and_missing_second_shots_have_no_context() {
    let p = four_beats();
    assert!(sequence::context(&p, "b99", ShotKind::Single).is_none());
    assert!(sequence::context(&p, "b02", ShotKind::After).is_none());
}

#[test]
fn flag_off_keeps_the_brief_and_its_hash_and_flag_on_adds_the_block() {
    let p = four_beats();
    let off = brief_of(&p, 2, false);
    assert!(off.sequence.is_none());
    let on = brief_of(&p, 2, true);
    assert!(on.sequence.is_some());
    assert_ne!(off.hash, on.hash, "el contexto entra al hash");
    assert!(!render_director_input(&off).contains("secuencia:"));
    let text = render_director_input(&on);
    assert!(text.contains("secuencia: plano 3 de 4") && text.contains("plano anterior b02"));
    // Solo el director lo lee: el autor sigue con el mismo texto.
    let direction = SceneDirection::basic("a", "f", "c");
    assert_eq!(
        ferimenty_playbook::brief::render_author_input(&off, &direction),
        ferimenty_playbook::brief::render_author_input(&on, &direction)
    );
    // Determinista.
    assert_eq!(brief_of(&p, 2, true).hash, on.hash);
}

#[test]
fn the_added_context_stays_inside_the_director_budget() {
    let p = four_beats();
    let off = estimate_tokens(&render_director_input(&brief_of(&p, 2, false)));
    let on = estimate_tokens(&render_director_input(&brief_of(&p, 2, true)));
    assert!(
        on - off <= 250,
        "el contexto añade {} tokens estimados",
        on - off
    );
    assert!(on <= ferimenty_playbook::brief::DIRECTOR_INPUT_TOKENS);
}
