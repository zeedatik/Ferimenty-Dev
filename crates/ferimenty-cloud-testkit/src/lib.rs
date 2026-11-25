//! Adaptadores en memoria para pruebas del contrato de Ferimenty Cloud.

use async_trait::async_trait;
use ferimenty_cloud_core::ports::Clock;
use ferimenty_cloud_core::store::{Cmp, Cond, Doc, DocStore, Expect, Op, Sort, StoreError};
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};

pub struct TestClock(AtomicI64);

impl TestClock {
    pub fn new(now: i64) -> Self {
        Self(AtomicI64::new(now))
    }

    pub fn advance(&self, secs: i64) {
        self.0.fetch_add(secs, SeqCst);
    }
}

impl Clock for TestClock {
    fn now(&self) -> i64 {
        self.0.load(SeqCst)
    }
}

#[derive(Default)]
pub struct MemoryStore {
    docs: Mutex<Collections>,
    /// Simula una base caída: `ready()` pasa a `false` (los servicios responden 503).
    down: std::sync::atomic::AtomicBool,
}

impl MemoryStore {
    /// `false` simula que el almacén no puede ejecutar transacciones.
    pub fn set_ready(&self, ready: bool) {
        self.down.store(!ready, SeqCst);
    }
}

type Collections = BTreeMap<String, BTreeMap<String, Doc>>;

fn compare(left: &Value, right: &Value) -> Option<Ordering> {
    if let (Some(a), Some(b)) = (left.as_i64(), right.as_i64()) {
        return Some(a.cmp(&b));
    }
    if let (Some(a), Some(b)) = (left.as_u64(), right.as_u64()) {
        return Some(a.cmp(&b));
    }
    if let (Some(a), Some(b)) = (left.as_str(), right.as_str()) {
        return Some(a.cmp(b));
    }
    None
}

fn matches(doc: &Doc, cond: &Cond) -> bool {
    let value = doc.get(cond.field).unwrap_or(&Value::Null);
    let order = compare(value, &cond.value);
    let equal = value == &cond.value
        || value
            .as_array()
            .is_some_and(|values| values.contains(&cond.value));
    match cond.cmp {
        Cmp::Eq => equal,
        Cmp::Ne => !equal,
        Cmp::Lt => order == Some(Ordering::Less),
        Cmp::Lte => order.is_some_and(Ordering::is_le),
        Cmp::Gt => order == Some(Ordering::Greater),
        Cmp::Gte => order.is_some_and(Ordering::is_ge),
    }
}

fn expect_doc(
    current: Option<&Doc>,
    expect: Expect,
    coll: &str,
    id: &str,
) -> Result<(), StoreError> {
    let valid = match expect {
        Expect::Any => true,
        Expect::Absent => current.is_none(),
        Expect::Version(v) => current.and_then(|doc| doc["v"].as_u64()) == Some(v),
    };
    valid
        .then_some(())
        .ok_or_else(|| StoreError::Conflict(coll.into(), id.into()))
}

fn save(documents: &mut BTreeMap<String, Doc>, id: String, mut doc: Doc) -> Result<(), StoreError> {
    let version = documents
        .get(&id)
        .and_then(|current| current["v"].as_u64())
        .unwrap_or(0);
    let fields = doc
        .as_object_mut()
        .ok_or_else(|| StoreError::Backend("se requiere un objeto".into()))?;
    fields.insert("_id".into(), json!(&id));
    fields.insert(
        "v".into(),
        json!(
            version
                .checked_add(1)
                .ok_or_else(|| StoreError::Backend("version agotada".into()))?
        ),
    );
    documents.insert(id, doc);
    Ok(())
}

#[async_trait]
impl DocStore for MemoryStore {
    async fn get(&self, coll: &str, id: &str) -> Result<Option<Doc>, StoreError> {
        Ok(self
            .docs
            .lock()
            .unwrap()
            .get(coll)
            .and_then(|docs| docs.get(id))
            .cloned())
    }

    async fn find(
        &self,
        coll: &str,
        filter: &[Cond],
        sort: Option<Sort>,
        limit: usize,
    ) -> Result<Vec<Doc>, StoreError> {
        let collections = self.docs.lock().unwrap();
        let Some(docs) = collections.get(coll) else {
            return Ok(Vec::new());
        };
        let mut found: Vec<&Doc> = docs
            .values()
            .filter(|doc| filter.iter().all(|cond| matches(doc, cond)))
            .collect();
        if let Some(sort) = sort {
            found.sort_by(|a, b| {
                let order = compare(&a[sort.field], &b[sort.field]).unwrap_or(Ordering::Equal);
                if sort.desc { order.reverse() } else { order }
            });
        }
        Ok(found.into_iter().take(limit).cloned().collect())
    }

    async fn transact(&self, ops: Vec<Op>) -> Result<(), StoreError> {
        let mut locked = self.docs.lock().unwrap();
        let mut pending = locked.clone();
        for op in ops {
            match op {
                Op::Insert { coll, id, doc } => {
                    let docs = pending.entry(coll.into()).or_default();
                    if docs.contains_key(&id) {
                        return Err(StoreError::Duplicate(coll.into(), id));
                    }
                    save(docs, id, doc)?;
                }
                Op::Put {
                    coll,
                    id,
                    doc,
                    expect,
                } => {
                    let docs = pending.entry(coll.into()).or_default();
                    expect_doc(docs.get(&id), expect, coll, &id)?;
                    save(docs, id, doc)?;
                }
                Op::Delete { coll, id, expect } => {
                    let docs = pending.entry(coll.into()).or_default();
                    expect_doc(docs.get(&id), expect, coll, &id)?;
                    docs.remove(&id);
                }
                Op::Assert { coll, id, expect } => {
                    expect_doc(
                        pending.get(coll).and_then(|docs| docs.get(&id)),
                        expect,
                        coll,
                        &id,
                    )?;
                }
            }
        }
        *locked = pending;
        Ok(())
    }

    async fn incr(
        &self,
        coll: &'static str,
        id: &str,
        by: i64,
        purgar_en: i64,
    ) -> Result<i64, StoreError> {
        let mut locked = self.docs.lock().unwrap();
        let docs = locked.entry(coll.into()).or_default();
        let current = docs.get(id);
        let n = current
            .and_then(|doc| doc["n"].as_i64())
            .unwrap_or(0)
            .checked_add(by)
            .ok_or_else(|| StoreError::Backend("contador agotado".into()))?;
        let expiration = current
            .and_then(|doc| doc["purgar_en"].as_i64())
            .unwrap_or(purgar_en);
        save(docs, id.into(), json!({"n": n, "purgar_en": expiration}))?;
        Ok(n)
    }

    async fn ready(&self) -> Result<bool, StoreError> {
        Ok(!self.down.load(SeqCst))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn transaction_rolls_back_and_checks_version() {
        let db = MemoryStore::default();
        let insert = |id: &str| Op::Insert {
            coll: "docs",
            id: id.into(),
            doc: json!({"name": id}),
        };
        db.transact(vec![insert("first")]).await.unwrap();
        assert!(
            db.transact(vec![insert("second"), insert("first")])
                .await
                .unwrap_err()
                .is_duplicate()
        );
        assert!(db.get("docs", "second").await.unwrap().is_none());
        db.transact(vec![Op::Put {
            coll: "docs",
            id: "first".into(),
            doc: json!({"name": "new"}),
            expect: Expect::Version(1),
        }])
        .await
        .unwrap();
        let doc = db.get("docs", "first").await.unwrap().unwrap();
        assert_eq!(doc["v"], 2);
        let stale = Op::Delete {
            coll: "docs",
            id: "first".into(),
            expect: Expect::Version(1),
        };
        assert!(db.transact(vec![stale]).await.unwrap_err().is_conflict());
    }
}

pub mod conformance;
pub mod fixture;
