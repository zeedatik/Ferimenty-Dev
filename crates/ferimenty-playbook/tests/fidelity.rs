//! Acción visual, resolución contra el catálogo, cobertura e imposición (contrato v10).

use ferimenty_domain::*;
use ferimenty_playbook::StyleTokens;
use ferimenty_playbook::brief::*;
use ferimenty_playbook::fidelity::*;
use serde_json::{Value, json};

const N01: &str = "Tu cuerpo detecta una amenaza y las células de defensa se preparan para combatir: se ponen el casco y se colocan en formación.";

fn project(text: &str, cast: &[&str]) -> Project {
    let t = "2026-11-24T08:00:00Z";
    let beat = json!({
        "id":"b01","texto_narracion":text,"concepto":"células listas para el combate","tipo":"duo",
        "emocion":"tension","fase":"mecanismo","personajes_presentes":cast,"duracion_estimada_seg":4.2
    });
    serde_json::from_value(json!({
        "id":"p1","nombre":"demo","prompt_inicial":"idea","duracion_objetivo_seg":60.0,
        "estado":"SEGMENTADO","version":1,"ajustes":ProjectSettings::default(),
        "guion":{"versiones":[],"aprobado_por_usuario":false,"version_aprobada":null},
        "personajes":[
            {"nombre":"cuerpo","descripcion":"Célula turquesa","symbol_id":"cuerpo"},
            {"nombre":"defensa","descripcion":"Célula blanca de defensa","symbol_id":"defensa"},
            {"nombre":"doctor","descripcion":"Doctor","symbol_id":"doctor"},
            {"nombre":"enemigo","descripcion":"Enemigo verde","symbol_id":"enemigo"}
        ],
        "beats":[beat],"siguiente_beat":2,"creado_en":t,"actualizado_en":t
    }))
    .unwrap()
}

fn brief_of(p: &Project) -> SceneBrief {
    let tokens =
        StyleTokens::load(&p.ajustes.estilo.preset, p.ajustes.estilo.acento.as_deref()).unwrap();
    compose(&BriefInput {
        project: p,
        beat: &p.beats[0],
        shot: ShotKind::Single,
        tokens: &tokens,
        findings: &[],
    })
}

fn n01_brief() -> SceneBrief {
    brief_of(&project(N01, &["cuerpo", "defensa"]))
}

#[test]
fn explanatory_nouns_keep_devices_and_ignore_the_opening_question() {
    let mut brief = n01_brief();
    brief.beat.narration =
        "¿Cómo funciona el Wi-Fi? El teléfono envía una señal de radio al router.".into();
    let ids: std::collections::BTreeSet<_> =
        ferimenty_playbook::fidelity::informative_nouns(&brief)
            .into_iter()
            .map(|(_, id)| id)
            .collect();
    for id in ["ic-wifi", "fe-mobile-phone", "ic-wave-sine", "ic-router"] {
        assert!(ids.contains(id), "faltó {id} entre {ids:?}");
    }
    assert!(!ids.contains("ic-help") && !ids.contains("fe-telephone"));
}

#[test]
fn automatic_object_suggestions_omit_explicit_absence() {
    let mut brief = n01_brief();
    brief.beat.narration = "La bicicleta funciona sin un motor. No hay ninguna batería.".into();
    let suggested = informative_nouns(&brief);
    assert!(suggested.iter().any(|(_, id)| id == "fe-bicycle"));
    assert!(
        !suggested
            .iter()
            .any(|(_, id)| matches!(id.as_str(), "ic-engine" | "ic-battery" | "fe-battery"))
    );
    brief
        .beat
        .narration
        .push_str(" Otra bicicleta sí tiene batería.");
    assert!(
        informative_nouns(&brief)
            .iter()
            .any(|(_, id)| id == "fe-battery")
    );
}

#[test]
fn a_modifier_alone_does_not_resolve_an_object() {
    let brief = n01_brief();
    let element = ferimenty_playbook::fidelity::resolve_element("escaparate vacío", &brief);
    assert_ne!(element.id.as_deref(), Some("ic-mood-empty"));
    let envelope = ferimenty_playbook::fidelity::resolve_element("sobre", &brief);
    assert_eq!(envelope.id.as_deref(), Some("fe-envelope"));
    let location = ferimenty_playbook::fidelity::resolve_element("invernadero", &brief);
    assert_ne!(location.id.as_deref(), Some("moneda"));
}

fn director_reply() -> Value {
    json!({
        "visual_action": {"subject":"células de defensa","verb":"prepararse para combatir",
            "metaphor":"soldados en formación","must_show":["casco militar","formación","dos células"],"shot":"medio"},
        "title":"LAS DEFENSAS SE PREPARAN",
        "cast":[{"who":"defensa","intent":"en guardia","size":"large"},{"who":"cuerpo","intent":"atenta","size":"medium"}],
        "props":[],"data_point":null
    })
}

#[test]
fn model_cannot_pin_a_library_symbol_as_a_user_choice() {
    let brief = n01_brief();
    let mut raw = director_reply();
    raw["visual_action"]["must_show"] = json!(["casco militar @ic-box", "formación @dibujo"]);
    let va = parse_direction(&raw, &brief)
        .unwrap()
        .visual_action
        .unwrap();
    assert_eq!(va.must_show, ["casco militar", "formación @dibujo"]);
    assert_ne!(va.resolved[0].via.as_deref(), Some("user"));
    assert_eq!(va.resolved[1].via.as_deref(), Some("drawing"));
}

fn spec_json(pose: &str, outfit: Option<&str>) -> Value {
    let member = |id: &str, slot: &str| {
        let mut m = json!({"id":id,"pose":pose,"expression":"calm","slot":slot,"scale":1.0});
        if let Some(o) = outfit {
            m["outfit"] = json!(o);
        }
        m
    };
    json!({
        "schema_version":1,"scene_id":"s01","beat_id":"b01","est_duration":4.2,"duration":null,"aspect":"9:16",
        "template":"duo-dialogue","style_ref":"simple-eficaz","phase":"mecanismo","bg":{"token":"granate","vignette":1},
        "title":{"text":"LAS DEFENSAS SE PREPARAN","accent_word":null},"chip":null,
        "cast":[member("defensa","left"),member("cuerpo","right")],"props":[],"marks":[],"hero":"cast.0","framing":null,
        "camera":{"move":"none","amount":1,"anchor":"center"},"transition_in":{"kind":"cut"},"fragment":null,"seed":1
    })
}

fn spec_of(v: &Value) -> SceneSpec {
    serde_json::from_value(v.clone()).unwrap()
}

#[test]
fn director_reply_with_only_a_visual_action_derives_the_legacy_fields() {
    let brief = n01_brief();
    let d = parse_direction(&director_reply(), &brief).expect("válida");
    let va = d.visual_action.as_ref().expect("acción");
    assert_eq!(va.source, ActionSource::Model);
    assert!(!d.action.is_empty() && !d.focal_point.is_empty() && !d.composition.is_empty());
    assert!(
        d.composition.contains("defensa grande"),
        "{}",
        d.composition
    );
    let kinds: Vec<_> = va
        .resolved
        .iter()
        .map(|r| (r.kind.as_deref(), r.id.as_deref()))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (Some("outfit"), Some("casco-militar")),
            (Some("pose"), Some("marcha")),
            (Some("cast"), Some("defensa")),
        ]
    );
}

#[test]
fn limits_are_clamped_not_rejected_and_empty_actions_are_errors() {
    let brief = n01_brief();
    let mut raw = director_reply();
    raw["visual_action"]["subject"] = json!("s".repeat(90));
    raw["visual_action"]["must_show"] = json!(["a1", "b2", "c3", "d4", "e5", "f6"]);
    let d = parse_direction(&raw, &brief).expect("se recorta");
    let va = d.visual_action.unwrap();
    assert_eq!(va.subject.chars().count(), SUBJECT_MAX);
    assert_eq!(va.must_show.len(), MUST_SHOW_MAX);

    let mut raw = director_reply();
    raw["visual_action"]["verb"] = json!("");
    raw["visual_action"]["must_show"] = json!([]);
    let errors = parse_direction(&raw, &brief).unwrap_err();
    let codes: Vec<_> = errors.iter().map(|e| e.code.as_str()).collect();
    assert!(codes.contains(&"visual_action_verb") && codes.contains(&"visual_action_must_show"));
}

#[test]
fn the_image_prompt_round_trips_and_free_text_degrades_to_one_must_show() {
    let va = VisualAction {
        subject: "células de defensa".into(),
        verb: "prepararse para combatir".into(),
        metaphor: Some("soldados en formación".into()),
        must_show: vec!["casco militar".into(), "formación".into()],
        ..VisualAction::default()
    };
    let line = action_prompt(&va);
    assert_eq!(
        line,
        "Células de defensa: prepararse para combatir. Como: soldados en formación. Mostrar: casco militar, formación."
    );
    let back = parse_action_prompt(&line);
    assert_eq!(back.verb, va.verb);
    assert_eq!(back.metaphor, va.metaphor);
    assert_eq!(back.must_show, va.must_show);
    assert_eq!(back.source, ActionSource::User);

    let free = parse_action_prompt("dos soldados marchando bajo la lluvia");
    assert_eq!(
        free.must_show,
        vec!["dos soldados marchando bajo la lluvia"[..24].to_string()]
    );
    assert_eq!(free.source, ActionSource::User);
}

#[test]
fn a_user_edited_prompt_replaces_the_fields_marks_the_user_and_resolves() {
    let brief = n01_brief();
    let d = parse_direction(&director_reply(), &brief).unwrap();
    let mut edit = d.clone();
    edit.visual_action.as_mut().unwrap().prompt =
        Some("Células: ponerse el gorro. Mostrar: gorro militar, guardia.".into());
    let (norm, _) = normalize_user_direction(&brief, edit);
    let va = norm.visual_action.unwrap();
    assert_eq!(va.source, ActionSource::User);
    assert_eq!(va.must_show, vec!["gorro militar", "guardia"]);
    assert!(va.prompt.is_none());
    assert_eq!(va.resolved[0].id.as_deref(), Some("gorro-militar"));
    assert_eq!(va.resolved[1].id.as_deref(), Some("guardia"));
    assert!(norm.action.starts_with("Células: ponerse el gorro"));
}

#[test]
fn what_the_catalog_cannot_draw_is_a_gap_not_a_silent_loss() {
    let brief = n01_brief();
    for text in ["capitalismo salvaje", "paradoja cuántica", "la membrana"] {
        let r = resolve_element(text, &brief);
        assert!(r.kind.is_none(), "{text} no se puede dibujar todavía");
    }
    // La oficina ya tiene fondo propio: dejó de ser un hueco.
    assert!(narration_gaps("El sabio trabaja en la oficina").is_empty());
    assert_eq!(catalog_gap("oficina").code, "catalog_gap");
}

#[test]
fn rust_imposes_outfit_and_action_pose_when_the_author_left_them_out() {
    let brief = n01_brief();
    let d = parse_direction(&director_reply(), &brief).unwrap();
    let mut spec = spec_json("front", None);
    let notes = impose_visual_action(&mut spec, &brief, &d);
    assert!(!notes.is_empty());
    for member in spec["cast"].as_array().unwrap() {
        assert_eq!(member["outfit"], json!("casco-militar"));
        assert_eq!(member["pose"], json!("marcha"), "pose de acción impuesta");
    }
    assert!(notes.iter().all(|n| n.code == "visual_imposed"));

    // Si el autor ya los puso, no se toca nada.
    let mut done = spec_json("guardia", Some("gorro-militar"));
    assert!(impose_visual_action(&mut done, &brief, &d).is_empty());
    assert_eq!(done["cast"][0]["outfit"], json!("gorro-militar"));
}

#[test]
fn coverage_rises_from_the_cell_of_before_to_the_helmeted_cell_of_after() {
    let brief = n01_brief();
    let d = parse_direction(&director_reply(), &brief).unwrap();
    let before = spec_of(&spec_json("front", None));
    let after = spec_of(&spec_json("guardia", Some("casco-militar")));
    let (a, b) = (
        coverage(&brief, Some(&d), &before),
        coverage(&brief, Some(&d), &after),
    );
    assert!(a.ratio() <= 0.5, "antes: {:.2}", a.ratio());
    assert!(b.ratio() > 0.7, "después: {:.2}", b.ratio());

    let f = check_visual(&brief, &d, &before, None);
    assert!(
        f.errors.iter().any(|e| e.code == "low_coverage")
            || f.warnings.iter().any(|w| w.code == "coverage_partial"),
        "la célula de antes no pasa en silencio"
    );
    assert!(f.warnings.iter().any(|w| w.code == "action_not_shown"));
    let f = check_visual(&brief, &d, &after, None);
    assert!(f.errors.is_empty(), "{:?}", f.errors);
}

#[test]
fn consecutive_identical_scenes_are_flagged() {
    let brief = n01_brief();
    let d = parse_direction(&director_reply(), &brief).unwrap();
    let a = spec_of(&spec_json("guardia", Some("casco-militar")));
    let same = check_visual(&brief, &d, &a, Some(&a));
    assert!(same.warnings.iter().any(|w| w.code == "repeats_previous"));
    let other = spec_of(&spec_json("front", None));
    assert!(similarity(&a, &other) < 1.0);
    let none = check_visual(&brief, &d, &a, Some(&other));
    assert!(!none.warnings.iter().any(|w| w.code == "repeats_previous"));
}

#[test]
fn legacy_directions_without_visual_action_still_parse() {
    let brief = n01_brief();
    let raw = json!({"action":"Dos células se miran","focal_point":"La célula","composition":"Una a cada lado",
        "title":"LAS DEFENSAS SE PREPARAN","cast":[{"who":"defensa","intent":"de frente","size":"large"},{"who":"cuerpo","intent":"de frente","size":"medium"}],
        "props":[],"emphasis":null,"data_point":null,"mood":null});
    let d = parse_direction(&raw, &brief).expect("v7 se lee igual");
    assert!(d.visual_action.is_none());
    assert!(image_prompt(&d).is_none());
}

#[test]
fn the_author_input_shows_the_visual_plan_and_the_outfits() {
    let brief = n01_brief();
    let d = parse_direction(&director_reply(), &brief).unwrap();
    let text = render_author_input(&brief, &d);
    assert!(text.contains("ACCIÓN VISUAL"), "{text}");
    assert!(text.contains("outfit casco-militar"));
    assert!(text.contains("atuendos: "));
    let dir = render_director_input(&brief);
    assert!(dir.contains("casco-militar(casco militar)"));
}

#[test]
fn a_pose_deduced_from_the_narration_is_not_imposed_on_the_wrong_actor() {
    // «el sabio se tapa los oídos»: el sabio no está en el reparto del plano (enemigo y doctor).
    let text = "Cuando suena la campana, el sabio se tapa los oídos y el enemigo, gigante, se ríe del doctor.";
    let brief = brief_of(&project(text, &["enemigo", "doctor"]));
    let raw = json!({
        "visual_action": {"subject":"enemigo","verb":"reírse del doctor","must_show":["enemigo gigante","doctor pequeño","campana"],"shot":"general"},
        "title":"ENEMIGO GIGANTE, DOCTOR PEQUEÑO",
        "cast":[{"who":"enemigo","intent":"amenazante","size":"large"},{"who":"doctor","intent":"preocupado","size":"small"}],
        "props":["campana"],"data_point":null
    });
    let d = parse_direction(&raw, &brief).expect("válida");
    let mut spec = spec_json("front", None);
    spec["cast"][0]["id"] = json!("enemigo");
    spec["cast"][1]["id"] = json!("doctor");
    let notes = impose_visual_action(&mut spec, &brief, &d);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(spec["cast"][0]["pose"], json!("front"));
}

#[test]
fn a_free_or_object_outfit_from_the_author_is_resolved_or_reported() {
    let brief = n01_brief();
    let d = parse_direction(&director_reply(), &brief).unwrap();
    let mut spec = spec_json("guardia", None);
    spec["cast"][0]["outfit"] = json!({"accessory": null, "color": "green", "details": "spines"});
    spec["cast"][1]["outfit"] = json!("casco");
    let notes = impose_visual_action(&mut spec, &brief, &d);
    assert_eq!(
        spec["cast"][1]["outfit"],
        json!("casco-militar"),
        "alias resuelto"
    );
    // El objeto se quitó con aviso y la acción visual puso el casco que faltaba.
    assert_eq!(spec["cast"][0]["outfit"], json!("casco-militar"));
    assert!(notes.iter().any(|n| n.code == "catalog_gap"));
    assert!(serde_json::from_value::<SceneSpec>(spec).is_ok());
}

#[test]
fn a_verb_title_in_singular_is_not_a_spelling_error_when_the_narration_has_the_plural() {
    let brief = n01_brief();
    let mut raw = director_reply();
    raw["title"] = json!("DEFENSA SE PREPARA");
    assert!(parse_direction(&raw, &brief).is_ok());
}

#[test]
fn a_one_letter_typo_in_the_title_is_corrected_by_rust_without_another_llm_call() {
    let p = project(
        "El doctor corre contra el reloj porque el tiempo se acaba.",
        &["doctor"],
    );
    let brief = brief_of(&p);
    let raw = json!({
        "visual_action": {"subject":"doctor","verb":"correr contra el reloj","must_show":["reloj"],"shot":"medio"},
        "title":"DOCOR CORRE CONTRA EL RELOJ",
        "cast":[{"who":"doctor","intent":"corriendo","size":"large"}],"props":[],"data_point":null
    });
    // `parse_direction` informa la errata; el camino del director la corrige.
    let errors = parse_direction(&raw, &brief).unwrap_err();
    assert_eq!(errors[0].code, "title_unknown_word");
    assert!(errors[0].fix.is_some());
    let (d, _) = parse_direction_pruning_props(&raw, &brief).expect("corregida");
    assert_eq!(d.title.as_deref(), Some("DOCTOR CORRE CONTRA EL RELOJ"));
}

#[test]
fn place_moment_and_backdrops_resolve_round_trip_and_are_imposed() {
    let brief = n01_brief();
    let va = parse_action_prompt(
        "Células: prepararse. Como: soldados. Lugar: interior del cuerpo. Momento: todas con casco. Mostrar: casco militar.",
    );
    assert_eq!(va.place.as_deref(), Some("interior del cuerpo"));
    assert_eq!(va.moment.as_deref(), Some("todas con casco"));
    assert_eq!(va.metaphor.as_deref(), Some("soldados"));
    assert_eq!(parse_action_prompt(&action_prompt(&va)).place, va.place);

    let mut raw = director_reply();
    raw["visual_action"]["place"] = json!("biblioteca");
    let d = parse_direction(&raw, &brief).unwrap();
    let r = d.visual_action.as_ref().unwrap().resolved.last().unwrap();
    assert_eq!(
        (r.kind.as_deref(), r.id.as_deref()),
        (Some("bg"), Some("biblioteca"))
    );
    let mut spec = spec_json("front", None);
    let notes = impose_visual_action(&mut spec, &brief, &d);
    assert_eq!(spec["bg"]["scene"], json!("biblioteca"));
    assert!(notes.iter().any(|n| n.path == "/bg/scene"));
    assert_eq!(
        resolve_element("interior del cuerpo", &brief)
            .kind
            .as_deref(),
        Some("bg")
    );
}

#[test]
fn camera_follows_the_shot_and_varies_from_the_previous_scene() {
    let brief = n01_brief();
    let mut raw = director_reply();
    raw["visual_action"]["shot"] = json!("general");
    let d = parse_direction(&raw, &brief).unwrap();
    let mut spec = spec_json("front", None);
    impose_camera(&mut spec, &d, None);
    assert_eq!(spec["camera"]["move"], json!("pull-out"));
    let mut prev = spec_of(&spec_json("front", None));
    prev.camera.movement = CameraMove::PullOut;
    let mut spec = spec_json("front", None);
    impose_camera(&mut spec, &d, Some(&prev));
    assert_eq!(spec["camera"]["move"], json!("pan-left"));
    let mut spec = spec_json("front", None);
    spec["camera"]["move"] = json!("drift-up");
    impose_camera(&mut spec, &d, None);
    assert_eq!(spec["camera"]["move"], json!("drift-up"));
}

#[test]
fn a_place_that_contains_a_character_word_is_not_a_named_character() {
    // «interior del cuerpo» es un lugar: no debe leerse como si se nombrara al personaje `cuerpo`.
    let p = project("El doctor revisa la alarma sin parar.", &["doctor"]);
    let brief = brief_of(&p);
    let raw = json!({
        "visual_action": {"subject":"doctor","verb":"revisar la alarma","place":"interior del cuerpo","form":"accion","must_show":["alarma"],"shot":"medio"},
        "title":"EL DOCTOR REVISA LA ALARMA",
        "cast":[{"who":"doctor","intent":"atento","size":"large"}],"props":[],"data_point":null
    });
    let d = parse_direction(&raw, &brief).expect("válida");
    assert_eq!(
        d.visual_action.as_ref().unwrap().form.as_deref(),
        Some("accion")
    );
    assert!(!d.action.contains("cuerpo"));
}

#[test]
fn the_form_of_the_information_is_a_closed_list_that_recommends_a_template() {
    assert_eq!(template_for_form("numero"), Some("title-infographic"));
    assert_eq!(template_for_form("comparacion"), Some("scale-compare"));
    assert_eq!(template_for_form("dibujo-raro"), None);
    let brief = n01_brief();
    let mut raw = director_reply();
    raw["visual_action"]["form"] = json!("DIBUJO-RARO");
    let d = parse_direction(&raw, &brief).unwrap();
    assert!(
        d.visual_action.unwrap().form.is_none(),
        "una forma fuera de la lista se descarta"
    );
    let mut raw = director_reply();
    raw["visual_action"]["form"] = json!("Comparacion");
    let d = parse_direction(&raw, &brief).unwrap();
    assert!(
        render_author_input(&brief, &d)
            .contains("plantilla recomendada por la forma: scale-compare")
    );
    assert!(action_prompt(d.visual_action.as_ref().unwrap()).contains("Forma: comparacion."));
}

#[test]
fn a_place_named_by_the_narration_becomes_the_backdrop_even_without_a_director_place() {
    let p = project(
        "El doctor revisa la alarma en el pasillo del hospital.",
        &["doctor"],
    );
    let brief = brief_of(&p);
    let raw = json!({
        "visual_action": {"subject":"doctor","verb":"revisar la alarma","must_show":["alarma"],"shot":"medio"},
        "title":"EL DOCTOR REVISA LA ALARMA",
        "cast":[{"who":"doctor","intent":"atento","size":"large"}],"props":[],"data_point":null
    });
    let d = parse_direction(&raw, &brief).expect("válida");
    let mut spec = spec_json("front", None);
    spec["cast"] =
        json!([{"id":"doctor","pose":"front","expression":"calm","slot":"center","scale":1.0}]);
    let notes = impose_visual_action(&mut spec, &brief, &d);
    assert_eq!(spec["bg"]["scene"], json!("pasillo"));
    assert!(notes.iter().any(|n| n.path == "/bg/scene"));
}

#[test]
fn the_library_resolves_what_the_own_catalog_lacks_and_the_catalog_wins_first() {
    let brief = n01_brief();
    let r = resolve_element("balón", &brief);
    assert_eq!(
        (r.kind.as_deref(), r.id.as_deref(), r.via.as_deref()),
        (Some("prop"), Some("fe-soccer-ball"), Some("library"))
    );
    assert_eq!(r.how.as_deref(), Some("lexico"));
    assert!(r.score.unwrap() >= 70);
    // el catálogo propio va primero
    for (text, id) in [("libro", "libro"), ("reloj", "reloj"), ("escudo", "escudo")] {
        let r = resolve_element(text, &brief);
        assert_eq!(r.id.as_deref(), Some(id), "{text}");
        assert_eq!(r.via.as_deref(), Some("catalog"), "{text}");
    }
    // el usuario fija el símbolo
    let r = resolve_element("balón @ic-ball-basketball", &brief);
    assert_eq!(r.id.as_deref(), Some("ic-ball-basketball"));
    assert_eq!(r.via.as_deref(), Some("user"));
    let forced = resolve_element("reloj @dibujo", &brief);
    assert!(forced.id.is_none() && forced.kind.is_none());
    assert_eq!(forced.via.as_deref(), Some("drawing"));
    assert_eq!(forced.text, "reloj @dibujo");
    // un símbolo fijado que no existe no se obedece
    let r = resolve_element("balón @ic-no-existe", &brief);
    assert_eq!(r.id.as_deref(), Some("fe-soccer-ball"));
    // sin coincidencia es un hueco registrado, no un icono cualquiera
    let r = resolve_element("capitalismo salvaje", &brief);
    assert!(r.kind.is_none() && r.id.is_none());
    // lo resuelto es determinista
    assert_eq!(
        resolve_element("mochila", &brief),
        resolve_element("mochila", &brief)
    );
}

#[test]
fn a_pinned_symbol_survives_the_image_prompt_round_trip() {
    let brief = n01_brief();
    let mut va = parse_action_prompt(
        "Sujeto: delantero: patear. Mostrar: balón @ic-ball-basketball, estadio.",
    );
    assert_eq!(va.must_show[0], "balón @ic-ball-basketball");
    finish_action(&mut va, &brief);
    assert_eq!(va.resolved[0].id.as_deref(), Some("ic-ball-basketball"));
    assert_eq!(va.resolved[0].via.as_deref(), Some("user"));
    assert_eq!(va.resolved[1].id.as_deref(), Some("estadio"));
    assert!(action_prompt(&va).contains("balón @ic-ball-basketball"));
    // el símbolo fijado no cuenta en el límite de 24 caracteres de la etiqueta
    let mut long = parse_action_prompt(
        "Mostrar: un balón de fútbol americano muy largo @ic-ball-american-football.",
    );
    clamp_action(&mut long);
    assert!(
        long.must_show[0].ends_with("@ic-ball-american-football"),
        "{:?}",
        long.must_show
    );
}

#[test]
fn nouns_of_the_narration_are_expected_and_missing_ones_are_composed_by_rust() {
    let p = project(
        "El capitán miraba el mapa mientras el balón rodaba por el estadio.",
        &["cuerpo"],
    );
    let brief = brief_of(&p);
    let nouns = narration_nouns(&brief);
    let elements: Vec<&str> = nouns.iter().map(|(_, e)| e.as_str()).collect();
    assert!(elements.contains(&"prop:fe-world-map") && elements.contains(&"prop:fe-soccer-ball"));
    assert!(nouns.len() <= MAX_NOUN_EXPECTATIONS);

    let reply = json!({
        "visual_action": {"subject":"capitán","verb":"mirar el mapa","must_show":["mapa","balón"],"shot":"medio"},
        "title":"EL MAPA", "cast":[{"who":"cuerpo","intent":"mira","size":"large"}], "props":[], "data_point":null
    });
    let d = parse_direction(&reply, &brief).unwrap();
    assert_eq!(
        d.visual_action.as_ref().unwrap().resolved[0].id.as_deref(),
        Some("fe-world-map")
    );
    let mut spec = spec_json("front", None);
    let missing = missing_drawables(&brief, Some(&d), &spec_of(&spec));
    assert!(
        missing
            .iter()
            .any(|m| m.element == "prop:fe-world-map" && m.origin == "accion")
    );
    assert!(missing.iter().any(|m| m.element == "prop:fe-soccer-ball"));
    let hint = coverage_hint(&missing);
    assert!(
        hint.starts_with("falta: ") && hint.contains("(prop fe-world-map)"),
        "{hint}"
    );

    let notes = impose_missing_props(&mut spec, &missing);
    assert!(
        notes.iter().all(|n| n.code == "coverage_imposed"),
        "{notes:?}"
    );
    let ids: Vec<&str> = spec["props"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert!(
        ids.contains(&"fe-world-map") && ids.contains(&"fe-soccer-ball"),
        "{ids:?}"
    );
    let slots: std::collections::BTreeSet<&str> = spec["props"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["slot"].as_str().unwrap())
        .collect();
    assert_eq!(
        slots.len(),
        spec["props"].as_array().unwrap().len(),
        "slots distintos"
    );
    // ya cubierto: no falta nada
    assert!(missing_drawables(&brief, Some(&d), &spec_of(&spec)).is_empty());
}

#[test]
fn what_does_not_fit_is_reported_not_silently_lost() {
    let p = project("El capitán miraba el mapa y el balón.", &["cuerpo"]);
    let brief = brief_of(&p);
    let mut spec = spec_json("front", None);
    spec["props"] = json!([
        {"id":"libro","slot":"above-left"},
        {"id":"reloj","slot":"above-right"},
        {"id":"campana","slot":"below-left"}
    ]);
    let missing = vec![MissingDrawable {
        label: "mapa".into(),
        element: "prop:ic-map".into(),
        origin: "narracion",
    }];
    let notes = impose_missing_props(&mut spec, &missing);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].code, "coverage_dropped");
    assert_eq!(spec["props"].as_array().unwrap().len(), 3);
    let _ = brief;
}

#[test]
fn visual_ellipsis_requires_the_selected_clue_instead_of_the_narrated_inventory() {
    let brief = brief_of(&project(
        "Mi padre guardaba el reloj, las monedas y un objeto secreto en una caja fuerte.",
        &["cuerpo"],
    ));
    let mut direction = SceneDirection::basic("Una pista", "La caja", "Caja al centro");
    let mut action = VisualAction {
        subject: "caja fuerte".into(),
        verb: "guardar".into(),
        form: Some("elipsis".into()),
        must_show: vec!["caja fuerte cerrada".into()],
        ..Default::default()
    };
    finish_action(&mut action, &brief);
    direction.visual_action = Some(action);
    let spec = spec_of(&spec_json("front", None));
    let missing = missing_drawables(&brief, Some(&direction), &spec);
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].element, "prop:caja-fuerte");
    assert_eq!(expectations(&brief, Some(&direction)).len(), 1);
    let regular = missing_drawables(&brief, None, &spec);
    assert!(regular.iter().any(|m| m.element == "prop:reloj"));
}

#[test]
fn greetings_and_pointing_do_not_create_spurious_gaps() {
    let mut brief = n01_brief();
    brief.beat.concept = "El saludo".into();
    brief.beat.narration = "Inés levanta una mano para saludar.".into();
    assert!(
        !expectations(&brief, None)
            .iter()
            .any(|e| e.label == "salud")
    );
    brief.beat.narration = "Cuida tu salud.".into();
    assert!(
        expectations(&brief, None)
            .iter()
            .any(|e| e.label == "salud")
    );
    for (word, pose) in [
        ("señala hacia arriba", "senala-arriba"),
        ("mano levantada", "levanta-mano"),
        ("señala", "senala"),
    ] {
        let element = resolve_element(word, &brief);
        assert_eq!(element.id.as_deref(), Some(pose));
    }
}

#[test]
fn actor_direction_and_fear_do_not_invent_an_arrow_or_a_ghost() {
    for side in ["izquierda", "derecha"] {
        let p = project(
            &format!("Inés se gira hacia la {side} con miedo."),
            &["cuerpo"],
        );
        let nouns = narration_nouns(&brief_of(&p));
        assert!(
            !nouns
                .iter()
                .any(|(word, _)| word == side || word == "miedo"),
            "{nouns:?}"
        );
    }
    let p = project("Inés mira un fantasma y una flecha.", &["cuerpo"]);
    let nouns = narration_nouns(&brief_of(&p));
    assert!(
        nouns.iter().any(|(word, _)| word == "fantasma"),
        "{nouns:?}"
    );
}

#[test]
fn a_requested_thing_is_found_by_its_head_and_never_becomes_a_person() {
    let mut brief = n01_brief();
    brief.cast.clear();
    brief.beat.narration = "Miraron el jardín.".into();
    let resolved = |phrase: &str| ferimenty_playbook::fidelity::resolve_element(phrase, &brief);
    for phrase in ["girasoles amarillos", "tres tortuguitas"] {
        let found = resolved(phrase);
        assert_eq!(found.kind.as_deref(), Some("prop"), "{phrase}");
        assert!(found.id.is_some_and(|id| id.starts_with("fe-")), "{phrase}");
    }
    for phrase in ["estrategia de crecimiento", "horizonte despejándose"] {
        assert_eq!(resolved(phrase).id, None, "{phrase}");
    }
}
