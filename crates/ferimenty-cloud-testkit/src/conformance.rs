//! Suite de conformidad del puerto [`DocStore`]: el MISMO contrato debe cumplirlo `MemoryStore`
//! y cualquier adaptador real (MongoDB). Cada adaptador la invoca con un almacén vacío y aislado.
//!
//! Usa colecciones arbitrarias (`conf_*`): el adaptador debe crearlas bajo demanda.

use ferimenty_cloud_core::store::{Cmp, Cond, DocStore, Expect, Op, Sort, StoreError};
use serde_json::{Value, json};

fn insert(coll: &'static str, id: &str, doc: Value) -> Op {
    Op::Insert {
        coll,
        id: id.into(),
        doc,
    }
}

fn put(coll: &'static str, id: &str, doc: Value, expect: Expect) -> Op {
    Op::Put {
        coll,
        id: id.into(),
        doc,
        expect,
    }
}

async fn version(store: &dyn DocStore, coll: &str, id: &str) -> Option<u64> {
    store
        .get(coll, id)
        .await
        .unwrap()
        .and_then(|doc| doc["v"].as_u64())
}

/// Ejecuta todos los casos. Entra en pánico con un mensaje que nombra el caso fallido.
pub async fn run(store: &dyn DocStore) {
    assert!(
        store.ready().await.unwrap(),
        "ready: el almacén debe admitir transacciones"
    );
    insert_get_and_duplicate(store).await;
    put_expectations(store).await;
    delete_and_assert(store).await;
    transact_is_all_or_nothing(store).await;
    find_filters_sort_limit(store).await;
    counter(store).await;
}

async fn insert_get_and_duplicate(store: &dyn DocStore) {
    assert!(
        store.get("conf_a", "nada").await.unwrap().is_none(),
        "get de ausente"
    );
    store
        .transact(vec![insert("conf_a", "uno", json!({"x": 1}))])
        .await
        .unwrap();
    let doc = store
        .get("conf_a", "uno")
        .await
        .unwrap()
        .expect("insertado");
    assert_eq!(doc["_id"], "uno", "insert: _id");
    assert_eq!(doc["x"], 1, "insert: campos");
    assert_eq!(doc["v"], 1, "insert: v inicial");
    let err = store
        .transact(vec![insert("conf_a", "uno", json!({"x": 2}))])
        .await
        .unwrap_err();
    assert!(
        matches!(err, StoreError::Duplicate(..)),
        "insert duplicado: {err:?}"
    );
    assert_eq!(
        store.get("conf_a", "uno").await.unwrap().unwrap()["x"],
        1,
        "el duplicado no escribe"
    );
}

async fn put_expectations(store: &dyn DocStore) {
    // Absent crea; segunda vez, conflicto.
    store
        .transact(vec![put("conf_b", "p", json!({"n": 1}), Expect::Absent)])
        .await
        .unwrap();
    assert_eq!(version(store, "conf_b", "p").await, Some(1));
    let err = store
        .transact(vec![put("conf_b", "p", json!({"n": 2}), Expect::Absent)])
        .await
        .unwrap_err();
    assert!(err.is_conflict(), "put Absent sobre existente: {err:?}");
    // Version correcta incrementa; versión obsoleta, conflicto.
    store
        .transact(vec![put(
            "conf_b",
            "p",
            json!({"n": 3}),
            Expect::Version(1),
        )])
        .await
        .unwrap();
    let doc = store.get("conf_b", "p").await.unwrap().unwrap();
    assert_eq!(
        (doc["n"].clone(), doc["v"].clone()),
        (json!(3), json!(2)),
        "put Version(1)"
    );
    let err = store
        .transact(vec![put(
            "conf_b",
            "p",
            json!({"n": 4}),
            Expect::Version(1),
        )])
        .await
        .unwrap_err();
    assert!(err.is_conflict(), "put con versión obsoleta: {err:?}");
    // Any crea o reemplaza (el reemplazo es total, no una mezcla).
    store
        .transact(vec![put(
            "conf_b",
            "q",
            json!({"a": 1, "b": 2}),
            Expect::Any,
        )])
        .await
        .unwrap();
    store
        .transact(vec![put("conf_b", "q", json!({"a": 9}), Expect::Any)])
        .await
        .unwrap();
    let doc = store.get("conf_b", "q").await.unwrap().unwrap();
    assert_eq!(doc["a"], 9, "put Any reemplaza");
    assert!(
        doc.get("b").is_none(),
        "put Any reemplaza el documento entero"
    );
    assert_eq!(doc["v"], 2, "put Any incrementa v");
}

async fn delete_and_assert(store: &dyn DocStore) {
    store
        .transact(vec![insert("conf_c", "d", json!({"k": 1}))])
        .await
        .unwrap();
    let stale = Op::Delete {
        coll: "conf_c",
        id: "d".into(),
        expect: Expect::Version(7),
    };
    assert!(
        store.transact(vec![stale]).await.unwrap_err().is_conflict(),
        "delete con versión obsoleta"
    );
    let assert_absent = Op::Assert {
        coll: "conf_c",
        id: "d".into(),
        expect: Expect::Absent,
    };
    assert!(
        store
            .transact(vec![assert_absent])
            .await
            .unwrap_err()
            .is_conflict(),
        "assert Absent sobre existente"
    );
    let assert_v = Op::Assert {
        coll: "conf_c",
        id: "d".into(),
        expect: Expect::Version(1),
    };
    store.transact(vec![assert_v]).await.unwrap();
    assert_eq!(
        version(store, "conf_c", "d").await,
        Some(1),
        "assert no escribe"
    );
    let delete = Op::Delete {
        coll: "conf_c",
        id: "d".into(),
        expect: Expect::Version(1),
    };
    store.transact(vec![delete]).await.unwrap();
    assert!(store.get("conf_c", "d").await.unwrap().is_none(), "delete");
    // `Absent` en un borrado: si el documento existe es un conflicto y NO se borra.
    store
        .transact(vec![insert("conf_c", "e", json!({"k": 2}))])
        .await
        .unwrap();
    let guarded = Op::Delete {
        coll: "conf_c",
        id: "e".into(),
        expect: Expect::Absent,
    };
    assert!(
        store
            .transact(vec![guarded])
            .await
            .unwrap_err()
            .is_conflict(),
        "delete Absent sobre existente"
    );
    assert!(
        store.get("conf_c", "e").await.unwrap().is_some(),
        "el conflicto no borra"
    );
    let on_missing = Op::Delete {
        coll: "conf_c",
        id: "no-existe".into(),
        expect: Expect::Absent,
    };
    store.transact(vec![on_missing]).await.unwrap();
    // Borrar un ausente con Any no falla.
    let delete = Op::Delete {
        coll: "conf_c",
        id: "d".into(),
        expect: Expect::Any,
    };
    store.transact(vec![delete]).await.unwrap();
}

async fn transact_is_all_or_nothing(store: &dyn DocStore) {
    store
        .transact(vec![insert("conf_d", "existe", json!({"k": 1}))])
        .await
        .unwrap();
    let err = store
        .transact(vec![
            insert("conf_d", "nuevo", json!({"k": 2})),
            put("conf_d", "existe", json!({"k": 9}), Expect::Version(1)),
            insert("conf_d", "existe", json!({"k": 3})),
        ])
        .await
        .unwrap_err();
    assert!(err.is_duplicate(), "transacción con duplicado: {err:?}");
    assert!(
        store.get("conf_d", "nuevo").await.unwrap().is_none(),
        "rollback del insert"
    );
    let doc = store.get("conf_d", "existe").await.unwrap().unwrap();
    assert_eq!(
        (doc["k"].clone(), doc["v"].clone()),
        (json!(1), json!(1)),
        "rollback del put"
    );
    // Varias colecciones en una transacción.
    store
        .transact(vec![
            insert("conf_d", "m1", json!({})),
            insert("conf_e", "m2", json!({})),
        ])
        .await
        .unwrap();
    assert!(store.get("conf_d", "m1").await.unwrap().is_some());
    assert!(store.get("conf_e", "m2").await.unwrap().is_some());
}

async fn find_filters_sort_limit(store: &dyn DocStore) {
    for (id, n, tag) in [("a", 1, "x"), ("b", 2, "y"), ("c", 3, "x"), ("d", 4, "y")] {
        store
            .transact(vec![insert(
                "conf_f",
                id,
                json!({"n": n, "tag": tag, "tags": [tag, "all"]}),
            )])
            .await
            .unwrap();
    }
    let ids = |docs: Vec<Value>| -> Vec<String> {
        docs.iter()
            .map(|d| d["_id"].as_str().unwrap().to_string())
            .collect()
    };
    let sort = Some(Sort {
        field: "n",
        desc: false,
    });
    let eq = store
        .find("conf_f", &[Cond::eq("tag", "x")], sort, 10)
        .await
        .unwrap();
    assert_eq!(ids(eq), ["a", "c"], "find Eq");
    let ne = store
        .find("conf_f", &[Cond::ne("tag", "x")], sort, 10)
        .await
        .unwrap();
    assert_eq!(ids(ne), ["b", "d"], "find Ne");
    let range = store
        .find("conf_f", &[Cond::gt("n", 1), Cond::lte("n", 3)], sort, 10)
        .await
        .unwrap();
    assert_eq!(ids(range), ["b", "c"], "find Gt + Lte");
    let lt = store
        .find("conf_f", &[Cond::lt("n", 3)], sort, 10)
        .await
        .unwrap();
    assert_eq!(ids(lt), ["a", "b"], "find Lt");
    let gte = store
        .find(
            "conf_f",
            &[Cond {
                field: "n",
                cmp: Cmp::Gte,
                value: json!(3),
            }],
            sort,
            10,
        )
        .await
        .unwrap();
    assert_eq!(ids(gte), ["c", "d"], "find Gte");
    let desc = store
        .find(
            "conf_f",
            &[],
            Some(Sort {
                field: "n",
                desc: true,
            }),
            2,
        )
        .await
        .unwrap();
    assert_eq!(ids(desc), ["d", "c"], "find orden descendente con límite");
    let in_array = store
        .find("conf_f", &[Cond::eq("tags", "y")], sort, 10)
        .await
        .unwrap();
    assert_eq!(
        ids(in_array),
        ["b", "d"],
        "find Eq sobre un arreglo comprueba pertenencia"
    );
    assert!(
        store.find("conf_f", &[], sort, 0).await.unwrap().is_empty(),
        "find con limit 0 devuelve cero filas, no «sin límite»"
    );
    assert!(
        store
            .find("conf_vacia", &[], None, 10)
            .await
            .unwrap()
            .is_empty(),
        "colección inexistente"
    );
}

async fn counter(store: &dyn DocStore) {
    assert_eq!(store.incr("conf_g", "k", 1, 1_000).await.unwrap(), 1);
    assert_eq!(store.incr("conf_g", "k", 2, 9_999).await.unwrap(), 3);
    assert_eq!(store.incr("conf_g", "k", -1, 9_999).await.unwrap(), 2);
    let doc = store.get("conf_g", "k").await.unwrap().unwrap();
    assert_eq!(doc["n"], 2, "incr: n");
    assert_eq!(
        doc["purgar_en"], 1_000,
        "incr conserva el purgar_en inicial"
    );
    assert_eq!(
        store.incr("conf_g", "otro", 5, 1).await.unwrap(),
        5,
        "contadores independientes"
    );
}
