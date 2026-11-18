//! La misma suite de conformidad que `MemoryArtifactStore`, más escritura atómica y concurrente.

use async_trait::async_trait;
use ferimenty_adapter_fs::FsArtifactStore;
use ferimenty_domain::{FerimentyError, ProjectId, RenderFile};
use ferimenty_ports::ArtifactStore;
use std::path::PathBuf;

/// Almacén sobre un directorio temporal que vive tanto como el valor.
struct TempFs {
    _tmp: tempfile::TempDir,
    inner: FsArtifactStore,
}

impl TempFs {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let inner = FsArtifactStore::new(tmp.path());
        Self { _tmp: tmp, inner }
    }
}

#[async_trait]
impl ArtifactStore for TempFs {
    async fn resolve(&self, id: &ProjectId, rel: &str) -> Result<PathBuf, FerimentyError> {
        self.inner.resolve(id, rel).await
    }
    async fn put_bytes(
        &self,
        id: &ProjectId,
        rel: &str,
        b: &[u8],
    ) -> Result<String, FerimentyError> {
        self.inner.put_bytes(id, rel, b).await
    }
    async fn exists(&self, id: &ProjectId, rel: &str) -> bool {
        self.inner.exists(id, rel).await
    }
    async fn remove_project(&self, id: &ProjectId) -> Result<(), FerimentyError> {
        self.inner.remove_project(id).await
    }
    async fn list_renders(&self, id: &ProjectId) -> Result<Vec<RenderFile>, FerimentyError> {
        self.inner.list_renders(id).await
    }
}

ferimenty_testkit::artifact_store_suite!(fs_store, TempFs::new());

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_puts_never_leave_partial_files_or_tmp() {
    let tmp = tempfile::tempdir().unwrap();
    let s = std::sync::Arc::new(FsArtifactStore::new(tmp.path()));
    let id = ProjectId::new("p1");
    let handles: Vec<_> = (0..16u8)
        .map(|i| {
            let (s, id) = (s.clone(), id.clone());
            tokio::spawn(async move {
                s.put_bytes(&id, "audio/a.wav", &vec![i; 64 * 1024])
                    .await
                    .unwrap()
            })
        })
        .collect();
    for h in handles {
        h.await.unwrap();
    }
    let data = std::fs::read(s.resolve(&id, "audio/a.wav").await.unwrap()).unwrap();
    assert_eq!(data.len(), 64 * 1024);
    assert!(
        data.iter().all(|b| *b == data[0]),
        "contenido íntegro de un solo escritor"
    );
    let left: Vec<_> = std::fs::read_dir(tmp.path().join("p1/audio"))
        .unwrap()
        .collect();
    assert_eq!(left.len(), 1, "sin temporales residuales");
}

#[tokio::test]
async fn rejects_backslash_empty_and_bad_ids() {
    let tmp = tempfile::tempdir().unwrap();
    let s = FsArtifactStore::new(tmp.path());
    let id = ProjectId::new("p1");
    for bad in ["", ".", "a\\b", "./"] {
        assert!(
            matches!(
                s.resolve(&id, bad).await,
                Err(FerimentyError::PathDenied(_))
            ),
            "{bad:?}"
        );
    }
    let evil = ProjectId::new("../otro");
    assert!(matches!(
        s.resolve(&evil, "x").await,
        Err(FerimentyError::PathDenied(_))
    ));
}
