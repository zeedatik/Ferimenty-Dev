//! Pruebas contra un MongoDB real (réplica de un miembro, `deploy/cloud/compose.local.yaml`).
//! Van con `#[ignore]` para que no aparezcan como «ok» sin haber corrido:
//! `cargo test -p ferimenty-cloud-adapter-mongo -- --ignored`.
//! URI opcional: `FERIMENTY_MONGO_URI` (por defecto la documentada en `deploy/cloud/README.md`).

use ferimenty_cloud_adapter_mongo::MongoStore;
use ferimenty_cloud_core::store::{DocStore, Expect, Op};
use ferimenty_cloud_testkit::conformance;
use serde_json::json;
use std::sync::Arc;

const DEFAULT_URI: &str =
    "mongodb://127.0.0.1:27017/?replicaSet=ferimenty-local&directConnection=true";

/// Base aislada por prueba; se elimina al terminar.
async fn fresh(name: &str) -> MongoStore {
    let uri = std::env::var("FERIMENTY_MONGO_URI").unwrap_or_else(|_| DEFAULT_URI.into());
    let db = format!("ferimenty_it_{name}_{}", std::process::id());
    let store = MongoStore::connect(&uri, &db)
        .await
        .expect("conexión a Mongo");
    store.drop_database().await.expect("limpiar");
    MongoStore::connect(&uri, &db).await.expect("reconexión")
}

#[tokio::test]
#[ignore = "requiere el Mongo local de deploy/cloud; ejecutar con --ignored"]
async fn mongo_store_passes_the_docstore_conformance_suite() {
    let store = fresh("conformance").await;
    conformance::run(&store).await;
    store.drop_database().await.unwrap();
}

#[tokio::test]
#[ignore = "requiere el Mongo local de deploy/cloud; ejecutar con --ignored"]
async fn expiry_round_trips_as_unix_seconds() {
    let store = fresh("ttl").await;
    store
        .transact(vec![Op::Insert {
            coll: "uniq",
            id: "k".into(),
            doc: json!({"ref": "x", "purgar_en": 4_102_444_800_i64}),
        }])
        .await
        .unwrap();
    let doc = store.get("uniq", "k").await.unwrap().unwrap();
    assert_eq!(doc["purgar_en"], 4_102_444_800_i64);
    store.drop_database().await.unwrap();
}

#[tokio::test]
#[ignore = "requiere el Mongo local de deploy/cloud; ejecutar con --ignored"]
async fn concurrent_reservations_of_one_unique_key_have_a_single_winner() {
    let store = Arc::new(fresh("race").await);
    let mut tasks = Vec::new();
    for i in 0..8 {
        let store = store.clone();
        tasks.push(tokio::spawn(async move {
            store
                .transact(vec![
                    Op::Insert {
                        coll: "uniq",
                        id: "intento:cuenta-1".into(),
                        doc: json!({"ref": format!("intento-{i}")}),
                    },
                    Op::Insert {
                        coll: "intentos_pago",
                        id: format!("intento-{i}"),
                        doc: json!({"cuenta_id": "cuenta-1"}),
                    },
                ])
                .await
        }));
    }
    let mut ok = 0;
    for t in tasks {
        match t.await.unwrap() {
            Ok(()) => ok += 1,
            Err(e) => assert!(e.is_duplicate() || e.is_conflict(), "{e:?}"),
        }
    }
    assert_eq!(ok, 1, "exactamente una reserva debe ganar");
    let rows = store.find("intentos_pago", &[], None, 10).await.unwrap();
    assert_eq!(
        rows.len(),
        1,
        "las transacciones perdedoras no dejan escrituras parciales"
    );
    store.drop_database().await.unwrap();
}

#[tokio::test]
#[ignore = "requiere el Mongo local de deploy/cloud; ejecutar con --ignored"]
async fn concurrent_versioned_puts_conflict_instead_of_overwriting() {
    let store = Arc::new(fresh("version").await);
    store
        .transact(vec![Op::Insert {
            coll: "derechos",
            id: "c".into(),
            doc: json!({"version": 0}),
        }])
        .await
        .unwrap();
    let mut tasks = Vec::new();
    for i in 0..6 {
        let store = store.clone();
        tasks.push(tokio::spawn(async move {
            store
                .transact(vec![Op::Put {
                    coll: "derechos",
                    id: "c".into(),
                    doc: json!({"version": i + 1}),
                    expect: Expect::Version(1),
                }])
                .await
        }));
    }
    let mut ok = 0;
    for t in tasks {
        if t.await.unwrap().is_ok() {
            ok += 1;
        }
    }
    assert_eq!(ok, 1, "solo un Put con Version(1) puede ganar");
    assert_eq!(store.get("derechos", "c").await.unwrap().unwrap()["v"], 2);
    store.drop_database().await.unwrap();
}

#[tokio::test]
async fn ready_is_false_when_the_server_is_unreachable() {
    // No requiere Mongo: el cliente apunta a un puerto cerrado y debe fallar al conectar.
    let result = MongoStore::connect(
        "mongodb://127.0.0.1:1/?serverSelectionTimeoutMS=300&directConnection=true",
        "ferimenty_it_unreachable",
    )
    .await;
    assert!(result.is_err());
}
