//! Las mismas suites de conformidad que `MemoryRepository`, más reapertura y concurrencia.

use ferimenty_adapter_sqlite::SqliteRepository;
use ferimenty_domain::{JobStatus, ProjectId};
use ferimenty_ports::{EventStore, JobRepository, ProjectRepository};
use ferimenty_testkit::builders::{sample_event, sample_job, sample_project};
use ferimenty_testkit::{FixedClock, conformance::block_on};
use std::sync::Arc;

fn mem() -> SqliteRepository {
    SqliteRepository::open_in_memory(Arc::new(FixedClock::default())).unwrap()
}

ferimenty_testkit::repository_suite!(sqlite_memory, mem());

#[test]
fn schema_version_is_set_and_reopen_keeps_data() {
    block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/ferimenty.db");
        let clock = || Arc::new(FixedClock::default());
        let at = FixedClock::default_instant();
        {
            let r = SqliteRepository::open(&path, clock()).unwrap();
            assert_eq!(r.schema_version().unwrap(), 1);
            let p = sample_project("p1", "Uno", at);
            r.create(&p).await.unwrap();
            r.save(&p, p.version).await.unwrap();
            r.upsert(&sample_job("j1", "p1", JobStatus::Running, at))
                .await
                .unwrap();
            r.append(sample_event("p1", 1)).await.unwrap();
            r.append(sample_event("p1", 2)).await.unwrap();
        }
        let r = SqliteRepository::open(&path, clock()).unwrap();
        assert_eq!(
            r.schema_version().unwrap(),
            1,
            "migrar dos veces no duplica"
        );
        let p = ProjectRepository::get(&r, &ProjectId::new("p1"))
            .await
            .unwrap();
        assert_eq!(p.version, 2);
        assert_eq!(r.list().await.unwrap().len(), 1);
        assert_eq!(r.mark_interrupted_on_boot().await.unwrap(), 1);
        let id = ProjectId::new("p1");
        assert_eq!(r.last_seq(&id).await, 2);
        assert_eq!(r.append(sample_event("p1", 3)).await.unwrap(), 3);
    });
}

#[test]
fn newer_schema_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.db");
    SqliteRepository::open(&path, Arc::new(FixedClock::default())).unwrap();
    // Simula una base de una versión futura.
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch("PRAGMA user_version = 99")
        .unwrap();
    assert!(SqliteRepository::open(&path, Arc::new(FixedClock::default())).is_err());
}

#[test]
fn concurrent_saves_one_winner_and_events_unique_across_connections() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c.db");
        let clock = || Arc::new(FixedClock::default());
        // Dos conexiones independientes al mismo archivo.
        let a = Arc::new(SqliteRepository::open(&path, clock()).unwrap());
        let b = Arc::new(SqliteRepository::open(&path, clock()).unwrap());
        let p = sample_project("p1", "Uno", FixedClock::default_instant());
        a.create(&p).await.unwrap();

        let mut saves = Vec::new();
        for i in 0..8 {
            let r = if i % 2 == 0 { a.clone() } else { b.clone() };
            let p = p.clone();
            saves.push(tokio::spawn(async move { r.save(&p, p.version).await }));
        }
        let mut ok = 0;
        for h in saves {
            if h.await.unwrap().is_ok() {
                ok += 1;
            }
        }
        assert_eq!(ok, 1, "solo una escritura con la misma versión base gana");
        assert_eq!(
            ProjectRepository::get(a.as_ref(), &p.id)
                .await
                .unwrap()
                .version,
            p.version + 1
        );

        let mut apps = Vec::new();
        for i in 0..20u32 {
            let r = if i % 2 == 0 { a.clone() } else { b.clone() };
            apps.push(tokio::spawn(async move {
                r.append(sample_event("p1", i)).await.unwrap()
            }));
        }
        let mut seqs = Vec::new();
        for h in apps {
            seqs.push(h.await.unwrap());
        }
        seqs.sort();
        assert_eq!(seqs, (1..=20).collect::<Vec<u64>>());
    });
}

/// Contrato v7: un proyecto guardado por v6 (sin `scene_authoring` ni la dirección ampliada) abre
/// con el modo `single` y conserva su dirección de tres campos.
#[test]
fn v6_project_without_scene_authoring_opens_as_single() {
    block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v6.db");
        let at = FixedClock::default_instant();
        let clock = || Arc::new(FixedClock::default());
        {
            let r = SqliteRepository::open(&path, clock()).unwrap();
            r.create(&sample_project("p6", "Viejo", at)).await.unwrap();
        }
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute(
                "UPDATE projects SET doc = json_remove(doc, '$.ajustes.scene_authoring') WHERE id = 'p6'",
                [],
            )
            .unwrap();
        let r = SqliteRepository::open(&path, clock()).unwrap();
        let p = ProjectRepository::get(&r, &ProjectId::new("p6"))
            .await
            .unwrap();
        assert_eq!(
            p.ajustes.scene_authoring,
            ferimenty_domain::SceneAuthoring::Single
        );
        let doc: serde_json::Value = serde_json::from_str(
            &rusqlite::Connection::open(&path)
                .unwrap()
                .query_row("SELECT doc FROM projects WHERE id = 'p6'", [], |row| {
                    row.get::<_, String>(0)
                })
                .unwrap(),
        )
        .unwrap();
        assert!(
            doc["ajustes"].get("scene_authoring").is_none(),
            "la prueba parte de un documento v6"
        );
    });
}
