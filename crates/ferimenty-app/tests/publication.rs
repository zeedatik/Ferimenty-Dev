mod common;

use common::{Opts, advance_to, create_req, harness};
use ferimenty_domain::PipelineState;
use ferimenty_ports::{ArtifactStore, PipelineService, ProjectService, PublicationInput};
use serde_json::{Value, json};

fn art(w: u32, h: u32) -> String {
    let mut s = format!(
        "<svg viewBox=\"0 0 {w} {h}\"><rect width=\"{w}\" height=\"{h}\" fill=\"#102030\"/>"
    );
    for i in 0..40u32 {
        s.push_str(&format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"#{:02x}88cc\"/>",
            (i * 47) % w,
            (i * 31) % h,
            20 + i,
            40 + i * 4
        ));
    }
    s.push_str("</svg>");
    s
}

fn input(cover: Option<String>) -> PublicationInput {
    PublicationInput {
        title: "El robot que aprendió a hackear".into(),
        hashtags: vec!["IA".into(), "Robots".into(), "hacking".into()],
        hook: "fyp".into(),
        cover_svg: cover,
        cover_path: None,
        cover_has_title: None,
        description: None,
    }
}

/// Tamaño del video según lo que informa la propia publicación.
fn canvas(view: &Value) -> (u32, u32) {
    (
        view["portada"]["ancho"].as_u64().unwrap() as u32,
        view["portada"]["alto"].as_u64().unwrap() as u32,
    )
}

#[tokio::test]
async fn a_valid_proposal_is_saved_composed_and_delivered() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("Documents/Ferimenty");
    let h = harness(Opts {
        delivery_dir: Some(root.clone()),
        ..Opts::default()
    });
    let id = h.app.create(create_req(3)).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;

    let view = h.app.publication(&id).await.unwrap();
    assert_eq!(view["limites"]["hashtags_total"], 4);
    assert_eq!(view["limites"]["hashtags_del_tema"], 3);
    let (w, hh) = canvas(&view);
    assert_eq!(
        view["portada"]["viewbox"],
        format!("0 0 {w} {hh}"),
        "misma proporción que el video"
    );
    assert_eq!(view["portada"]["existe"], false);

    let done = h
        .app
        .submit_publication(&id, input(Some(art(w, hh))))
        .await
        .unwrap();
    assert_eq!(
        done["hashtags_en_orden"],
        json!(["#IA", "#Robots", "#hacking", "#fyp"])
    );
    let folder = root.join("Prueba");
    let text = std::fs::read_to_string(folder.join("Prueba publicación.txt")).unwrap();
    assert_eq!(
        text,
        "El robot que aprendió a hackear\n\n#IA #Robots #hacking #fyp"
    );
    assert!(
        folder.join("Prueba portada.png").is_file(),
        "portada junto al video"
    );

    let again = h.app.publication(&id).await.unwrap();
    assert_eq!(again["guardada"]["hook"], "#fyp");
    assert_eq!(again["portada"]["existe"], true);
}

#[tokio::test]
async fn bad_hashtags_or_a_cover_with_the_wrong_shape_are_refused() {
    let h = harness(Opts::default());
    let id = h.app.create(create_req(3)).await.unwrap().id;
    let (w, hh) = canvas(&h.app.publication(&id).await.unwrap());

    let mut many = input(None);
    many.hashtags.push("extra".into());
    assert!(
        h.app.submit_publication(&id, many).await.is_err(),
        "4 del tema + gancho no caben"
    );
    // Una portada con otra proporción no se acepta: se vería recortada.
    assert!(
        h.app
            .submit_publication(&id, input(Some(art(hh, w))))
            .await
            .is_err()
    );
    // Con texto o scripts tampoco.
    let hostile = art(w, hh).replace(
        "</svg>",
        "<text x=\"9\" y=\"9\">hola</text><script>1</script></svg>",
    );
    assert!(
        h.app
            .submit_publication(&id, input(Some(hostile)))
            .await
            .is_err()
    );
    // Sin portada es válido (queda el aviso), y nada de lo rechazado se guardó.
    let ok = h.app.submit_publication(&id, input(None)).await.unwrap();
    assert_eq!(ok["avisos"][0]["codigo"], "sin_portada");
    let _ = (
        &h.app as &dyn ProjectService,
        &h.app as &dyn PipelineService,
    );
}

#[tokio::test]
async fn a_finished_image_is_the_cover_and_nothing_is_written_over_it() {
    let h = harness(Opts::default());
    let id = h.app.create(create_req(3)).await.unwrap().id;
    let (w, hh) = canvas(&h.app.publication(&id).await.unwrap());
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str, w: u32, h: u32| {
        let path = dir.path().join(name);
        image::RgbImage::from_fn(w, h, |x, _| image::Rgb([(x % 251) as u8, 40, 90]))
            .save(&path)
            .unwrap();
        Some(path.display().to_string())
    };
    let with = |path: Option<String>| PublicationInput {
        cover_path: path,
        description: Some("Dos frases sobre el video.".into()),
        ..input(None)
    };
    assert!(
        h.app
            .submit_publication(&id, with(file("ancha.png", hh, w)))
            .await
            .is_err(),
        "otra proporción se vería recortada"
    );
    let done = h
        .app
        .submit_publication(&id, with(file("bien.png", w, hh)))
        .await
        .unwrap();
    assert_eq!(done["completa"], true, "{done}");
    let view = h.app.publication(&id).await.unwrap();
    assert_eq!(view["portada"]["guardada"]["ancho"], w);
    assert!(view["portada"]["guardada"]["url"].as_str().unwrap().contains("publicacion/portada.png"));
    assert!(view["guardada"]["caption"].as_str().unwrap().contains("Dos frases"));
    let kept = std::fs::read(
        h.artifacts
            .resolve(&id, "publicacion/portada.png")
            .await
            .unwrap(),
    )
    .unwrap();
    let kept = image::load_from_memory(&kept).unwrap().to_rgb8();
    assert_eq!(kept.dimensions(), (w, hh));
    assert_eq!(kept.get_pixel(100, hh - 200).0, [100, 40, 90]);
}
