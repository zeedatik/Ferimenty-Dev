//! FI.2.2: hoja de hechos del plano. Fija el mensaje exacto del director, que el sujeto nunca es un
//! lugar y que con la bandera apagada el brief y su `hash` no cambian.

use ferimenty_domain::*;
use ferimenty_playbook::StyleTokens;
use ferimenty_playbook::brief::{
    BriefInput, BriefOptions, compose_with, estimate_tokens, render_director_input,
};
use ferimenty_playbook::facts::{self, extract, is_place, sheet};
use serde_json::json;

fn attr(of: &str, kind: FactAttributeKind, value: &str) -> FactAttribute {
    FactAttribute {
        of: of.into(),
        kind,
        value: value.into(),
    }
}

#[test]
fn colors_counts_sizes_places_and_absences_come_from_the_narration() {
    let f = extract(
        "Una luthier talla un violín de madera clara, no usa clavos sino solo cola, pone cuatro cuerdas rojas y toca la nota.",
    );
    assert_eq!(f.subjects, ["luthier"]);
    assert_eq!(f.absent, ["clavos"]);
    assert!(
        f.attributes
            .contains(&attr("cuerdas", FactAttributeKind::Count, "4"))
    );
    assert!(
        f.attributes
            .contains(&attr("cuerdas", FactAttributeKind::Color, "rojas"))
    );
    assert!(
        !f.objects.contains(&"clavos".to_string()),
        "lo negado no es un objeto"
    );

    let f = extract("Un ajolote rosado nada en un acuario de museo. Clara lo mira.");
    assert_eq!(f.place.as_deref(), Some("acuario"));
    assert!(f.subjects.contains(&"clara".to_string()));
    assert!(
        f.attributes
            .contains(&attr("ajolote", FactAttributeKind::Color, "rosado"))
    );
}

#[test]
fn surface_forms_keep_their_accents() {
    let f = extract("El pangolín se enrolla en la sabana.");
    assert_eq!(f.subjects, ["pangolín"]);
    assert_eq!(f.place.as_deref(), Some("sabana"));
}

#[test]
fn the_subject_is_never_a_place_or_something_negated() {
    // Los dos casos reales de F0.6 donde el director eligió un lugar como sujeto.
    let taller = sheet(
        "El taller olía a madera y a limpio, pero cuando Julia cerró los ojos, escuchó un eco.",
        None,
        &[],
    );
    assert_eq!(taller.subject.as_deref(), Some("julia"));
    let lago = sheet(
        "Un lago helado se extendía ante ella. La aurora boreal verde se abría sobre las montañas.",
        None,
        &[],
    );
    assert_eq!(lago.subject.as_deref(), Some("aurora"));
    assert!(
        is_place("lago helado", &[]) && is_place("el taller", &[]) && !is_place("pangolín", &[])
    );
    // Un lugar que solo conoce la memoria del guion también se excluye.
    assert!(is_place("hangar", &["hangar"]) && !is_place("hangar", &[]));
    let sin = sheet("Sin llave, el doctor abre la puerta.", None, &[]);
    assert_eq!(sin.subject.as_deref(), Some("doctor"));
    assert_eq!(sin.absent, ["llave"]);
    // Sin sujeto narrado no se inventa uno.
    assert_eq!(sheet("Entonces sigue sin parar.", None, &[]).subject, None);
}

#[test]
fn what_changes_is_what_the_previous_plane_did_not_have() {
    let f = sheet(
        "Un leopardo se acerca entre la hierba alta.",
        Some("El pangolín camina por la sabana."),
        &[],
    );
    let changes = f.changes.unwrap();
    assert!(
        changes.starts_with("aparece") && changes.contains("leopardo"),
        "{changes}"
    );
    assert!(
        sheet("El pangolín camina.", Some("El pangolín camina."), &[])
            .changes
            .is_none()
    );
    assert!(sheet("El pangolín camina.", None, &[]).changes.is_none());
}

#[test]
fn the_director_reads_exactly_this_fact_line() {
    let f = sheet(
        "Una luthier pone cuatro cuerdas rojas en el taller, sin clavos.",
        Some("El taller huele a madera."),
        &[],
    );
    let expected = "hechos del plano (de la narración): sujeto: luthier · objetos: cuerdas · atributos: cuerdas cantidad 4; cuerdas color rojas · lugar: taller · ausentes (no mostrar): clavos · cambia: aparece luthier, cuerdas\n";
    assert_eq!(facts::render(&f), expected);
    assert_eq!(facts::render(&FactSheet::default()), "");
}

fn project(narrations: &[&str]) -> Project {
    let t = "2026-11-19T08:00:00Z";
    let beats: Vec<Beat> = narrations
        .iter()
        .enumerate()
        .map(|(i, text)| Beat {
            id: BeatId::new(format!("b{:02}", i + 1)),
            texto_narracion: (*text).into(),
            concepto: "c".into(),
            tipo: BeatType::Solo,
            emocion: Emotion::Calm,
            fase: Phase::Mecanismo,
            personajes_presentes: vec![],
            duracion_estimada_seg: 3.0,
            audio: None,
            escena: None,
            visual_split: None,
            voz: None,
        })
        .collect();
    serde_json::from_value(json!({
        "id":"p1","nombre":"demo","prompt_inicial":"idea","duracion_objetivo_seg":60.0,
        "estado":"SEGMENTADO","version":1,"ajustes":ProjectSettings::default(),
        "guion":{"versiones":[],"aprobado_por_usuario":false,"version_aprobada":null},
        "personajes":[],"beats":beats,"siguiente_beat":9,"creado_en":t,"actualizado_en":t
    }))
    .unwrap()
}

fn brief_of(p: &Project, idx: usize, with_facts: bool) -> SceneBrief {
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
            facts: with_facts,
            ..BriefOptions::default()
        },
    )
}

#[test]
fn flag_off_keeps_the_brief_and_its_hash_and_flag_on_adds_the_line() {
    let p = project(&[
        "El pangolín camina por la sabana.",
        "Un leopardo rojo se acerca, sin hacer ruido.",
    ]);
    let off = brief_of(&p, 1, false);
    assert!(off.facts.is_none());
    let on = brief_of(&p, 1, true);
    let sheet = on.facts.as_ref().unwrap();
    assert_eq!(sheet.subject.as_deref(), Some("leopardo"));
    assert_ne!(off.hash, on.hash, "la hoja entra al hash");
    assert!(!render_director_input(&off).contains("hechos del plano"));
    assert!(
        render_director_input(&on).contains("hechos del plano (de la narración): sujeto: leopardo")
    );
    assert_eq!(brief_of(&p, 1, true).hash, on.hash, "determinista");
    // Solo el director la lee.
    let direction = SceneDirection::basic("a", "f", "c");
    assert_eq!(
        ferimenty_playbook::brief::render_author_input(&off, &direction),
        ferimenty_playbook::brief::render_author_input(&on, &direction)
    );
}

#[test]
fn the_fact_line_stays_inside_its_token_budget() {
    let long = "El pangolín dorado y el leopardo enorme cruzan el río negro con tres tortugas verdes y cuatro aves rojas, sin red, sin barca, en la sabana. ";
    let p = project(&["El mar.", &long.repeat(4)]);
    let off = estimate_tokens(&render_director_input(&brief_of(&p, 1, false)));
    let on = estimate_tokens(&render_director_input(&brief_of(&p, 1, true)));
    assert!(
        on - off <= 150,
        "la hoja añade {} tokens estimados",
        on - off
    );
}
