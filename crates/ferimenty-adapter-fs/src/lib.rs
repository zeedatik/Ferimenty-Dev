//! Adaptador de archivos: `ArtifactStore` sobre `<raíz>/<project_id>/<ruta relativa>` (docs/14 §3.5).
//!
//! Layout por proyecto: `guion/ audio/ escenas/ png/ renders/ export/`. Las escrituras son atómicas
//! (archivo temporal en la misma carpeta + `fsync` + `rename`) y las rutas relativas que se salen del
//! proyecto (`..`, absolutas, prefijos, `\`) se rechazan con `PathDenied`.

use async_trait::async_trait;
use ferimenty_domain::{FerimentyError, ProjectId, RenderFile};
use ferimenty_ports::ArtifactStore;
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct FsArtifactStore {
    root: PathBuf,
}

fn io_err(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(format!("fs: {e}"))
}

impl FsArtifactStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn project_dir(&self, id: &ProjectId) -> Result<PathBuf, FerimentyError> {
        let s = id.as_str();
        if !matches!(Path::new(s).components().next(), Some(Component::Normal(_)))
            || s.contains(['/', '\\', '\0'])
            || s.contains("..")
        {
            return Err(FerimentyError::PathDenied(format!("id de proyecto: {s}")));
        }
        Ok(self.root.join(s))
    }

    /// La raíz configurada es de confianza. Comprobar antes de crear carpetas o usar la ruta.
    /// La ruta devuelta por el puerto no protege de sustituciones posteriores por otro proceso.
    async fn checked(&self, path: PathBuf) -> Result<PathBuf, FerimentyError> {
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || {
            let denied = || FerimentyError::PathDenied("ruta indirecta del proyecto".into());
            let mut current = root.clone();
            for part in path.strip_prefix(&root).map_err(|_| denied())? {
                current.push(part);
                match std::fs::symlink_metadata(&current) {
                    Ok(meta) => {
                        if meta.is_symlink() {
                            return Err(denied());
                        }
                        #[cfg(windows)]
                        {
                            use std::os::windows::fs::MetadataExt;
                            const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
                            if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                                return Err(denied());
                            }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                    Err(e) => return Err(io_err(e)),
                }
            }
            Ok(path)
        })
        .await
        .map_err(|e| FerimentyError::Internal(format!("fs: {e}")))?
    }

    /// Ruta absoluta validada (sin tocar el disco).
    fn target(&self, id: &ProjectId, rel: &str) -> Result<PathBuf, FerimentyError> {
        let dir = self.project_dir(id)?;
        let deny = || FerimentyError::PathDenied(rel.to_string());
        if rel.is_empty() || rel.contains(['\0', '\\']) {
            return Err(deny());
        }
        let p = Path::new(rel);
        if p.is_absolute() {
            return Err(deny());
        }
        let mut out = dir;
        let mut any = false;
        for c in p.components() {
            match c {
                Component::Normal(n) => {
                    out.push(n);
                    any = true;
                }
                Component::CurDir => {}
                _ => return Err(deny()),
            }
        }
        if !any {
            return Err(deny());
        }
        Ok(out)
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[async_trait]
impl ArtifactStore for FsArtifactStore {
    async fn resolve(&self, id: &ProjectId, rel: &str) -> Result<PathBuf, FerimentyError> {
        let t = self.checked(self.target(id, rel)?).await?;
        if let Some(parent) = t.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(io_err)?;
        }
        Ok(t)
    }

    async fn put_bytes(
        &self,
        id: &ProjectId,
        rel: &str,
        bytes: &[u8],
    ) -> Result<String, FerimentyError> {
        use tokio::io::AsyncWriteExt;
        let t = self.resolve(id, rel).await?;
        let name = t.file_name().unwrap_or_default().to_string_lossy();
        let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = t.with_file_name(format!(".{name}.{}.{n}.tmp", std::process::id()));
        let mut f = tokio::fs::File::create_new(&tmp).await.map_err(io_err)?;
        let res = async {
            f.write_all(bytes).await?;
            f.sync_all().await?;
            drop(f);
            tokio::fs::rename(&tmp, &t).await
        }
        .await;
        if let Err(e) = res {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(io_err(e));
        }
        Ok(sha256_hex(bytes))
    }

    async fn exists(&self, id: &ProjectId, rel: &str) -> bool {
        let Ok(path) = self.target(id, rel) else {
            return false;
        };
        let Ok(path) = self.checked(path).await else {
            return false;
        };
        tokio::fs::try_exists(path).await.unwrap_or(false)
    }

    async fn remove_file(&self, id: &ProjectId, rel: &str) -> Result<(), FerimentyError> {
        let t = self.checked(self.target(id, rel)?).await?;
        match tokio::fs::remove_file(t).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(io_err(e)),
        }
    }

    async fn remove_project(&self, id: &ProjectId) -> Result<(), FerimentyError> {
        let dir = self.checked(self.project_dir(id)?).await?;
        match tokio::fs::remove_dir_all(dir).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(io_err(e)),
        }
    }

    async fn list_renders(&self, id: &ProjectId) -> Result<Vec<RenderFile>, FerimentyError> {
        let dir = self.checked(self.project_dir(id)?.join("renders")).await?;
        let mut rd = match tokio::fs::read_dir(dir).await {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io_err(e)),
        };
        let mut v = Vec::new();
        while let Some(entry) = rd.next_entry().await.map_err(io_err)? {
            let md = entry.metadata().await.map_err(io_err)?;
            let nombre = entry.file_name().to_string_lossy().into_owned();
            if !md.is_file() || nombre.ends_with(".tmp") {
                continue;
            }
            v.push(RenderFile {
                url: format!("/media/proyectos/{id}/renders/{nombre}"),
                nombre,
                bytes: md.len(),
                creado_en: md.modified().map_err(io_err)?.into(),
            });
        }
        v.sort_by(|a, b| {
            b.creado_en
                .cmp(&a.creado_en)
                .then_with(|| b.nombre.cmp(&a.nombre))
        });
        Ok(v)
    }
}
