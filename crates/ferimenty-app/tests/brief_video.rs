//! Videos breves (5 a 29 s): recorrido completo con el modelo simulado.

mod common;
use common::*;
use ferimenty_domain::{PipelineState, RenderEngine};
use ferimenty_ports::*;

fn request(seconds: f32) -> CreateProject {
    CreateProject {
        nombre: "Breve".into(),
        prompt_inicial: "Una gota cae en un estanque".into(),
        duracion_objetivo_seg: seconds,
        ajustes: Default::default(),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn brief_projects_get_a_few_images_and_explicit_counts_are_kept() {
    let h = harness(Opts::default());
    for (seconds, nodes) in [(5.0, 3), (8.0, 3), (10.0, 3), (20.0, 7), (30.0, 20)] {
        let id = h.app.create(request(seconds)).await.unwrap().id;
        let p = h.app.get(&id).await.unwrap();
        assert_eq!(p.ajustes.nodos_objetivo, nodes, "{seconds}");
    }
    let mut explicit = request(10.0);
    explicit.ajustes.nodos_objetivo = 5;
    let id = h.app.create(explicit).await.unwrap().id;
    assert_eq!(h.app.get(&id).await.unwrap().ajustes.nodos_objetivo, 5);
    for seconds in [4.9, 601.0] {
        assert!(h.app.create(request(seconds)).await.is_err(), "{seconds}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_five_second_animated_video_reaches_the_end() {
    let h = harness(Opts::default());
    let mut r = request(5.0);
    r.ajustes.render_engine = RenderEngine::AnimatedHtml;
    let id = h.app.create(r).await.unwrap().id;
    let job = h.app.run_all(&id, true).await.unwrap();
    let job = h.app.wait_job(&job).await.unwrap();
    assert_eq!(
        job.status,
        ferimenty_domain::JobStatus::Succeeded,
        "{:?}",
        job.error
    );
    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.estado, PipelineState::Ensamblado);
    // Tomas por frases, sin cortar ninguna.
    assert!((1..=2).contains(&p.beats.len()), "{}", p.beats.len());
    assert!(p.beats.iter().all(|b| b.texto_narracion.ends_with('.')));
    let version = p.guion.approved_version().unwrap();
    let words = version.texto.split_whitespace().count();
    // El guion simulado habla de otra cosa: queda la idea como frase.
    assert!(
        version.texto.starts_with("Una gota cae en un estanque."),
        "{}",
        version.texto
    );
    assert!(words <= 18, "{words}: {}", version.texto);
    let scenes = p.beats.iter().filter(|b| b.escena.is_some()).count();
    assert_eq!(scenes, p.beats.len());
    for b in &p.beats {
        let s = &b.escena.as_ref().unwrap().spec;
        println!(
            "{} «{}» cámara={:?} plantilla={:?}",
            b.id, b.texto_narracion, s.camera.movement, s.template
        );
    }
    println!("avisos: {:?}", labels(&events(&h.app, &id).await));
}
