//! E2E en proceso (docs/14 N3): create -> run_all(force_approve) -> ENSAMBLADO con todos los fakes.

mod common;
use common::*;
use ferimenty_domain::{JobStatus, PipelineState};
use ferimenty_ports::*;
use std::time::Instant;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn create_run_all_force_approve_reaches_ensamblado_with_exact_events() {
    let h = harness(Opts::default());
    let t0 = Instant::now();
    let id = new_project(&h.app, 8).await;
    let job = h.app.run_all(&id, true).await.unwrap();
    let j = h.app.wait_job(&job).await.unwrap();
    let elapsed = t0.elapsed();
    assert_eq!(j.status, JobStatus::Succeeded, "{:?}", j.error);
    assert!(elapsed.as_secs_f32() < 5.0, "tardó {elapsed:?}");

    let p = h.app.get(&id).await.unwrap();
    assert_eq!(p.estado, PipelineState::Ensamblado);
    assert_eq!(p.beats.len(), 8);
    assert!(p.beats.iter().all(|b| b.audio.is_some()));
    assert!(
        p.beats
            .iter()
            .all(|b| b.escena.as_ref().is_some_and(|e| e.png.is_some()))
    );
    assert_eq!(p.guion.version_aprobada, Some(1));
    let renders = h.artifacts.list_renders(&id).await.unwrap();
    assert_eq!(renders.len(), 1);
    assert_eq!(renders[0].nombre, "video_v1.mp4");
    assert_eq!(j.result.as_ref().unwrap()["state"], "ENSAMBLADO");

    // Secuencia exacta de eventos.
    let evs = events(&h.app, &id).await;
    let seqs: Vec<u64> = evs.iter().map(|e| e.seq).collect();
    assert_eq!(
        seqs,
        (1..=evs.len() as u64).collect::<Vec<_>>(),
        "seq monótono sin huecos"
    );
    let mut expected: Vec<String> = vec![
        "queued:Script",
        "started:Script",
        "progress:Script",
        "progress:Script",
        "script_version:1",
        "progress:Script", // extracción de la memoria (contrato v8)
        "state:Borrador->GuionGenerado",
        "completed:Script",
        "state:GuionGenerado->GuionAprobado",
        "started:Segment",
        "progress:Segment",
        "state:GuionAprobado->Segmentado",
        "completed:Segment",
        "started:Voice",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    expected.extend((0..8).map(|_| "progress:Voice".to_string()));
    // El fake escribe ahora un guion dentro de la banda de palabras; sus avisos de tiempos de
    // ensamblado dependen de la longitud y no son parte de la secuencia que se fija aquí.
    let got: Vec<String> = labels(&evs)
        .into_iter()
        // Sin personas en la narración del fake no hay figura de relleno y las tomas se parecen:
        // el aviso de variedad es correcto y tampoco es parte de la secuencia.
        .filter(|l| l != "warning:Assemble:timing" && l != "warning:Scenes:sequence_variety")
        .collect();
    // Aviso de duración (la narración del fake es más corta que el objetivo de 30 s): opcional.
    let after_voice = 14 + 8;
    assert_eq!(&got[..after_voice], &expected[..], "{got:#?}");
    let mut rest: Vec<String> = Vec::new();
    if got[after_voice].starts_with("warning:Voice:duration_mismatch") {
        rest.push(got[after_voice].clone());
    }
    rest.extend(
        [
            "state:Segmentado->AudioListo",
            "completed:Voice",
            "started:Scenes",
        ]
        .map(String::from),
    );
    // Por beat: progreso LLM, progreso captura... (2 por beat, primero todos los de LLM), luego SceneReady x8.
    let mut tail: Vec<String> = rest.clone();
    tail.extend((0..8).map(|_| "progress:Scenes".to_string())); // fase LLM
    for n in 1..=8 {
        tail.push("progress:Scenes".to_string()); // captura
        tail.push(format!("scene_ready:b{n:02}"));
    }
    tail.extend(
        [
            "state:AudioListo->ImagenesListas",
            "completed:Scenes",
            "started:Assemble",
        ]
        .map(String::from),
    );
    tail.extend((0..8).map(|_| "progress:Assemble".to_string()));
    tail.extend(["state:ImagenesListas->Ensamblado", "completed:Assemble"].map(String::from));
    assert_eq!(&got[after_voice..], &tail[..], "{got:#?}");

    // Invariante de recursos: el LLM se descargó y nunca coincidió con Chromium.
    assert_eq!(
        h.alive.violations.load(std::sync::atomic::Ordering::SeqCst),
        0
    );
    assert_eq!(h.gate.peak(), 1);
    assert!(h.gate.active().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn scenario_helper_runs_green() {
    let h = harness(Opts::default());
    let id = ferimenty_app::scenario::create_and_run_all(&h.app)
        .await
        .unwrap();
    let st = h.app.status(&id).await.unwrap();
    assert_eq!(st.estado, PipelineState::Ensamblado);
    assert!(
        st.etapas
            .iter()
            .all(|e| e.estado == ferimenty_domain::StageRunState::Hecha && !e.obsoleta)
    );
    assert!(st.job_activo.is_none());
}
