//! Prueba de punta a punta con SQLite + FS reales y fakes del testkit (docs/contratos/CAMBIO-2.md):
//! crear -> `run_all(force_approve)` -> ENSAMBLADO, vía la raíz de composición del perfil `fake`.

use ferimenty::{build, load_profile};
use ferimenty_ports::{ArtifactStore, ProjectService};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fake_profile_sqlite_fs_e2e() {
    let dir = tempfile::tempdir().unwrap();
    let b = build(&load_profile("fake").unwrap(), Some(dir.path())).unwrap();
    let id = ferimenty_app::scenario::create_and_run_all(&b.app)
        .await
        .unwrap();
    let renders = b.artifacts.list_renders(&id).await.unwrap();
    assert_eq!(renders.len(), 1);
    assert!(dir.path().join("ferimenty.db").is_file());
    assert!(
        dir.path()
            .join("proyectos")
            .join(id.as_str())
            .join("renders")
            .is_dir()
    );
    // Persistió de verdad: el proyecto se lee de SQLite.
    assert_eq!(b.app.list().await.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn run_subcommand_logic_ends_with_placeholder_mp4() {
    let dir = tempfile::tempdir().unwrap();
    let b = build(&load_profile("fake").unwrap(), Some(dir.path())).unwrap();
    let r = ferimenty::run::run(
        &b,
        ferimenty::run::RunOptions {
            prompt: "El sistema inmune".into(),
            seconds: 30.0,
            speed: 1.0,
            force_approve: true,
            script_mode: None,
            effort: None,
            story_depth: Some(ferimenty_domain::StoryDepth::High),
            scene_authoring: None,
            render_engine: None,
            nodes: None,
            rhythm: None,
            auto_scenes: false,
        },
    )
    .await
    .unwrap();
    assert_eq!(r.state, ferimenty_domain::PipelineState::Ensamblado);
    assert_eq!(
        b.app
            .get(&r.project)
            .await
            .unwrap()
            .ajustes
            .profundidad_historia,
        Some(ferimenty_domain::StoryDepth::High)
    );
    assert!(r.mp4.unwrap().is_file());
}

/// CLI (contrato v15): `--rhythm 6` en 30 s son exactamente 5 imágenes y `--nodes 4`, exactamente 4.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn run_subcommand_density_modes_give_exact_beat_counts() {
    for (nodes, rhythm, expected) in [(None, Some(6.0), 5), (Some(4), None, 4)] {
        let dir = tempfile::tempdir().unwrap();
        let b = build(&load_profile("fake").unwrap(), Some(dir.path())).unwrap();
        let r = ferimenty::run::run(
            &b,
            ferimenty::run::RunOptions {
                prompt: "El sistema inmune".into(),
                seconds: 30.0,
                speed: 1.0,
                force_approve: true,
                script_mode: None,
                effort: None,
                story_depth: None,
                scene_authoring: None,
                render_engine: None,
                nodes,
                rhythm,
                auto_scenes: false,
            },
        )
        .await
        .unwrap();
        assert_eq!(b.app.get(&r.project).await.unwrap().beats.len(), expected);
    }
}
