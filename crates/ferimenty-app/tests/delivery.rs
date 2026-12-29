mod common;

use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{PipelineState, Stage};
use ferimenty_ports::{PipelineService, ProjectService};

#[tokio::test]
async fn an_assembled_video_is_copied_to_the_users_folder() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("Documents/Ferimenty");
    let h = harness(Opts {
        delivery_dir: Some(root.clone()),
        ..Opts::default()
    });
    let id = h.app.create(create_req(3)).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    run_stage_ok(&h.app, &id, Stage::Assemble).await;

    let copy = root.join("Prueba").join("Prueba v1.mp4");
    assert!(copy.is_file(), "falta {}", copy.display());
    assert!(root.join("Prueba").join(".ferimenty-proyecto").is_file());
    // La salud informa de la carpeta para que la pantalla la muestre.
    let health = ferimenty_ports::CatalogService::health(&h.app).await;
    assert_eq!(
        health.carpeta_entrega.as_deref(),
        Some(root.to_str().unwrap())
    );
    let _ = (
        &h.app as &dyn PipelineService,
        &h.app as &dyn ProjectService,
    );
}

#[tokio::test]
async fn without_a_delivery_folder_nothing_is_copied() {
    let h = harness(Opts::default());
    let id = h.app.create(create_req(3)).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::ImagenesListas).await;
    run_stage_ok(&h.app, &id, Stage::Assemble).await;
    assert!(
        ferimenty_ports::CatalogService::health(&h.app)
            .await
            .carpeta_entrega
            .is_none()
    );
}
