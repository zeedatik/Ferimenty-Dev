//! Colecciones e índices que exige el contrato (`store::COLLECTIONS`, `SECONDARY_INDEXES`, TTL).

use crate::backend;
use ferimenty_cloud_core::store::{COLLECTIONS, SECONDARY_INDEXES, StoreError};
use mongodb::bson::{Document, doc};
use mongodb::options::IndexOptions;
use mongodb::{Database, IndexModel};
use std::time::Duration;

pub(crate) async fn ensure(db: &Database) -> Result<(), StoreError> {
    let existing = db.list_collection_names().await.map_err(backend)?;
    for name in COLLECTIONS {
        if !existing.iter().any(|e| e == name) {
            // Una carrera con otro proceso que cree la colección es inocua.
            let _ = db.create_collection(*name).await;
        }
        let ttl = IndexModel::builder()
            .keys(doc! {"purgar_en": 1})
            .options(
                IndexOptions::builder()
                    .name("purgar_en".to_string())
                    .expire_after(Duration::from_secs(0))
                    .build(),
            )
            .build();
        db.collection::<Document>(name)
            .create_index(ttl)
            .await
            .map_err(backend)?;
    }
    for (coll, fields) in SECONDARY_INDEXES {
        let mut keys = Document::new();
        for f in *fields {
            keys.insert(*f, 1);
        }
        let model = IndexModel::builder()
            .keys(keys)
            .options(IndexOptions::builder().name(fields.join("_")).build())
            .build();
        db.collection::<Document>(coll)
            .create_index(model)
            .await
            .map_err(backend)?;
    }
    Ok(())
}
