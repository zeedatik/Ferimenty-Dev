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

/// Contrato v8: un proyecto guardado por v4 a v7 (sin `esfuerzo`, con `modo_guion` y sin
/// `continuity`) abre sin migrar datos y el esfuerzo efectivo sale de `modo_guion`; al guardarlo de
/// nuevo no se inventa un `esfuerzo` ni una `continuity`.
#[test]
fn v7_project_without_effort_opens_and_derives_it_from_the_legacy_mode() {
    block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v7.db");
        let at = FixedClock::default_instant();
        let clock = || Arc::new(FixedClock::default());
        {
            let r = SqliteRepository::open(&path, clock()).unwrap();
            r.create(&sample_project("p7", "Viejo", at)).await.unwrap();
            r.create(&sample_project("p7t", "Razonado", at))
                .await
                .unwrap();
        }
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute(
            "UPDATE projects SET doc = json_remove(doc, '$.ajustes.esfuerzo') WHERE id IN ('p7','p7t')",
            [],
        )
        .unwrap();
        conn.execute(
            "UPDATE projects SET doc = json_set(doc, '$.ajustes.modo_guion', 'thinking') WHERE id = 'p7t'",
            [],
        )
        .unwrap();
        drop(conn);
        let r = SqliteRepository::open(&path, clock()).unwrap();
        let fast = ProjectRepository::get(&r, &ProjectId::new("p7"))
            .await
            .unwrap();
        let thinking = ProjectRepository::get(&r, &ProjectId::new("p7t"))
            .await
            .unwrap();
        assert_eq!(fast.ajustes.esfuerzo, None);
        assert_eq!(
            fast.ajustes.effective_effort(),
            ferimenty_domain::ScriptEffort::Low
        );
        assert_eq!(
            thinking.ajustes.effective_effort(),
            ferimenty_domain::ScriptEffort::Medium
        );
        assert!(fast.guion.versiones.iter().all(|v| v.continuity.is_none()));
        // Reescribirlo no añade `esfuerzo`: sigue siendo un documento legible por v7.
        let again = fast.clone();
        let v = ProjectRepository::save(&r, &again, fast.version)
            .await
            .unwrap();
        assert!(v > fast.version);
        let doc: serde_json::Value = serde_json::from_str(
            &rusqlite::Connection::open(&path)
                .unwrap()
                .query_row("SELECT doc FROM projects WHERE id = 'p7'", [], |row| {
                    row.get::<_, String>(0)
                })
                .unwrap(),
        )
        .unwrap();
        assert!(doc["ajustes"].get("esfuerzo").is_none());
    });
}

/// Contrato v8: un proyecto con esfuerzo y memoria enriquecida se guarda y se lee idéntico, y un
/// lector v7 (que ignora campos desconocidos de `ScriptVersion`) conserva el resto.
#[test]
fn v8_effort_and_continuity_round_trip_through_sqlite() {
    block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v8.db");
        let at = FixedClock::default_instant();
        let r = SqliteRepository::open(&path, Arc::new(FixedClock::default())).unwrap();
        let mut p = sample_project("p8", "Nuevo", at);
        p.ajustes.esfuerzo = Some(ferimenty_domain::ScriptEffort::High);
        p.guion.versiones.push(ferimenty_domain::ScriptVersion {
            version: 1,
            texto: "Marta subió al faro.".into(),
            feedback: None,
            story_memory: None,
            continuity: Some(
                serde_json::from_value(serde_json::json!({
                    "protagonist": {"name": "Marta"},
                    "meta": {"text_sha256": "x", "depth": "profunda", "extractor": "m",
                             "architecture": "B", "created_at": "2026-11-19T00:00:00Z"}
                }))
                .unwrap(),
            ),
            creado_en: at,
        });
        r.create(&p).await.unwrap();
        let back = ProjectRepository::get(&r, &ProjectId::new("p8"))
            .await
            .unwrap();
        assert_eq!(
            back.ajustes.esfuerzo,
            Some(ferimenty_domain::ScriptEffort::High)
        );
        assert_eq!(
            back.guion.versiones[0].continuity,
            p.guion.versiones[0].continuity
        );
    });
}

/// Contrato v9: historial de la imagen, voz por escena y nota del usuario sobreviven a SQLite, y un
/// proyecto v8 (sin esos campos) se abre con valores vacíos.
#[test]
fn v9_scene_history_and_voice_round_trip_and_v8_opens_empty() {
    block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let at = FixedClock::default_instant();
        let r = SqliteRepository::open(dir.path().join("v9.db"), Arc::new(FixedClock::default()))
            .unwrap();
        let mut p = sample_project("p9", "Nuevo", at);
        let spec: serde_json::Value = serde_json::from_str(include_str!(
            "../../ferimenty-domain/src/model/fixtures/scene_spec_duo.json"
        ))
        .unwrap();
        p.beats.push(
            serde_json::from_value(serde_json::json!({
                "id": "b01", "texto_narracion": "hola", "concepto": "c", "tipo": "solo",
                "emocion": "neutral", "fase": "gancho", "personajes_presentes": [],
                "duracion_estimada_seg": 1.0, "audio": null,
                "escena": {"spec": spec, "spec_hash": "h", "origen": "llm", "intentos": 1,
                           "estado": "valida", "informe": null, "png": null}
            }))
            .unwrap(),
        );
        let scene = p.beats[0].escena.as_mut().unwrap();
        scene.direction = Some({
            let mut d = ferimenty_domain::SceneDirection::basic("a", "f", "c");
            d.user_note = Some("mirar a la derecha".into());
            d
        });
        scene.archive("prompt_editado", at);
        p.beats[0].voz = Some(ferimenty_domain::VoiceRef::Builtin("alterna".into()));
        r.create(&p).await.unwrap();
        let back = ProjectRepository::get(&r, &ProjectId::new("p9"))
            .await
            .unwrap();
        assert_eq!(back.beats[0], p.beats[0]);
        assert_eq!(back.beats[0].escena.as_ref().unwrap().historial.len(), 1);

        // v8: sin `historial` ni `voz` el JSON se lee y no los inventa al reescribirlo.
        let mut old = serde_json::to_value(&back.beats[0]).unwrap();
        old.as_object_mut().unwrap().remove("voz");
        old["escena"].as_object_mut().unwrap().remove("historial");
        let beat: ferimenty_domain::Beat = serde_json::from_value(old).unwrap();
        assert!(beat.voz.is_none() && beat.escena.as_ref().unwrap().historial.is_empty());
        let text = serde_json::to_string(&beat).unwrap();
        assert!(!text.contains("historial") && !text.contains("\"voz\""));
    });
}

/// ENT-3: cargas de inyección SQL como texto y como id. Todo viaja por parámetros: los datos
/// vuelven idénticos, no hay efectos laterales y las tablas siguen ahí.
#[test]
fn sql_injection_payloads_are_stored_and_returned_verbatim() {
    block_on(async {
        let r = mem();
        let at = FixedClock::default_instant();
        let payloads = [
            "'; DROP TABLE projects;--",
            "\" OR 1=1 --",
            "x'); DELETE FROM projects; --",
            "Robert'); DROP TABLE jobs;--",
            "\\'; ATTACH DATABASE '/tmp/x.db' AS pwn;--",
            "<script>alert(1)</script>\u{202E}",
            "%27%3B%20DROP%20TABLE%20projects",
        ];
        for (i, payload) in payloads.iter().enumerate() {
            let id = format!("{payload}{i}");
            let mut p = sample_project(&id, payload, at);
            p.prompt_inicial = (*payload).into();
            r.create(&p).await.unwrap();
            let got = ProjectRepository::get(&r, &ProjectId::new(&id))
                .await
                .unwrap();
            assert_eq!(got.nombre, *payload);
            assert_eq!(got.prompt_inicial, *payload);
            r.append(sample_event(&id, 1)).await.unwrap();
        }
        let all = r.list().await.unwrap();
        assert_eq!(all.len(), payloads.len(), "ningún payload borró filas");
        for (i, payload) in payloads.iter().enumerate() {
            r.delete(&ProjectId::new(format!("{payload}{i}")))
                .await
                .unwrap();
        }
        assert!(r.list().await.unwrap().is_empty());
        // Las tablas siguen: se puede crear de nuevo.
        r.create(&sample_project("p1", "Otra vez", at))
            .await
            .unwrap();
        assert_eq!(r.list().await.unwrap().len(), 1);
    });
}
