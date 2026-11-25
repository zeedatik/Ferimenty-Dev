use ferimenty_cloud_testkit::{MemoryStore, conformance};

#[tokio::test]
async fn memory_store_passes_the_docstore_conformance_suite() {
    conformance::run(&MemoryStore::default()).await;
}
