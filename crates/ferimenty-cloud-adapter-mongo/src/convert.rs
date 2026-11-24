//! Conversión JSON ⇄ BSON. `purgar_en` (segundos) se guarda como fecha para el TTL.

use ferimenty_cloud_core::store::{Doc, StoreError};
use mongodb::bson::{self, Bson, DateTime, Document};
use serde_json::Value;

const EXPIRY: &str = "purgar_en";

fn err(e: impl std::fmt::Display) -> StoreError {
    StoreError::Backend(format!("conversión BSON: {e}"))
}

pub(crate) fn to_bson_value(v: &Value) -> Result<Bson, StoreError> {
    bson::to_bson(v).map_err(err)
}

/// Documento JSON → BSON con `_id` y `v` fijados por el almacén (`v = 0` los deja al pipeline).
pub(crate) fn to_bson_doc(id: &str, doc: &Doc, version: i64) -> Result<Document, StoreError> {
    let mut out = bson::to_document(doc).map_err(err)?;
    out.insert("_id", id);
    out.insert("v", version);
    if let Some(Bson::Int32(_) | Bson::Int64(_)) = out.get(EXPIRY) {
        let secs = match out.get(EXPIRY) {
            Some(Bson::Int32(n)) => i64::from(*n),
            Some(Bson::Int64(n)) => *n,
            _ => 0,
        };
        out.insert(
            EXPIRY,
            Bson::DateTime(DateTime::from_millis(secs.saturating_mul(1000))),
        );
    }
    Ok(out)
}

/// BSON → JSON: `purgar_en` vuelve como segundos Unix.
pub(crate) fn from_bson_doc(mut doc: Document) -> Result<Doc, StoreError> {
    if let Some(Bson::DateTime(dt)) = doc.get(EXPIRY) {
        let secs = dt.timestamp_millis().div_euclid(1000);
        doc.insert(EXPIRY, secs);
    }
    bson::from_document::<Value>(doc).map_err(err)
}
