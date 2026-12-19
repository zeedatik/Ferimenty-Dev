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

/// ENT-3: rutas y ids hostiles. Lo que escapa del directorio del proyecto se niega; lo que solo
/// "parece" traversal (`%2e%2e%2f` no se decodifica nunca) es un nombre de archivo corriente
/// que queda dentro de la carpeta del proyecto.
#[tokio::test]
async fn hostile_paths_and_ids_never_leave_the_project_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let s = FsArtifactStore::new(tmp.path());
    let id = ProjectId::new("p1");
    for rel in [
        "../../etc/passwd",
        "a/../../b",
        "/etc/passwd",
        "..\\..\\x",
        "a\0b",
        "",
        ".",
        "./",
        "C:\\Windows\\win.ini",
    ] {
        let e = s.resolve(&id, rel).await.unwrap_err();
        assert!(matches!(e, FerimentyError::PathDenied(_)), "{rel:?}: {e}");
    }
    for rel in [
        "%2e%2e%2f",
        "..%2f..%2fetc",
        "a b/$(touch x).wav",
        "file:///etc/passwd",
        "\u{202E}x.png",
    ] {
        let p = s.resolve(&id, rel).await.unwrap();
        assert!(p.starts_with(tmp.path().join("p1")), "{rel:?} -> {p:?}");
    }
    for id in ["../x", "a/b", "..", "x\0", "a\\b", ""] {
        let e = s.resolve(&ProjectId::new(id), "a.png").await.unwrap_err();
        assert!(matches!(e, FerimentyError::PathDenied(_)), "{id:?}");
        assert!(
            s.remove_project(&ProjectId::new(id)).await.is_err(),
            "{id:?}"
        );
    }
    // Un id como `p1` no puede salir de la raíz aunque se borre.
    s.put_bytes(&id, "a.png", b"x").await.unwrap();
    s.remove_project(&id).await.unwrap();
    assert!(tmp.path().exists());
}

#[cfg(unix)]
#[tokio::test]
async fn hostile_links_are_rejected_before_access_or_directory_creation() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let store = FsArtifactStore::new(tmp.path());
    let id = ProjectId::new("p1");
    let project = tmp.path().join("p1");
    let original = outside.path().join("clip");
    std::fs::write(&original, b"original").unwrap();
    std::fs::create_dir(&project).unwrap();
    symlink(outside.path(), project.join("renders")).unwrap();
    symlink(&original, project.join("clip")).unwrap();
    for rel in ["renders/clip", "clip", "renders/new/clip"] {
        assert!(matches!(
            store.resolve(&id, rel).await,
            Err(FerimentyError::PathDenied(_))
        ));
        assert!(!store.exists(&id, rel).await);
        assert!(store.put_bytes(&id, rel, b"new").await.is_err());
        assert!(store.remove_file(&id, rel).await.is_err());
    }
    assert!(store.list_renders(&id).await.is_err());
    assert!(!outside.path().join("new").exists());
    symlink(outside.path(), tmp.path().join("p2")).unwrap();
    let linked = ProjectId::new("p2");
    assert!(store.resolve(&linked, "clip").await.is_err());
    assert!(store.remove_project(&linked).await.is_err());
    assert_eq!(std::fs::read(original).unwrap(), b"original");
}
