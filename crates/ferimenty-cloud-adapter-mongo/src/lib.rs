//! Adaptador MongoDB del puerto [`DocStore`] de Ferimenty Cloud (CLOUD-C1 H-04 y H-11).
//!
//! - Documentos JSON con `_id` de texto y versión `v` gestionada aquí (como `MemoryStore`).
//! - `transact` es una transacción multi-documento (replica set obligatorio) con `majority` y `j`.
//! - `purgar_en` (segundos Unix) se guarda como fecha BSON para el índice TTL y vuelve como número.
//! - Las claves únicas secundarias son documentos `uniq/<clave>` dentro de la misma transacción: no
//!   hay índices únicos de negocio.

mod convert;
mod indexes;

use async_trait::async_trait;
use convert::{from_bson_doc, to_bson_doc, to_bson_value};
use ferimenty_cloud_core::store::{Cmp, Cond, Doc, DocStore, Expect, Op, Sort, StoreError};
use futures::TryStreamExt;
use mongodb::bson::{Bson, DateTime, Document, doc};
use mongodb::error::{ErrorKind, TRANSIENT_TRANSACTION_ERROR, UNKNOWN_TRANSACTION_COMMIT_RESULT};
use mongodb::options::{
    Acknowledgment, ReadConcern, ReturnDocument, TransactionOptions, WriteConcern,
};
use mongodb::{Client, Collection, Database};
use std::time::Duration;

/// Reintentos de una transacción con `TransientTransactionError`.
const MAX_TX_ATTEMPTS: usize = 5;
/// Reintentos del commit cuando su resultado es desconocido.
const MAX_COMMIT_ATTEMPTS: usize = 5;

/// Espera antes del reintento número `attempt` del commit (50, 100, 200 ms...), o `None` si ya se
/// agotaron los intentos.
fn commit_backoff(attempt: usize) -> Option<Duration> {
    (attempt < MAX_COMMIT_ATTEMPTS).then(|| Duration::from_millis(50 << attempt))
}

/// Código de error de clave duplicada de MongoDB.
const DUPLICATE_KEY: i32 = 11000;

/// Almacén Cloud sobre MongoDB.
#[derive(Clone)]
pub struct MongoStore {
    client: Client,
    db: Database,
}

impl std::fmt::Debug for MongoStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Nunca la URI: puede llevar credenciales.
        write!(f, "MongoStore(db={})", self.db.name())
    }
}

fn backend(e: impl std::fmt::Display) -> StoreError {
    StoreError::Backend(format!("mongodb: {e}"))
}

fn is_duplicate_key(e: &mongodb::error::Error) -> bool {
    match e.kind.as_ref() {
        ErrorKind::Write(mongodb::error::WriteFailure::WriteError(w)) => w.code == DUPLICATE_KEY,
        ErrorKind::Command(c) => c.code == DUPLICATE_KEY,
        ErrorKind::InsertMany(m) => m
            .write_errors
            .as_ref()
            .is_some_and(|w| w.iter().any(|x| x.code == DUPLICATE_KEY)),
        _ => false,
    }
}

/// Error interno de una operación dentro de la transacción.
enum OpError {
    Store(StoreError),
    Mongo(mongodb::error::Error),
}

impl From<mongodb::error::Error> for OpError {
    fn from(e: mongodb::error::Error) -> Self {
        Self::Mongo(e)
    }
}

impl MongoStore {
    /// Conecta, comprueba el replica set y crea colecciones e índices (idempotente).
    pub async fn connect(uri: &str, db_name: &str) -> Result<Self, StoreError> {
        let client = Client::with_uri_str(uri).await.map_err(backend)?;
        let store = Self {
            db: client.database(db_name),
            client,
        };
        if !store.ready().await? {
            return Err(StoreError::Backend(
                "mongodb: se requiere un replica set con primario (transacciones)".into(),
            ));
        }
        indexes::ensure(&store.db).await?;
        Ok(store)
    }

    /// Elimina la base completa. Solo para pruebas.
    pub async fn drop_database(&self) -> Result<(), StoreError> {
        self.db.drop().await.map_err(backend)
    }

    fn coll(&self, name: &str) -> Collection<Document> {
        self.db.collection::<Document>(name)
    }

    async fn run_ops(
        &self,
        session: &mut mongodb::ClientSession,
        ops: &[Op],
    ) -> Result<(), OpError> {
        for op in ops {
            match op {
                Op::Insert { coll, id, doc } => {
                    let document = to_bson_doc(id, doc, 1).map_err(OpError::Store)?;
                    match self
                        .coll(coll)
                        .insert_one(document)
                        .session(&mut *session)
                        .await
                    {
                        Ok(_) => {}
                        Err(e) if is_duplicate_key(&e) => {
                            return Err(OpError::Store(StoreError::Duplicate(
                                (*coll).into(),
                                id.clone(),
                            )));
                        }
                        Err(e) => return Err(e.into()),
                    }
                }
                Op::Put {
                    coll,
                    id,
                    doc,
                    expect,
                } => self.put(session, coll, id, doc, *expect).await?,
                Op::Delete { coll, id, expect } => {
                    if matches!(expect, Expect::Absent) {
                        // «Debe no existir»: si existe es un conflicto y NO se borra (igual que
                        // `MemoryStore`); si no existe no hay nada que borrar.
                        let exists = self
                            .coll(coll)
                            .find_one(doc! {"_id": id})
                            .session(&mut *session)
                            .await?
                            .is_some();
                        if exists {
                            return Err(conflict(coll, id));
                        }
                        continue;
                    }
                    let filter = expect_filter(id, *expect);
                    let res = self
                        .coll(coll)
                        .delete_one(filter)
                        .session(&mut *session)
                        .await?;
                    if res.deleted_count == 0 && !matches!(expect, Expect::Any) {
                        return Err(conflict(coll, id));
                    }
                }
                Op::Assert { coll, id, expect } => {
                    let found = self
                        .coll(coll)
                        .find_one(expect_filter(id, *expect))
                        .session(&mut *session)
                        .await?
                        .is_some();
                    let ok = match expect {
                        Expect::Any => true,
                        Expect::Absent => {
                            // `expect_filter(Absent)` busca por `_id`: existe => conflicto.
                            !found
                        }
                        Expect::Version(_) => found,
                    };
                    if !ok {
                        return Err(conflict(coll, id));
                    }
                }
            }
        }
        Ok(())
    }

    async fn put(
        &self,
        session: &mut mongodb::ClientSession,
        coll: &'static str,
        id: &str,
        document: &Doc,
        expect: Expect,
    ) -> Result<(), OpError> {
        if matches!(expect, Expect::Absent) {
            let d = to_bson_doc(id, document, 1).map_err(OpError::Store)?;
            return match self.coll(coll).insert_one(d).session(&mut *session).await {
                Ok(_) => Ok(()),
                Err(e) if is_duplicate_key(&e) => Err(conflict(coll, id)),
                Err(e) => Err(e.into()),
            };
        }
        // Reemplazo total con `v = anterior + 1` en una sola operación (pipeline de actualización).
        let body = to_bson_doc(id, document, 0).map_err(OpError::Store)?;
        let mut literal = body;
        literal.remove("_id");
        literal.remove("v");
        let pipeline = vec![doc! {"$replaceWith": {"$mergeObjects": [
            {"$literal": literal},
            {"_id": id, "v": {"$add": [{"$ifNull": ["$v", 0_i64]}, 1_i64]}},
        ]}}];
        let filter = match expect {
            Expect::Version(v) => doc! {"_id": id, "v": to_i64(v)},
            _ => doc! {"_id": id},
        };
        let upsert = matches!(expect, Expect::Any);
        let res = self
            .coll(coll)
            .update_one(filter, pipeline)
            .upsert(upsert)
            .session(&mut *session)
            .await?;
        if res.matched_count == 0 && res.upserted_id.is_none() {
            return Err(conflict(coll, id));
        }
        Ok(())
    }

    async fn transact_once(&self, ops: &[Op]) -> Result<(), OpError> {
        let mut session = self.client.start_session().await?;
        let options = TransactionOptions::builder()
            .read_concern(ReadConcern::majority())
            .write_concern(
                WriteConcern::builder()
                    .w(Acknowledgment::Majority)
                    .journal(true)
                    .build(),
            )
            .build();
        session.start_transaction().with_options(options).await?;
        if let Err(e) = self.run_ops(&mut session, ops).await {
            let _ = session.abort_transaction().await;
            return Err(e);
        }
        let mut attempt = 0;
        loop {
            match session.commit_transaction().await {
                Ok(()) => return Ok(()),
                Err(e) if e.contains_label(UNKNOWN_TRANSACTION_COMMIT_RESULT) => {
                    // Es seguro reintentar el commit, pero con tope y espera creciente.
                    let Some(wait) = commit_backoff(attempt) else {
                        return Err(e.into());
                    };
                    tokio::time::sleep(wait).await;
                    attempt += 1;
                }
                Err(e) => return Err(e.into()),
            }
        }
    }
}

fn to_i64(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

fn conflict(coll: &str, id: &str) -> OpError {
    OpError::Store(StoreError::Conflict(coll.into(), id.into()))
}

fn expect_filter(id: &str, expect: Expect) -> Document {
    match expect {
        Expect::Version(v) => doc! {"_id": id, "v": to_i64(v)},
        _ => doc! {"_id": id},
    }
}

fn cond_filter(conds: &[Cond]) -> Result<Document, StoreError> {
    let mut filter = Document::new();
    for c in conds {
        let value = if c.field == "purgar_en" {
            match c.value.as_i64() {
                Some(s) => Bson::DateTime(DateTime::from_millis(s.saturating_mul(1000))),
                None => to_bson_value(&c.value)?,
            }
        } else {
            to_bson_value(&c.value)?
        };
        let clause = match c.cmp {
            Cmp::Eq => value,
            Cmp::Ne => Bson::Document(doc! {"$ne": value}),
            Cmp::Lt => Bson::Document(doc! {"$lt": value}),
            Cmp::Lte => Bson::Document(doc! {"$lte": value}),
            Cmp::Gt => Bson::Document(doc! {"$gt": value}),
            Cmp::Gte => Bson::Document(doc! {"$gte": value}),
        };
        // Varias condiciones sobre el mismo campo se combinan con `$and`.
        match filter.get_mut(c.field) {
            None => {
                filter.insert(c.field, clause);
            }
            Some(_) => {
                let all = filter
                    .get_array_mut("$and")
                    .map(|a| {
                        a.push(Bson::Document(doc! {c.field: clause.clone()}));
                    })
                    .is_ok();
                if !all {
                    filter.insert("$and", vec![Bson::Document(doc! {c.field: clause})]);
                }
            }
        }
    }
    Ok(filter)
}

#[async_trait]
impl DocStore for MongoStore {
    async fn get(&self, coll: &str, id: &str) -> Result<Option<Doc>, StoreError> {
        self.coll(coll)
            .find_one(doc! {"_id": id})
            .await
            .map_err(backend)?
            .map(from_bson_doc)
            .transpose()
    }

    async fn find(
        &self,
        coll: &str,
        filter: &[Cond],
        sort: Option<Sort>,
        limit: usize,
    ) -> Result<Vec<Doc>, StoreError> {
        if limit == 0 {
            // En MongoDB `limit(0)` significa «sin límite»; el contrato del puerto es «cero filas».
            return Ok(Vec::new());
        }
        let collection = self.coll(coll);
        let mut action = collection.find(cond_filter(filter)?);
        if let Some(s) = sort {
            let dir = if s.desc { -1 } else { 1 };
            action = action.sort(doc! {s.field: dir, "_id": 1});
        }
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let cursor = action.limit(limit).await.map_err(backend)?;
        let docs: Vec<Document> = cursor.try_collect().await.map_err(backend)?;
        docs.into_iter().map(from_bson_doc).collect()
    }

    async fn transact(&self, ops: Vec<Op>) -> Result<(), StoreError> {
        let mut last = None;
        for _ in 0..MAX_TX_ATTEMPTS {
            match self.transact_once(&ops).await {
                Ok(()) => return Ok(()),
                Err(OpError::Store(e)) => return Err(e),
                Err(OpError::Mongo(e)) if e.contains_label(TRANSIENT_TRANSACTION_ERROR) => {
                    last = Some(e);
                }
                Err(OpError::Mongo(e)) => return Err(backend(e)),
            }
        }
        Err(backend(last.map_or_else(
            || "transacción agotó los reintentos".into(),
            |e| e.to_string(),
        )))
    }

    async fn incr(
        &self,
        coll: &'static str,
        id: &str,
        by: i64,
        purgar_en: i64,
    ) -> Result<i64, StoreError> {
        let expiry = Bson::DateTime(DateTime::from_millis(purgar_en.saturating_mul(1000)));
        let pipeline = vec![doc! {"$set": {
            "n": {"$add": [{"$ifNull": ["$n", 0_i64]}, by]},
            "purgar_en": {"$ifNull": ["$purgar_en", expiry]},
            "v": {"$add": [{"$ifNull": ["$v", 0_i64]}, 1_i64]},
        }}];
        let updated = self
            .coll(coll)
            .find_one_and_update(doc! {"_id": id}, pipeline)
            .upsert(true)
            .return_document(ReturnDocument::After)
            .await
            .map_err(backend)?
            .ok_or_else(|| StoreError::Backend("mongodb: incr sin documento".into()))?;
        match updated.get("n") {
            Some(Bson::Int64(n)) => Ok(*n),
            Some(Bson::Int32(n)) => Ok(i64::from(*n)),
            _ => Err(StoreError::Backend("mongodb: contador ilegible".into())),
        }
    }

    async fn ready(&self) -> Result<bool, StoreError> {
        // Cualquier fallo se reporta como "no listo" (el servicio responde 503).
        let Ok(hello) = self
            .client
            .database("admin")
            .run_command(doc! {"hello": 1})
            .await
        else {
            return Ok(false);
        };
        let primary = hello.get_bool("isWritablePrimary").unwrap_or(false);
        let replica_set = hello.get_str("setName").is_ok();
        Ok(primary && replica_set)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_retries_are_bounded_with_growing_waits() {
        let waits: Vec<_> = (0..MAX_COMMIT_ATTEMPTS).map(commit_backoff).collect();
        assert!(waits.iter().all(Option::is_some));
        let ms: Vec<u128> = waits.iter().map(|w| w.unwrap().as_millis()).collect();
        assert_eq!(ms, [50, 100, 200, 400, 800]);
        assert_eq!(
            commit_backoff(MAX_COMMIT_ATTEMPTS),
            None,
            "al agotarse no hay más espera"
        );
    }
}
