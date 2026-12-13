//! ENT-1 y ENT-3 sobre los casos de uso (los usan HTTP, MCP y la CLI): cada entrada hostil se
//! rechaza con `SCHEMA_INVALID` y un mensaje accionable, o llega como texto inerte y normalizado.
//! `cargo test -p ferimenty-app --test security_inputs`.

mod common;
use common::*;
use ferimenty_domain::{
    BeatId, Emotion, FerimentyError, Phase, PipelineState, ProjectId, SceneDirection, VoiceRef,
};
use ferimenty_ports::*;
use serde_json::json;

const NUL: &str = "a\0b";
const BIDI: &str = "ab\u{202E}cd\u{2066}";

/// `(código del contrato, [(code, path)])` de un rechazo de validación.
fn rejected(e: FerimentyError) -> Vec<(String, String)> {
    assert_eq!(e.code(), "SCHEMA_INVALID", "{e}");
    match e {
        FerimentyError::Validation(r) => {
            assert!(!r.ok);
            assert!(
                r.errors
                    .iter()
                    .all(|i| i.hint.is_some() && !i.message.is_empty())
            );
            r.errors.into_iter().map(|i| (i.code, i.path)).collect()
        }
        other => panic!("se esperaba Validation: {other}"),
    }
}

fn has(found: &[(String, String)], code: &str, path: &str) -> bool {
    found.iter().any(|(c, p)| c == code && p == path)
}

#[tokio::test]
async fn project_text_fields_are_bounded_normalized_and_free_of_controls() {
    let h = harness(Opts::default());
    for (field, bad) in [
        ("/nombre", NUL),
        ("/prompt_inicial", "idea\u{1b}[31m"),
        ("/ajustes/restricciones_guion", "x\u{7f}"),
    ] {
        let mut r = create_req(8);
        match field {
            "/nombre" => r.nombre = bad.into(),
            "/prompt_inicial" => r.prompt_inicial = bad.into(),
            _ => r.ajustes.restricciones_guion = bad.into(),
        }
        let found = rejected(h.app.create(r).await.unwrap_err());
        assert!(has(&found, "control_char", field), "{field}: {found:?}");
    }
    // Enormes: se corta antes de procesar y el mensaje dice el máximo.
    let mut r = create_req(8);
    r.nombre = "n".repeat(2_000_000);
    r.prompt_inicial = "i".repeat(12_001);
    r.ajustes.restricciones_guion = "r".repeat(1_501);
    let found = rejected(h.app.create(r).await.unwrap_err());
    for path in ["/nombre", "/prompt_inicial", "/ajustes/restricciones_guion"] {
        assert!(has(&found, "too_long", path), "{path}: {found:?}");
    }
    // Vacíos tras recortar.
    let mut r = create_req(8);
    r.nombre = "   ".into();
    assert!(has(
        &rejected(h.app.create(r).await.unwrap_err()),
        "empty",
        "/nombre"
    ));
}

#[tokio::test]
async fn markup_and_injection_strings_are_stored_as_inert_text_and_display_text_is_cleaned() {
    let h = harness(Opts::default());
    let hostile = [
        "<script>alert(1)</script>",
        "\"><img src=x onerror=alert(1)>",
        "</svg><script>",
        "'; DROP TABLE projects;--",
        "../../etc/passwd",
        "%2e%2e%2f",
        "{\\an8\\fs500}",
        "$(touch /tmp/x)",
        "; rm -rf /",
        "file:///etc/passwd",
        "javascript:alert(1)",
    ];
    for payload in hostile {
        let mut r = create_req(8);
        r.nombre = payload.into();
        r.prompt_inicial = payload.into();
        r.ajustes.restricciones_guion = payload.into();
        let id = h.app.create(r).await.unwrap().id;
        let p = h.app.get(&id).await.unwrap();
        // El texto llega intacto: la defensa está en cada destino (escape, parámetros, argv).
        assert_eq!(p.nombre, payload);
        assert_eq!(p.prompt_inicial, payload);
        assert_eq!(p.ajustes.restricciones_guion, payload);
    }
    // La tabla de proyectos sigue entera tras `DROP TABLE` como texto.
    assert_eq!(h.app.list().await.unwrap().len(), hostile.len());
    // Bidi y ancho cero se eliminan del texto de pantalla; NFC y espacios se normalizan.
    let mut r = create_req(8);
    r.nombre = format!("  {BIDI}\u{200B}  Jose\u{301}  ");
    let id = h.app.create(r).await.unwrap().id;
    assert_eq!(h.app.get(&id).await.unwrap().nombre, "abcd José");
}

#[tokio::test]
async fn identifiers_and_settings_reject_paths_bidi_and_oversize() {
    let h = harness(Opts::default());
    for id in [
        "../../etc/passwd",
        "%2e%2e%2f",
        "a/b",
        "..",
        "id\0",
        "id\u{202E}",
        &"x".repeat(65),
    ] {
        let e = h.app.get(&ProjectId::new(id)).await.unwrap_err();
        assert!(has(&rejected(e), "bad_id", "/id"), "{id:?}");
        assert!(h.app.delete(&ProjectId::new(id)).await.is_err());
    }
    // Un id válido pero inexistente sigue siendo 404.
    assert!(matches!(
        h.app.get(&ProjectId::new("no-existe")).await.unwrap_err(),
        FerimentyError::NotFound(_)
    ));
    let mut r = create_req(8);
    r.ajustes.idioma = "es\u{202E}".into();
    r.ajustes.estilo.preset = "../../etc".into();
    r.ajustes.estilo.acento = Some("a b".into());
    r.ajustes.tonos_guion = vec!["ok".into(), "x/../y".into()];
    r.ajustes.voz = VoiceRef::Sample("../../etc/passwd".into());
    let found = rejected(h.app.create(r).await.unwrap_err());
    for path in [
        "/ajustes/idioma",
        "/ajustes/estilo/preset",
        "/ajustes/estilo/acento",
        "/ajustes/tonos_guion/1",
        "/ajustes/voz",
    ] {
        assert!(found.iter().any(|(_, p)| p == path), "{path}: {found:?}");
    }
    let mut r = create_req(8);
    r.ajustes.voz = VoiceRef::Builtin("v\0oz".into());
    assert!(has(
        &rejected(h.app.create(r).await.unwrap_err()),
        "control_char",
        "/ajustes/voz"
    ));
    let mut r = create_req(8);
    r.ajustes.tonos_guion = (0..40).map(|i| format!("t{i}")).collect();
    assert!(has(
        &rejected(h.app.create(r).await.unwrap_err()),
        "too_many",
        "/ajustes/tonos_guion"
    ));
}

#[tokio::test]
async fn existing_projects_with_old_oversize_text_still_open_and_edit() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    // Un proyecto guardado antes de los límites: se escribe directo en el repositorio.
    let mut p = h.app.get(&id).await.unwrap();
    p.nombre = "N".repeat(5_000);
    p.prompt_inicial = "I".repeat(50_000);
    p.ajustes.restricciones_guion = "R".repeat(9_000);
    let v = h.repo.save(&p, p.version).await.unwrap();
    // Leer no valida.
    let got = h.app.get(&id).await.unwrap();
    assert_eq!(got.nombre.len(), 5_000);
    // Editar otro campo no revalida los textos que no cambian.
    let patch = ProjectPatch {
        duracion_objetivo_seg: Some(45.0),
        ajustes: Some(got.ajustes.clone()),
        ..Default::default()
    };
    let updated = h.app.update(&id, patch, Some(v)).await.unwrap();
    assert_eq!(updated.duracion_objetivo_seg, 45.0);
    assert_eq!(updated.prompt_inicial.len(), 50_000);
    // Cambiar el texto sí lo valida.
    let patch = ProjectPatch {
        nombre: Some("Z".repeat(500)),
        ..Default::default()
    };
    assert!(has(
        &rejected(h.app.update(&id, patch, None).await.unwrap_err()),
        "too_long",
        "/nombre"
    ));
}

#[tokio::test]
async fn unknown_json_fields_are_ignored_and_never_assigned() {
    let h = harness(Opts::default());
    let body = json!({
        "nombre": "Con extras", "prompt_inicial": "idea", "duracion_objetivo_seg": 30.0,
        "id": "robado", "estado": "ENSAMBLADO", "version": 99, "guion": {"versiones": []},
        "beats": [{"id": "b99"}], "__proto__": {"x": 1}, "$where": "1==1", "ajustes_extra": 1
    });
    let req: CreateProject = serde_json::from_value(body).unwrap();
    let id = h.app.create(req).await.unwrap().id;
    let p = h.app.get(&id).await.unwrap();
    assert_ne!(p.id.as_str(), "robado");
    assert_eq!(p.estado, PipelineState::Borrador);
    assert_eq!(p.version, 1);
    assert!(p.beats.is_empty() && p.guion.versiones.is_empty());
}

#[tokio::test]
async fn client_script_is_bounded_and_cleaned() {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 8).await;
    let para = |t: &str| ScriptParagraph {
        text: t.into(),
        emotion: Emotion::Neutral,
        phase: Phase::Concepto,
        emphasis: None,
    };
    let found = rejected(
        h.app
            .submit_script(&id, vec![para(NUL)], None)
            .await
            .unwrap_err(),
    );
    assert!(has(&found, "control_char", "/paragraphs/0/text"));
    let many: Vec<_> = (0..201).map(|_| para("hola")).collect();
    assert!(has(
        &rejected(h.app.submit_script(&id, many, None).await.unwrap_err()),
        "too_many",
        "/paragraphs"
    ));
    let long = vec![para(&"p".repeat(6_001))];
    assert!(has(
        &rejected(h.app.submit_script(&id, long, None).await.unwrap_err()),
        "too_long",
        "/paragraphs/0/text"
    ));
    let total: Vec<_> = (0..14).map(|_| para(&"t".repeat(5_900))).collect();
    assert!(
        rejected(h.app.submit_script(&id, total, None).await.unwrap_err())
            .iter()
            .any(|(c, p)| c == "too_long" && p == "el guion")
    );
    let mut emphasized = para("hola");
    emphasized.emphasis = Some((0..21).map(|i| format!("w{i}")).collect());
    assert!(has(
        &rejected(
            h.app
                .submit_script(&id, vec![emphasized], None)
                .await
                .unwrap_err()
        ),
        "too_many",
        "/paragraphs/0/emphasis"
    ));
    // Bidi: se elimina y se avisa; el texto guardado no lo contiene.
    let words = "hola mundo ".repeat(20);
    let report = h
        .app
        .submit_script(&id, vec![para(&format!("{BIDI} {words}"))], None)
        .await
        .unwrap();
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.code == "invisible_removed")
    );
    let p = h.app.get(&id).await.unwrap();
    assert!(p.guion.versiones[0].texto.starts_with("abcd hola"));
}

async fn beat_ready() -> (Harness, ProjectId) {
    let h = harness(Opts::default());
    let id = new_project(&h.app, 30).await;
    advance_to(&h.app, &id, PipelineState::Segmentado).await;
    (h, id)
}

fn beat_input(id: Option<&str>, text: &str) -> BeatInput {
    BeatInput {
        beat_id: id.map(BeatId::new),
        texto_narracion: text.into(),
        concepto: "Concepto".into(),
        tipo: ferimenty_domain::BeatType::Solo,
        emocion: Emotion::Neutral,
        fase: Phase::Concepto,
        personajes_presentes: Vec::new(),
    }
}

#[tokio::test]
async fn beats_reject_path_ids_control_and_oversize() {
    let (h, id) = beat_ready().await;
    let mut hostile = beat_input(Some("../../etc/passwd"), NUL);
    hostile.concepto = "c".repeat(161);
    hostile.personajes_presentes = vec!["Ana\u{1b}".into(), "p".repeat(61)];
    let found = rejected(
        h.app
            .submit_beats(&id, vec![hostile], None)
            .await
            .unwrap_err(),
    );
    for (code, path) in [
        ("bad_beat_id", "/beats/0/beat_id"),
        ("control_char", "/beats/0/texto_narracion"),
        ("too_long", "/beats/0/concepto"),
        ("control_char", "/beats/0/personajes_presentes/0"),
        ("too_long", "/beats/0/personajes_presentes/1"),
    ] {
        assert!(has(&found, code, path), "{code} {path}: {found:?}");
    }
    let many: Vec<_> = (0..201)
        .map(|i| beat_input(None, &format!("b {i}")))
        .collect();
    assert!(has(
        &rejected(h.app.submit_beats(&id, many, None).await.unwrap_err()),
        "too_many",
        "/beats"
    ));
    let big = beat_input(None, &"x".repeat(3_001));
    assert!(has(
        &rejected(h.app.submit_beats(&id, vec![big], None).await.unwrap_err()),
        "too_long",
        "/beats/0/texto_narracion"
    ));
    let crowd = BeatInput {
        personajes_presentes: (0..13).map(|i| format!("P{i}")).collect(),
        ..beat_input(None, "ok")
    };
    assert!(has(
        &rejected(
            h.app
                .submit_beats(&id, vec![crowd], None)
                .await
                .unwrap_err()
        ),
        "too_many",
        "/beats/0/personajes_presentes"
    ));
    // Edición y alta de beats por el mismo camino.
    let beat = h.app.get(&id).await.unwrap().beats[0].id.clone();
    let patch = BeatPatch {
        texto_narracion: Some("a\0".into()),
        ..Default::default()
    };
    assert!(has(
        &rejected(h.app.edit_beat(&id, &beat, patch).await.unwrap_err()),
        "control_char",
        "/texto_narracion"
    ));
    // Solo bidi: se elimina y el beat se añade con narración vacía (el validador de beats decide).
    let last = h.app.get(&id).await.unwrap().beats.pop().unwrap().id;
    h.app.delete_beat(&id, &last).await.unwrap();
    let added = h
        .app
        .add_beat(&id, None, beat_input(None, "\u{202E}"))
        .await
        .unwrap();
    assert_eq!(
        h.app.get_scene(&id, &added).await.unwrap().texto_narracion,
        ""
    );
    let order = vec![BeatId::new("../b01"), BeatId::new("b01")];
    assert!(has(
        &rejected(h.app.reorder_beats(&id, order).await.unwrap_err()),
        "bad_beat_id",
        "/orden/0"
    ));
    // Marcado en un beat válido: texto inerte guardado tal cual.
    let payload = "<img src=x onerror=alert(1)>";
    let patch = BeatPatch {
        concepto: Some(payload.into()),
        ..Default::default()
    };
    let b = h.app.edit_beat(&id, &beat, patch).await.unwrap();
    assert_eq!(b.concepto, payload);
}

#[tokio::test]
async fn scene_direction_and_spec_are_bounded() {
    let (h, id) = beat_ready().await;
    let beat = h.app.get(&id).await.unwrap().beats[0].id.clone();
    let mut d = SceneDirection::basic("accion", "foco", "composición");
    d.user_note = Some("n".repeat(401));
    let found = rejected(h.app.check_direction(&id, &beat, d).await.unwrap_err());
    assert!(has(&found, "too_long", "/user_note"));
    let mut d = SceneDirection::basic("a\0", "foco", "composición");
    d.user_note = Some("{\\an8\\fs500} $(touch /tmp/x)".into());
    let found = rejected(h.app.check_direction(&id, &beat, d).await.unwrap_err());
    assert!(has(&found, "control_char", "/action"));
    // El override de ASS llega como texto; el escape ocurre al generar subtítulos (render-plan).
    let mut d = SceneDirection::basic("acción", "foco", "composición");
    d.user_note = Some("\u{202E}{\\an8\\fs500}".into());
    let check = h.app.check_direction(&id, &beat, d).await.unwrap();
    assert_eq!(check.direction.user_note.as_deref(), Some("{\\an8\\fs500}"));
    // Una spec gigante se rechaza antes de parsear.
    let spec = json!({"beat_id": beat.as_str(), "pad": "x".repeat(2_200_000)});
    let e = h
        .app
        .submit_scene_spec(&id, &beat, spec, None)
        .await
        .unwrap_err();
    assert!(has(&rejected(e), "too_long", "/spec"));
    let narration = NarrationEdit {
        texto: "z".repeat(3_001),
        regenerar_voz: false,
        regenerar_imagen: false,
    };
    assert!(has(
        &rejected(
            h.app
                .edit_narration(&id, &beat, narration)
                .await
                .unwrap_err()
        ),
        "too_long",
        "/texto"
    ));
}
