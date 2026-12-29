//! Compositor del `SceneBrief` y validación de la dirección (contrato v7).

use ferimenty_domain::*;
use ferimenty_playbook::StyleTokens;
use ferimenty_playbook::brief::*;
use serde_json::json;

fn beat(kind: BeatType, text: &str, cast: &[&str]) -> Beat {
    Beat {
        id: BeatId::new("b03"),
        texto_narracion: text.into(),
        concepto: "enemigo enorme".into(),
        tipo: kind,
        emocion: Emotion::Tension,
        fase: Phase::Peligro,
        personajes_presentes: cast.iter().map(|s| s.to_string()).collect(),
        duracion_estimada_seg: 3.6,
        audio: None,
        escena: None,
        visual_split: None,
        voz: None,
    }
}

fn memory() -> serde_json::Value {
    json!({
        "setting": {"place":"Hospital del pueblo","era":"Actual","backdrop":"Pasillo azul"},
        "cast": [
            {"name":"Doctor","symbol_id":"doctor","anchor":"Bata naranja y espejo frontal","accessories":["lupa"]},
            {"name":"Enemigo","symbol_id":"enemigo","anchor":"Verde con espinas","accessories":[]},
            {"name":"Sabio","symbol_id":"sabio","anchor":"Gafas y libreta","accessories":[]}
        ],
        "style": {"preset":"simple-eficaz","palette":["blanco","granate"]}
    })
}

fn project(with_memory: bool, tones: &[&str], beat: Beat) -> Project {
    let t = "2026-11-19T08:00:00Z";
    let mut guion = json!({"versiones":[],"aprobado_por_usuario":false,"version_aprobada":null});
    if with_memory {
        guion = json!({
            "versiones":[{"version":1,"texto":"x","feedback":null,"story_memory":memory(),"creado_en":t}],
            "aprobado_por_usuario":true,"version_aprobada":1
        });
    }
    let ajustes = ProjectSettings {
        tonos_guion: tones.iter().map(|s| s.to_string()).collect(),
        ..ProjectSettings::default()
    };
    serde_json::from_value(json!({
        "id":"p1","nombre":"demo","prompt_inicial":"idea","duracion_objetivo_seg":60.0,
        "estado":"SEGMENTADO","version":1,"ajustes":ajustes,"guion":guion,
        "personajes":[
            {"nombre":"doctor","descripcion":"Doctor con bata","symbol_id":"doctor"},
            {"nombre":"enemigo","descripcion":"Un enemigo verde","symbol_id":"enemigo"},
            {"nombre":"sabio","descripcion":"Un sabio","symbol_id":"sabio"}
        ],
        "beats":[beat],"siguiente_beat":4,"creado_en":t,"actualizado_en":t
    }))
    .unwrap()
}

const NARRATION: &str = "El enemigo enorme se acerca y el doctor pequeño toca la alarma.";

fn brief_for(p: &Project, findings: &[ValidationIssue]) -> SceneBrief {
    let tokens =
        StyleTokens::load(&p.ajustes.estilo.preset, p.ajustes.estilo.acento.as_deref()).unwrap();
    compose(&BriefInput {
        project: p,
        beat: &p.beats[0],
        shot: ShotKind::Single,
        tokens: &tokens,
        findings,
    })
}

fn full_project() -> Project {
    project(
        true,
        &["suspenso"],
        beat(BeatType::Compare, NARRATION, &["doctor", "enemigo"]),
    )
}

#[test]
fn a_named_offscreen_character_and_a_literal_object_are_not_episodic_cast() {
    let p = project(
        true,
        &[],
        beat(
            BeatType::Solo,
            "El Doctor mira el reloj mientras el Sabio espera detrás de la puerta.",
            &["Doctor"],
        ),
    );
    let brief = brief_for(&p, &[]);
    assert_eq!(
        brief
            .cast
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        ["Doctor"]
    );
    assert_eq!(brief.offscreen_cast, ["Sabio"]);
    for label in ["Sabio", "reloj"] {
        let figure = DirectedFigure {
            who: "cuerpo".into(),
            role: Some(label.into()),
            outfit: None,
            intent: "mira de frente".into(),
            size: FigureSize::Medium,
        };
        assert_eq!(directed_symbol(&brief, &figure), None);
    }
}

#[test]
fn compose_is_deterministic_and_the_hash_covers_every_input() {
    let p = full_project();
    let (a, b) = (brief_for(&p, &[]), brief_for(&p, &[]));
    assert_eq!(a, b);
    assert_eq!(
        serde_json::to_string(&a).unwrap(),
        serde_json::to_string(&b).unwrap()
    );
    assert_eq!(a.hash.len(), 64);
    let mut sealed = a.clone();
    sealed.hash = String::new();
    assert_eq!(
        a.hash,
        ferimenty_domain::logic::hash::hash_json(&json!(sealed))
    );

    let mut other = full_project();
    other.ajustes.tonos_guion = vec!["comedia".into()];
    assert_ne!(brief_for(&other, &[]).hash, a.hash);
    let mut other = full_project();
    other.ajustes.estilo.preset = "hud-dark".into();
    assert_ne!(brief_for(&other, &[]).hash, a.hash);
    let mut other = full_project();
    other.beats[0].texto_narracion.push_str(" Otra frase.");
    assert_ne!(brief_for(&other, &[]).hash, a.hash);
}

#[test]
fn brief_carries_tone_style_memory_and_only_the_cast_of_the_beat() {
    let brief = brief_for(&full_project(), &[]);
    assert_eq!(brief.memory_source, MemorySource::Approved);
    assert_eq!(brief.setting.as_ref().unwrap().place, "Hospital del pueblo");
    assert_eq!(brief.tone.len(), 1);
    assert_eq!(brief.tone[0].id, "suspenso");
    assert!(
        brief.tone[0]
            .directive
            .starts_with("Anticipación constante")
    );
    assert!(!brief.tone[0].directive.contains("Cliffhangers"));
    assert_eq!(brief.style.preset, "simple-eficaz");
    assert_eq!(brief.style.palette, ["blanco", "granate"]);
    assert_eq!(brief.style.phase_background.as_deref(), Some("carbon"));
    assert_eq!(brief.beat.template_hint, "scale-compare");
    let names: Vec<_> = brief.cast.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Doctor", "Enemigo"]);
    assert_eq!(brief.cast[0].accessories, ["lupa"]);
    assert_eq!((brief.canvas.width, brief.canvas.height), (1080, 1920));
    assert_eq!(brief.canvas.layout, "vertical");
    let text = render_director_input(&brief);
    assert!(text.contains("rasgos: bata") && !text.contains("Pasillo azul"));
    assert!(text.contains("suspenso") && text.contains("simple-eficaz"));
    assert!(
        !text.contains("Gafas y libreta"),
        "el sabio no está en el beat"
    );
}

#[test]
fn custom_resolution_and_horizontal_layout_reach_the_brief() {
    let mut p = full_project();
    p.ajustes.estilo.aspecto = Aspect::Horizontal;
    p.ajustes.estilo.resolucion = Some(FrameSize {
        ancho: 1280,
        alto: 720,
    });
    let brief = brief_for(&p, &[]);
    assert_eq!((brief.canvas.width, brief.canvas.height), (1280, 720));
    assert_eq!(brief.canvas.layout, "horizontal");
    assert_eq!(brief.canvas.aspect, "16:9");
}

#[test]
fn without_approved_memory_the_brief_derives_the_minimum_from_the_project_characters() {
    let p = project(
        false,
        &[],
        beat(BeatType::Duo, NARRATION, &["doctor", "enemigo"]),
    );
    let brief = brief_for(&p, &[]);
    assert_eq!(brief.memory_source, MemorySource::Derived);
    assert!(brief.setting.is_none());
    assert!(brief.tone.is_empty());
    assert_eq!(brief.cast.len(), 2);
    assert_eq!(brief.cast[0].anchor, "Doctor con bata");
    assert!(!brief.style.palette.is_empty());
    let text = render_author_input(&brief, &SceneDirection::basic("a", "b", "c"));
    assert!(text.contains("Identidades de referencia") && text.contains("sin tono elegido"));

    let none = project(false, &[], beat(BeatType::Title, NARRATION, &[]));
    assert_eq!(brief_for(&none, &[]).memory_source, MemorySource::None);
}

#[test]
fn rendered_inputs_stay_inside_the_documented_token_budget() {
    let p = project(
        true,
        &["suspenso", "drama", "misterio"],
        beat(
            BeatType::Compare,
            &"El enemigo enorme se acerca despacio y el doctor pequeño toca la alarma. ".repeat(3),
            &["doctor", "enemigo"],
        ),
    );
    let finding = ValidationIssue {
        code: "title_unknown_word".into(),
        path: "/title".into(),
        message: "«GRTA» no es una palabra reconocida".into(),
        hint: Some("revisa la ortografía".into()),
        fix: None,
    };
    let brief = brief_for(&p, &vec![finding; 6]);
    assert_eq!(brief.findings.len(), 4, "los hallazgos se acotan");
    let direction = SceneDirection {
        title: Some("ENEMIGO ENORME, DOCTOR PEQUEÑO".into()),
        cast: vec![
            figure("enemigo", "de frente, amenazante", FigureSize::Large),
            figure("doctor", "de lado, preocupado", FigureSize::Small),
        ],
        props: vec!["campana".into()],
        emphasis: Some("1 el enemigo enorme, 2 el doctor pequeño, 3 la campana".into()),
        mood: Some("suspenso: fondo oscuro y una campana que anuncia la amenaza".into()),
        ..SceneDirection::basic(
            "El enemigo enorme se alza frente al doctor pequeño mientras suena la alarma",
            "El enemigo enorme",
            "Enemigo grande a la derecha, doctor pequeño a la izquierda, campana arriba",
        )
    };
    let director = estimate_tokens(&render_director_input(&brief));
    let author = estimate_tokens(&render_author_input(&brief, &direction));
    println!("tokens estimados: director {director}, autor {author}");
    assert!(director <= DIRECTOR_INPUT_TOKENS, "{director}");
    assert!(author <= AUTHOR_INPUT_TOKENS, "{author}");
}

#[test]
fn regeneration_findings_enter_the_brief_text_and_change_the_hash() {
    let p = full_project();
    let finding = ValidationIssue {
        code: "text_overflow".into(),
        path: "/title/text".into(),
        message: "el título ocupa 5 líneas".into(),
        hint: Some("title.text a <= 5 palabras".into()),
        fix: None,
    };
    let clean = brief_for(&p, &[]);
    let regen = brief_for(&p, std::slice::from_ref(&finding));
    assert_ne!(clean.hash, regen.hash);
    assert_eq!(regen.findings, vec![finding]);
    assert!(render_director_input(&regen).contains("text_overflow"));
    assert!(!render_director_input(&clean).contains("HALLAZGOS"));
}

#[test]
fn brief_json_round_trips() {
    let brief = brief_for(&full_project(), &[]);
    let back: SceneBrief = serde_json::from_value(json!(brief)).unwrap();
    assert_eq!(back, brief);
}

// ---------------------------------------------------------------- dirección

fn good_direction() -> serde_json::Value {
    json!({
        "action":"El enemigo enorme se alza frente al doctor pequeño mientras suena la alarma",
        "focal_point":"El enemigo enorme",
        "composition":"Enemigo grande a la derecha, doctor pequeño a la izquierda, campana arriba",
        "title":"enemigo enorme, doctor pequeño",
        "cast":[
            {"who":"enemigo","intent":"de frente, amenazante","size":"large"},
            {"who":"Doctor","intent":"de lado, preocupado","size":"small"}
        ],
        "props":["campana"],
        "emphasis":"1 el enemigo, 2 el doctor, 3 la campana",
        "data_point":null,
        "mood":"suspenso: fondo oscuro"
    })
}

fn codes(brief: &SceneBrief, value: serde_json::Value) -> Vec<String> {
    match parse_direction(&value, brief) {
        Ok(_) => vec![],
        Err(issues) => issues.into_iter().map(|i| i.code).collect(),
    }
}

#[test]
fn a_good_direction_is_accepted_normalized_and_stamped_with_the_brief_hash() {
    let brief = brief_for(&full_project(), &[]);
    let d = parse_direction(&good_direction(), &brief).unwrap();
    assert_eq!(d.title.as_deref(), Some("ENEMIGO ENORME, DOCTOR PEQUEÑO"));
    assert_eq!(d.brief_hash.as_deref(), Some(brief.hash.as_str()));
}

#[test]
fn direction_props_outside_the_catalog_or_over_the_limit_are_rejected() {
    let brief = brief_for(&full_project(), &[]);
    let mut v = good_direction();
    v["props"] = json!(["pizarra"]);
    assert_eq!(codes(&brief, v), ["unknown_prop"]);
    let mut v = good_direction();
    v["props"] = json!(["campana", "lupa", "nube", "reloj"]);
    assert!(codes(&brief, v).contains(&"too_many_props".to_string()));
    let mut v = good_direction();
    v["props"] = json!(["campana", "reloj"]);
    assert_eq!(
        codes(&brief, v),
        ["prop_not_in_narration"],
        "el reloj no está en la narración"
    );
    let mut v = good_direction();
    v["props"] = json!(["campana", "lupa"]);
    assert!(
        codes(&brief, v).is_empty(),
        "la lupa es un accesorio del doctor"
    );
    let mut v = good_direction();
    v["props"] = json!(["alarma"]);
    assert!(
        codes(&brief, v).is_empty(),
        "la etiqueta visible del símbolo vale"
    );
    let mut v = good_direction();
    v["props"] = json!(["bell"]);
    assert!(codes(&brief, v).is_empty(), "un alias del catálogo vale");
}

#[test]
fn titles_that_are_too_long_or_misspelled_are_detected() {
    let brief = brief_for(&full_project(), &[]);
    let mut v = good_direction();
    v["title"] = json!("EL ENEMIGO ENORME SE ACERCA AL DOCTOR PEQUEÑO CON LA ALARMA");
    assert!(codes(&brief, v.clone()).contains(&"title_too_long".to_string()));
    let (shorter, _) = parse_direction_pruning_props(&v, &brief).unwrap();
    assert_eq!(
        shorter.title.as_deref(),
        Some("EL ENEMIGO ENORME SE ACERCA AL DOCTOR")
    );
    let mut v = good_direction();
    v["title"] = json!("ENEMIGO ENORMEE");
    assert!(codes(&brief, v).contains(&"title_unknown_word".to_string()));
    let mut v = good_direction();
    v["title"] = json!("DOCTOR PEQUENO");
    let issues = parse_direction(&v, &brief).unwrap_err();
    let accent = issues.iter().find(|i| i.code == "title_accent").unwrap();
    assert!(accent.hint.as_deref().unwrap().contains("PEQUEÑO"));
    let mut v = good_direction();
    v["title"] = json!("¿DOCTOR PEQUENO?");
    let (corrected, _) = parse_direction_pruning_props(&v, &brief).unwrap();
    assert_eq!(corrected.title.as_deref(), Some("¿DOCTOR PEQUEÑO?"));
    let mut v = good_direction();
    v["title"] = json!("");
    assert!(codes(&brief, v).contains(&"title_missing".to_string()));
}

#[test]
fn local_action_title_uses_the_spoken_clause_when_it_adds_another_action() {
    let mut brief = brief_for(&full_project(), &[]);
    brief.beat.narration = "Y está observando a su padre, como si supiera algo.".into();
    let v = json!({
        "title":"EL DIJO MIRA AL PADRE",
        "visual_action":{"subject":"padre","verb":"observar","must_show":["padre"]}
    });
    let (direction, _) = parse_direction_pruning_props(&v, &brief).unwrap();
    assert_eq!(
        direction.title.as_deref(),
        Some("Y ESTÁ OBSERVANDO A SU PADRE")
    );
}

#[test]
fn a_named_character_that_is_not_in_the_cast_is_rejected() {
    let brief = brief_for(&full_project(), &[]);
    let mut v = good_direction();
    v["cast"][1]["who"] = json!("sabio");
    let c = codes(&brief, v);
    assert!(c.contains(&"unknown_character".to_string()), "{c:?}");
    assert!(c.contains(&"cast_missing".to_string()), "{c:?}");
    let mut v = good_direction();
    v["composition"] = json!("El sabio mira desde la izquierda");
    assert!(codes(&brief, v).contains(&"unknown_character".to_string()));
    let mut v = good_direction();
    v["cast"] = json!([]);
    assert!(codes(&brief, v).contains(&"cast_missing".to_string()));
}

#[test]
fn local_context_exposes_visual_identity_without_importing_future_events() {
    let mut brief = brief_for(&full_project(), &[]);
    brief.setting.as_mut().unwrap().backdrop = "una enorme caja fuerte".into();
    brief.cast[0].anchor = "gafas, después esconde el testamento secreto".into();
    let text = ferimenty_playbook::brief::render_local_identities(&brief);
    assert!(text.contains("gafas"));
    assert!(!text.contains("caja fuerte") && !text.contains("testamento"));
}

#[test]
fn an_episode_role_uses_a_free_symbol_only_when_the_voice_mentions_it() {
    let mut brief = brief_for(&full_project(), &[]);
    brief.beat.narration = "La vecina llamó a la puerta y el doctor le abrió.".into();
    let figure: ferimenty_domain::DirectedFigure = serde_json::from_value(json!({
        "who":"sabio", "role":"vecina", "intent":"de lado, tranquila", "size":"medium",
        "outfit":"gafas"
    }))
    .unwrap();
    assert_eq!(
        ferimenty_playbook::brief::directed_symbol(&brief, &figure),
        Some("sabio")
    );
    brief.beat.narration = "El doctor abrió la puerta.".into();
    assert_eq!(
        ferimenty_playbook::brief::directed_symbol(&brief, &figure),
        None
    );
}

#[test]
fn anonymous_segmentation_symbols_do_not_become_approved_identities() {
    let mut p = full_project();
    let anchors = &mut p.guion.versiones[0].story_memory.as_mut().unwrap().cast;
    anchors[0].name = "Lucía".into();
    anchors[1].name = "Tomás".into();
    p.beats[0].texto_narracion = "El padre cierra la puerta.".into();
    assert!(brief_for(&p, &[]).cast.is_empty());
    p.beats[0].texto_narracion = "Tomás espera en la puerta.".into();
    assert_eq!(brief_for(&p, &[]).cast[0].name, "Tomás");
}

#[test]
fn local_author_can_name_an_episode_role_before_choosing_a_symbol() {
    let mut brief = brief_for(&full_project(), &[]);
    brief.beat.narration = "La vecina llamó a la puerta y el doctor le abrió.".into();
    let raw = json!({
        "title":"LA VECINA LLAMÓ",
        "visual_action":{"subject":"vecina","verb":"llamar","must_show":["vecina"]},
        "cast":[{"who":"vecina","intent":"de lado, tranquila","size":"medium","outfit":"gafas"}]
    });
    let (direction, _) = parse_direction_pruning_props(&raw, &brief).unwrap();
    let figure = &direction.cast[0];
    assert_eq!(figure.role.as_deref(), Some("vecina"));
    assert!(directed_symbol(&brief, figure).is_some());
}

#[test]
fn size_data_and_agreement_follow_the_narration() {
    let brief = brief_for(&full_project(), &[]);
    let mut v = good_direction();
    v["cast"][1]["size"] = json!("large");
    assert_eq!(codes(&brief, v), ["size_contrast_missing"]);
    let mut v = good_direction();
    v["cast"][1]["size"] = json!("medium");
    assert_eq!(
        codes(&brief, v),
        ["size_contrast_missing"],
        "grande y mediano no basta"
    );

    let p = project(
        true,
        &[],
        beat(
            BeatType::Stat,
            "3 de cada 10 personas ignoran la alarma cuando suena.",
            &["doctor"],
        ),
    );
    let stat = brief_for(&p, &[]);
    let base = json!({
        "action":"El doctor señala la campana mientras suena","focal_point":"La cifra",
        "composition":"Título arriba, doctor abajo","title":"3 DE CADA 10 IGNORAN LA ALARMA",
        "cast":[{"who":"doctor","intent":"de frente, serio","size":"large"}],
        "props":["campana"],"emphasis":"1 la cifra","data_point":"3 de cada 10","mood":null
    });
    assert!(codes(&stat, base.clone()).is_empty());
    let mut v = base.clone();
    v["title"] = json!("3 DE CADA 10 IGNORA LA ALARMA");
    assert_eq!(codes(&stat, v), ["title_agreement"]);
    let mut v = base.clone();
    v["title"] = json!("MUCHOS IGNORAN LA ALARMA");
    assert_eq!(codes(&stat, v), ["data_not_in_title"]);
    let mut v = base;
    v["data_point"] = json!("9 de cada 10");
    assert_eq!(codes(&stat, v), ["data_point_not_in_narration"]);
}

#[test]
fn spec_coherence_checks_cast_props_and_relative_size() {
    let brief = brief_for(&full_project(), &[]);
    let d = parse_direction(&good_direction(), &brief).unwrap();
    let mut spec: SceneSpec = serde_json::from_str(include_str!(
        "../../ferimenty-domain/src/model/fixtures/scene_spec_duo.json"
    ))
    .unwrap();
    let member = |id: &str, pose: &str, slot: &str, scale: f32| CastMember {
        id: id.into(),
        pose: pose.into(),
        expression: "worried".into(),
        slot: slot.into(),
        scale,
        outfit: None,
        body: None,
        look: None,
    };
    spec.cast = vec![
        member("enemigo", "front", "right", 1.0),
        member("doctor", "side", "left", 0.9),
    ];
    spec.props = vec![];
    let c: Vec<_> = check_spec_against_direction(&brief, &d, &spec)
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert_eq!(c, ["direction_prop_missing", "size_mismatch"]);
    spec.props = vec![PropRef {
        id: "campana".into(),
        slot: "left".into(),
        tint: None,
        count: None,
        size: None,
        faces: None,
    }];
    spec.cast[1].scale = 0.6;
    let c: Vec<_> = check_spec_against_direction(&brief, &d, &spec)
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert_eq!(
        c,
        ["slot_collision"],
        "el prop comparte slot con un personaje"
    );
    spec.props[0].slot = "above-right".into();
    assert!(check_spec_against_direction(&brief, &d, &spec).is_empty());
    spec.cast.pop();
    assert_eq!(
        check_spec_against_direction(&brief, &d, &spec)[0].code,
        "direction_cast_missing"
    );
}

#[test]
fn the_direction_title_is_imposed_on_the_spec() {
    let brief = brief_for(&full_project(), &[]);
    let d = parse_direction(&good_direction(), &brief).unwrap();
    let mut spec = json!({"title":{"text":"OTRA COSA","accent_word":"COSA"}});
    impose_direction_title(&mut spec, &d);
    assert_eq!(spec["title"]["text"], "ENEMIGO ENORME, DOCTOR PEQUEÑO");
    assert_eq!(spec["title"]["accent_word"], serde_json::Value::Null);
}

#[test]
fn pruning_drops_only_decorative_props_and_canonicalizes_ids() {
    let brief = brief_for(&full_project(), &[]);
    let mut v = good_direction();
    v["props"] = json!(["libro antiguo", "alarma", "reloj", "lupa", "nube"]);
    let (d, dropped) = parse_direction_pruning_props(&v, &brief).unwrap();
    assert_eq!(
        d.props,
        ["campana", "lupa"],
        "alarma pasa a su id y la lupa es accesorio"
    );
    assert_eq!(dropped, ["libro antiguo", "reloj", "nube"]);
    // Un error que no es de props sigue siendo un error.
    let mut v = good_direction();
    v["title"] = json!("");
    v["props"] = json!(["pizarra"]);
    assert!(parse_direction_pruning_props(&v, &brief).is_err());
    // La vía estricta también devuelve ids canónicos.
    let mut v = good_direction();
    v["props"] = json!(["alarma"]);
    assert_eq!(parse_direction(&v, &brief).unwrap().props, ["campana"]);
}

#[test]
fn props_the_direction_did_not_choose_are_pruned_from_the_spec() {
    let brief = brief_for(&full_project(), &[]);
    let d = parse_direction(&good_direction(), &brief).unwrap();
    let mut spec = json!({"props":[{"id":"campana","slot":"above-right"},{"id":"ventana","slot":"above-left"}]});
    prune_props_not_in_direction(&mut spec, &brief, &d);
    assert_eq!(
        spec["props"],
        json!([{"id":"campana","slot":"above-right"}])
    );
}

#[test]
fn colliding_prop_slots_move_to_a_free_slot_of_the_template() {
    let brief = brief_for(&full_project(), &[]);
    let mut spec = json!({
        "template":"title-infographic",
        "cast":[{"id":"sabio","slot":"grid-1"},{"id":"doctor","slot":"grid-2"}],
        "props":[{"id":"reloj","slot":"grid-1"},{"id":"nube","slot":"grid-2"},{"id":"campana","slot":"grid-3"}]
    });
    resolve_slot_collisions(&mut spec, &brief);
    let slots: Vec<&str> = spec["props"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["slot"].as_str().unwrap())
        .collect();
    assert_eq!(slots, ["grid-3", "grid-4", "grid-5"]);
}

/// S0: el contexto de secuencia y la hoja de hechos son opcionales. Mientras nadie los rellene, el
/// brief no los escribe y su `hash` no cambia respecto de los proyectos v14 y v15.
#[test]
fn brief_without_sequence_or_facts_does_not_serialize_them() {
    let brief = brief_for(&full_project(), &[]);
    assert!(brief.sequence.is_none() && brief.facts.is_none());
    let json = serde_json::to_value(&brief).unwrap();
    assert!(json.get("sequence").is_none() && json.get("facts").is_none());
    let again: SceneBrief = serde_json::from_value(json).unwrap();
    assert_eq!(again, brief);
}

#[test]
fn an_unaccented_name_resolves_only_when_unambiguous() {
    let mut p = full_project();
    let cast = &mut p.guion.versiones[0].story_memory.as_mut().unwrap().cast;
    cast[0].name = "Inés".into();
    p.beats[0].personajes_presentes = vec!["INES".into()];
    p.beats[0].texto_narracion = "Ella saluda desde la puerta.".into();
    let brief = brief_for(&p, &[]);
    assert_eq!(brief.cast.len(), 1);
    assert_eq!(brief.cast[0].name, "Inés");
    let figure = serde_json::from_value(json!({
        "who":"Ines","intent":"saluda","size":"large"
    }))
    .unwrap();
    assert_eq!(
        ferimenty_playbook::brief::directed_symbol(&brief, &figure),
        Some("doctor")
    );
    p.guion.versiones[0].story_memory.as_mut().unwrap().cast[1].name = "Ínes".into();
    assert!(brief_for(&p, &[]).cast.is_empty());
}

#[test]
fn a_shot_about_a_thing_binds_no_human_role() {
    let voice = "Un globo sube sobre el puerto.";
    let p = project(false, &[], beat(BeatType::Prop, voice, &[]));
    let raw = json!({
        "visual_action": {"subject":"globo", "verb":"subir", "must_show":["globo"],
                          "subject_kind":"cosa"},
        "title":"EL GLOBO SUBE",
        "cast":[{"who":"cuerpo", "role":"globo", "intent":"sube", "size":"large"}]
    });
    let (direction, _) =
        ferimenty_playbook::brief::parse_direction_pruning_props(&raw, &brief_for(&p, &[]))
            .unwrap();
    assert!(direction.cast.is_empty());
}

#[test]
fn only_the_local_director_title_is_closed() {
    let brief = brief_for(&full_project(), &[]);
    let mut v = good_direction();
    v["title"] = json!("EL ENEMIGO ENORME SE ACERCA AL");
    // La lectura que no poda (texto ajeno) respeta el rótulo tal como llega.
    let written = parse_direction(&v, &brief).unwrap();
    assert_eq!(
        written.title.as_deref(),
        Some("EL ENEMIGO ENORME SE ACERCA AL")
    );
    let (local, _) = parse_direction_pruning_props(&v, &brief).unwrap();
    assert_eq!(local.title.as_deref(), Some("EL ENEMIGO ENORME SE ACERCA"));
}
