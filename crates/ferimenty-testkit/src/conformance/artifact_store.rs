use crate::sha256_hex;
use ferimenty_domain::{FerimentyError, ProjectId};
use ferimenty_ports::ArtifactStore;
use std::time::Duration;

fn pid() -> ProjectId {
    ProjectId::new("proj-1")
}

pub async fn resolve_rejects_escapes(s: &dyn ArtifactStore) {
    for bad in [
        "../x",
        "/etc/passwd",
        "a/../../x",
        "..",
        "png/../../../etc/passwd",
    ] {
        let e = s.resolve(&pid(), bad).await.unwrap_err();
        assert!(matches!(e, FerimentyError::PathDenied(_)), "{bad}: {e:?}");
        assert!(!s.exists(&pid(), bad).await, "{bad} no debe existir");
    }
    let e = s.put_bytes(&pid(), "../x", b"x").await.unwrap_err();
    assert!(matches!(e, FerimentyError::PathDenied(_)), "{e:?}");
}

pub async fn resolve_creates_parent_dirs(s: &dyn ArtifactStore) {
    let p = s.resolve(&pid(), "png/s01.png").await.unwrap();
    assert!(p.is_absolute() || p.components().count() > 1);
    assert!(p.parent().unwrap().is_dir(), "debe crear las carpetas");
}

pub async fn put_bytes_returns_sha256_and_writes(s: &dyn ArtifactStore) {
    let sha = s.put_bytes(&pid(), "guion/v1.json", b"abc").await.unwrap();
    assert_eq!(
        sha,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(sha, sha256_hex(b"abc"));
    let path = s.resolve(&pid(), "guion/v1.json").await.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"abc");
    // Sobrescritura.
    s.put_bytes(&pid(), "guion/v1.json", b"nuevo")
        .await
        .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"nuevo");
}

pub async fn exists_and_remove_project(s: &dyn ArtifactStore) {
    assert!(!s.exists(&pid(), "audio/a.wav").await);
    s.put_bytes(&pid(), "audio/a.wav", b"1").await.unwrap();
    assert!(s.exists(&pid(), "audio/a.wav").await);
    s.remove_project(&pid()).await.unwrap();
    assert!(!s.exists(&pid(), "audio/a.wav").await);
    // Quitar uno inexistente no falla.
    s.remove_project(&pid()).await.unwrap();
}

pub async fn list_renders_mtime_desc(s: &dyn ArtifactStore) {
    assert!(s.list_renders(&pid()).await.unwrap().is_empty());
    s.put_bytes(&pid(), "renders/video_v1.mp4", b"11")
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(1100)).await;
    s.put_bytes(&pid(), "renders/video_v2.mp4", b"222")
        .await
        .unwrap();
    let r = s.list_renders(&pid()).await.unwrap();
    let names: Vec<&str> = r.iter().map(|f| f.nombre.as_str()).collect();
    assert_eq!(names, ["video_v2.mp4", "video_v1.mp4"]);
    assert_eq!(r[0].bytes, 3);
    assert!(r[0].creado_en >= r[1].creado_en);
}
