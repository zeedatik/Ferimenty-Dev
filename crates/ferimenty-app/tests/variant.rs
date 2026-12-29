mod common;

use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{PipelineState, ProjectId, Stage};
use ferimenty_ports::{
    ArtifactStore, BeatTranslation, LanguageVariantInput, PipelineService, ProjectService,
};

/// Espera a que la versión en `lang` deje de traducirse y devuelve su proyecto.
async fn wait_variant(app: &ferimenty_app::App, id: &ProjectId, lang: &str) -> ProjectId {
    for _ in 0..200 {
        let view = app.language_variants(id).await.unwrap();
        if let Some(v) = view["versiones"]
            .as_array()
            .and_then(|a| a.iter().find(|v| v["idioma"] == lang))
        {
            match v["estado"].as_str() {
                Some("listo") => return ProjectId::new(v["proyecto"].as_str().unwrap()),
                Some("error") => panic!("falló la versión: {}", v["mensaje"]),
                _ => {}
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("la versión en {lang} no llegó a estar lista");
}

fn english(p: &ferimenty_domain::Project) -> Vec<BeatTranslation> {
    p.beats
        .iter()
        .enumerate()
        .map(|(i, b)| BeatTranslation {
            id: b.id.to_string(),
            narration: format!(
                "This is the English narration of scene {} and it was written for the test.",
                i + 1
            ),
            title: if b.escena.as_ref().unwrap().spec.title.text.is_empty() {
                None
            } else {
                Some(format!("Scene {} in English", i + 1))
            },
            chip: None,
        })
        .collect()
}

#[tokio::test]
async fn the_variant_reuses_the_images_and_redoes_what_depends_on_the_language() {
    let h = harness(Opts::default());
    let id = h.app.create(create_req(3)).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    let src = h.app.get(&id).await.unwrap();
    let src_pngs: Vec<_> = src
        .beats
        .iter()
        .map(|b| {
            b.escena
                .as_ref()
                .unwrap()
                .png
                .as_ref()
                .unwrap()
                .sha256
                .clone()
        })
        .collect();

    let out = h
        .app
        .create_language_variant(
            &id,
            LanguageVariantInput {
                language: "en".into(),
                translations: Some(english(&src)),
                montage_texts: None,
                start: false,
                lip_sync: false,
            },
        )
        .await
        .unwrap();
    assert_eq!(out["ya_existia"], false);
    let vid = ProjectId::new(out["proyecto"].as_str().unwrap());
    let v = h.app.get(&vid).await.unwrap();

    assert_eq!(v.ajustes.idioma, "en");
    assert_eq!(v.nombre, format!("{} (EN)", src.nombre));
    assert_eq!(
        v.estado,
        PipelineState::Segmentado,
        "falta voz, escenas y ensamblado"
    );
    assert_eq!(v.beats.len(), src.beats.len());
    assert!(
        v.beats[0]
            .texto_narracion
            .starts_with("This is the English narration of scene 1")
    );
    assert!(
        v.beats.iter().all(|b| b.audio.is_none()),
        "la voz se rehace en el idioma nuevo"
    );
    assert!(
        v.guion
            .approved_version()
            .unwrap()
            .texto
            .contains("scene 2")
    );
    // Las imágenes sin texto traducido se conservan tal cual (mismos bytes).
    for (b, sha) in v.beats.iter().zip(&src_pngs) {
        let png = b.escena.as_ref().unwrap().png.as_ref();
        if let Some(png) = png {
            assert_eq!(&png.sha256, sha);
        }
    }
    let dir = h.artifacts.resolve(&vid, "png").await.unwrap();
    assert!(
        dir.is_dir(),
        "las imágenes del original están en el proyecto nuevo"
    );

    // Vinculadas en los dos sentidos.
    let view = h.app.language_variants(&id).await.unwrap();
    assert_eq!(view["versiones"][0]["idioma"], "en");
    assert_eq!(view["disponibles"][0], "en");
    let back = h.app.language_variants(&vid).await.unwrap();
    assert_eq!(back["origen"]["origen"], id.to_string());

    // Pedirla de nuevo no duplica nada.
    let again = h
        .app
        .create_language_variant(
            &id,
            LanguageVariantInput {
                language: "en".into(),
                translations: Some(english(&src)),
                montage_texts: None,
                start: false,
                lip_sync: false,
            },
        )
        .await
        .unwrap();
    assert_eq!(again["ya_existia"], true);
    assert_eq!(again["proyecto"], out["proyecto"]);

    // El flujo sigue solo: voz, escenas y ensamblado de la versión.
    run_stage_ok(&h.app, &vid, Stage::Voice).await;
    run_stage_ok(&h.app, &vid, Stage::Scenes).await;
    run_stage_ok(&h.app, &vid, Stage::Assemble).await;
    assert_eq!(
        h.app.get(&vid).await.unwrap().estado,
        PipelineState::Ensamblado
    );
}

#[tokio::test]
async fn a_translation_that_is_still_in_the_original_language_is_refused() {
    let h = harness(Opts::default());
    let id = h.app.create(create_req(3)).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    let src = h.app.get(&id).await.unwrap();
    let mut bad = english(&src);
    bad[1].narration =
        "Esta es la narración de la escena y todavía está en el idioma de origen, no se tradujo."
            .into();
    let err = h
        .app
        .create_language_variant(
            &id,
            LanguageVariantInput {
                language: "en".into(),
                translations: Some(bad),
                montage_texts: None,
                start: false,
                lip_sync: false,
            },
        )
        .await
        .unwrap_err();
    assert!(err.to_string().contains("sigue en"), "{err}");
    // Nada se creó a medias.
    assert!(
        h.app.language_variants(&id).await.unwrap()["versiones"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    // Mismo idioma, idioma desconocido o imágenes pendientes tampoco valen.
    for lang in ["es", "fr"] {
        assert!(
            h.app
                .create_language_variant(
                    &id,
                    LanguageVariantInput {
                        language: lang.into(),
                        translations: None,
                        montage_texts: None,
                        start: false,
                        lip_sync: false,
                    }
                )
                .await
                .is_err()
        );
    }
    let fresh = h.app.create(create_req(3)).await.unwrap().id;
    assert!(
        h.app
            .create_language_variant(
                &fresh,
                LanguageVariantInput {
                    language: "en".into(),
                    translations: None,
                    montage_texts: None,
                    start: false,
                    lip_sync: false,
                }
            )
            .await
            .is_err()
    );
    let _ = (
        &h.app as &dyn ProjectService,
        &h.app as &dyn PipelineService,
    );
}

#[tokio::test]
async fn without_translations_the_local_model_adapts_the_script() {
    let h = harness(Opts::default());
    let id = h.app.create(create_req(3)).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    let out = h
        .app
        .create_language_variant(
            &id,
            LanguageVariantInput {
                language: "en".into(),
                translations: None,
                montage_texts: None,
                start: false,
                lip_sync: false,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        out["estado"], "traduciendo",
        "responde enseguida y sigue en segundo plano"
    );
    let vid = wait_variant(&h.app, &id, "en").await;
    let v = h.app.get(&vid).await.unwrap();
    assert_eq!(v.ajustes.idioma, "en");
    assert!(
        v.beats[1].texto_narracion.contains("scene 2"),
        "{}",
        v.beats[1].texto_narracion
    );
    assert!(v.beats.iter().all(|b| b.audio.is_none()));
}

#[tokio::test]
async fn a_project_that_asked_for_another_language_gets_it_when_it_finishes_assembling() {
    let h = harness(Opts::default());
    let mut req = create_req(3);
    req.ajustes.idiomas_extra = vec!["en".into()];
    let id = h.app.create(req).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    run_stage_ok(&h.app, &id, Stage::Assemble).await;

    let vid = wait_variant(&h.app, &id, "en").await;
    let v = h.app.get(&vid).await.unwrap();
    assert_eq!(v.ajustes.idioma, "en");
    assert!(
        v.ajustes.idiomas_extra.is_empty(),
        "una versión no pide más versiones"
    );
}
