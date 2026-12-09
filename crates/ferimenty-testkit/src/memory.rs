//! Repositorios en memoria (y archivos en un directorio temporal) para pruebas y perfil fake.

use crate::{FixedClock, sha256_hex};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use ferimenty_domain::{
    Clock, FerimentyError, Job, JobId, JobStatus, NewEvent, ProgressEvent, Project, ProjectId,
    ProjectSummary, RenderFile,
};
use ferimenty_ports::{ArtifactStore, EventStore, JobRepository, ProjectRepository};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct State {
    projects: HashMap<ProjectId, Project>,
    jobs: HashMap<JobId, Job>,
    events: HashMap<ProjectId, Vec<ProgressEvent>>,
}

/// Implementa `ProjectRepository`, `JobRepository` y `EventStore`.
pub struct MemoryRepository {
    state: Mutex<State>,
    clock: Arc<dyn Clock>,
}

impl MemoryRepository {
    pub fn new() -> Self {
        Self::with_clock(Arc::new(FixedClock::default()))
    }
    pub fn with_clock(clock: Arc<dyn Clock>) -> Self {
        Self {
            state: Mutex::new(State::default()),
            clock,
        }
    }
}

impl Default for MemoryRepository {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ProjectRepository for MemoryRepository {
    async fn create(&self, p: &Project) -> Result<(), FerimentyError> {
        let mut s = self.state.lock().unwrap();
        if let Some(old) = s.projects.get(&p.id) {
            return Err(FerimentyError::Conflict {
                expected: 0,
                actual: old.version,
            });
        }
        s.projects.insert(p.id.clone(), p.clone());
        Ok(())
    }

    async fn get(&self, id: &ProjectId) -> Result<Project, FerimentyError> {
        let s = self.state.lock().unwrap();
        s.projects
            .get(id)
            .cloned()
            .ok_or_else(|| FerimentyError::NotFound(id.to_string()))
    }

    async fn list(&self) -> Result<Vec<ProjectSummary>, FerimentyError> {
        let s = self.state.lock().unwrap();
        let mut v: Vec<ProjectSummary> = s
            .projects
            .values()
            .map(|p| ProjectSummary {
                id: p.id.clone(),
                nombre: p.nombre.clone(),
                estado: p.estado,
                actualizado_en: p.actualizado_en,
            })
            .collect();
        v.sort_by(|a, b| {
            b.actualizado_en
                .cmp(&a.actualizado_en)
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(v)
    }

    async fn save(&self, p: &Project, expected_version: u64) -> Result<u64, FerimentyError> {
        let mut s = self.state.lock().unwrap();
        let cur = s
            .projects
            .get_mut(&p.id)
            .ok_or_else(|| FerimentyError::NotFound(p.id.to_string()))?;
        if cur.version != expected_version {
            return Err(FerimentyError::Conflict {
                expected: expected_version,
                actual: cur.version,
            });
        }
        let mut next = p.clone();
        next.version = expected_version + 1;
        *cur = next;
        Ok(expected_version + 1)
    }

    async fn delete(&self, id: &ProjectId) -> Result<(), FerimentyError> {
        let mut s = self.state.lock().unwrap();
        s.projects
            .remove(id)
            .ok_or_else(|| FerimentyError::NotFound(id.to_string()))?;
        s.jobs.retain(|_, j| &j.project_id != id);
        s.events.remove(id);
        Ok(())
    }
}

#[async_trait]
impl JobRepository for MemoryRepository {
    async fn upsert(&self, j: &Job) -> Result<(), FerimentyError> {
        self.state
            .lock()
            .unwrap()
            .jobs
            .insert(j.id.clone(), j.clone());
        Ok(())
    }

    async fn get(&self, id: &JobId) -> Result<Job, FerimentyError> {
        self.state
            .lock()
            .unwrap()
            .jobs
            .get(id)
            .cloned()
            .ok_or_else(|| FerimentyError::NotFound(id.to_string()))
    }

    /// Más recientes primero (`creado_en` desc).
    async fn list_by_project(
        &self,
        id: &ProjectId,
        limit: u32,
    ) -> Result<Vec<Job>, FerimentyError> {
        let s = self.state.lock().unwrap();
        let mut v: Vec<Job> = s
            .jobs
            .values()
            .filter(|j| &j.project_id == id)
            .cloned()
            .collect();
        v.sort_by(|a, b| b.creado_en.cmp(&a.creado_en).then_with(|| a.id.cmp(&b.id)));
        v.truncate(limit as usize);
        Ok(v)
    }

    /// `Running` y `Queued` pasan a `Interrupted`.
    async fn mark_interrupted_on_boot(&self) -> Result<u32, FerimentyError> {
        let now = self.clock.now();
        let mut s = self.state.lock().unwrap();
        let mut n = 0;
        for j in s.jobs.values_mut() {
            if matches!(j.status, JobStatus::Running | JobStatus::Queued) {
                j.status = JobStatus::Interrupted;
                j.terminado_en = Some(now);
                n += 1;
            }
        }
        Ok(n)
    }
}

#[async_trait]
impl EventStore for MemoryRepository {
    async fn append(&self, e: NewEvent) -> Result<u64, FerimentyError> {
        let ts = self.clock.now();
        let mut s = self.state.lock().unwrap();
        let list = s.events.entry(e.project_id.clone()).or_default();
        let seq = list.last().map_or(0, |x| x.seq) + 1;
        list.push(ProgressEvent {
            seq,
            project_id: e.project_id,
            ts,
            job_id: e.job_id,
            kind: e.kind,
        });
        Ok(seq)
    }

    async fn since(
        &self,
        id: &ProjectId,
        after_seq: u64,
        limit: u32,
    ) -> Result<Vec<ProgressEvent>, FerimentyError> {
        let s = self.state.lock().unwrap();
        Ok(s.events
            .get(id)
            .map(|v| {
                v.iter()
                    .filter(|e| e.seq > after_seq)
                    .take(limit as usize)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default())
    }

    async fn last_seq(&self, id: &ProjectId) -> u64 {
        let s = self.state.lock().unwrap();
        s.events.get(id).and_then(|v| v.last()).map_or(0, |e| e.seq)
    }
}

/// Almacén de archivos real sobre un directorio temporal (los fakes escriben archivos de verdad).
pub struct MemoryArtifactStore {
    root: PathBuf,
    _tmp: Option<tempfile::TempDir>,
}

impl MemoryArtifactStore {
    pub fn new() -> Self {
        let tmp = tempfile::tempdir().expect("tempdir");
        Self {
            root: tmp.path().to_path_buf(),
            _tmp: Some(tmp),
        }
    }
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn check_id(id: &ProjectId) -> Result<(), FerimentyError> {
        let s = id.as_str();
        if s.is_empty() || s == "." || s.contains(['/', '\\', '\0']) || s.contains("..") {
            return Err(FerimentyError::PathDenied(format!("id de proyecto: {s}")));
        }
        Ok(())
    }

    fn target(&self, id: &ProjectId, rel: &str) -> Result<PathBuf, FerimentyError> {
        Self::check_id(id)?;
        let deny = || FerimentyError::PathDenied(rel.to_string());
        if rel.is_empty() || rel.contains(['\0', '\\']) {
            return Err(deny());
        }
        let p = Path::new(rel);
        if p.is_absolute() {
            return Err(deny());
        }
        for c in p.components() {
            match c {
                Component::Normal(_) | Component::CurDir => {}
                _ => return Err(deny()),
            }
        }
        Ok(self.root.join(id.as_str()).join(p))
    }
}

impl Default for MemoryArtifactStore {
    fn default() -> Self {
        Self::new()
    }
}

fn io_err(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(e.to_string())
}

#[async_trait]
impl ArtifactStore for MemoryArtifactStore {
    async fn resolve(&self, id: &ProjectId, rel: &str) -> Result<PathBuf, FerimentyError> {
        let t = self.target(id, rel)?;
        if let Some(parent) = t.parent() {
            std::fs::create_dir_all(parent).map_err(io_err)?;
        }
        Ok(t)
    }

    async fn put_bytes(
        &self,
        id: &ProjectId,
        rel: &str,
        bytes: &[u8],
    ) -> Result<String, FerimentyError> {
        let t = self.resolve(id, rel).await?;
        let mut tmp = t.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        std::fs::write(&tmp, bytes).map_err(io_err)?;
        std::fs::rename(&tmp, &t).map_err(io_err)?;
        Ok(sha256_hex(bytes))
    }

    async fn exists(&self, id: &ProjectId, rel: &str) -> bool {
        self.target(id, rel).map(|p| p.exists()).unwrap_or(false)
    }

    async fn remove_file(&self, id: &ProjectId, rel: &str) -> Result<(), FerimentyError> {
        let t = self.target(id, rel)?;
        match std::fs::remove_file(t) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(io_err(e)),
        }
    }

    async fn remove_project(&self, id: &ProjectId) -> Result<(), FerimentyError> {
        Self::check_id(id)?;
        let dir = self.root.join(id.as_str());
        if dir.exists() {
            std::fs::remove_dir_all(dir).map_err(io_err)?;
        }
        Ok(())
    }

    async fn list_renders(&self, id: &ProjectId) -> Result<Vec<RenderFile>, FerimentyError> {
        Self::check_id(id)?;
        let dir = self.root.join(id.as_str()).join("renders");
        let Ok(rd) = std::fs::read_dir(dir) else {
            return Ok(Vec::new());
        };
        let mut v = Vec::new();
        for entry in rd.flatten() {
            let md = entry.metadata().map_err(io_err)?;
            if !md.is_file() {
                continue;
            }
            let nombre = entry.file_name().to_string_lossy().into_owned();
            let creado_en: DateTime<Utc> = md.modified().map_err(io_err)?.into();
            v.push(RenderFile {
                url: format!("/media/proyectos/{id}/renders/{nombre}"),
                nombre,
                bytes: md.len(),
                creado_en,
            });
        }
        v.sort_by(|a, b| {
            b.creado_en
                .cmp(&a.creado_en)
                .then_with(|| a.nombre.cmp(&b.nombre))
        });
        Ok(v)
    }
}
