//! `SemaphoreGate`: "un modelo pesado a la vez" (docs/14 §2, `gestor_gpu`). `try_acquire` falla con
//! `ResourceBusy` si no hay hueco; el hueco se libera al caer el `GateGuard`.
//!
//! La descarga del LLM (`unload`) la hace el ejecutor de etapas ANTES de soltar el guard (un `Drop`
//! no puede ser `async`), de modo que el siguiente recurso pesado nunca coincide con el modelo vivo.

use crate::tags;
use async_trait::async_trait;
use ferimenty_domain::FerimentyError;
use ferimenty_ports::{GateGuard, ResourceGate};
use std::fs::{File, TryLockError};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::Semaphore;

pub struct SemaphoreGate {
    sem: Arc<Semaphore>,
    active: Arc<Mutex<Vec<String>>>,
    current: Arc<AtomicUsize>,
    peak: Arc<AtomicUsize>,
    slots: usize,
    host_lock: Option<PathBuf>,
}

pub(crate) fn uses_host_turn(tag: &str) -> bool {
    matches!(
        tag,
        tags::LLM | tags::CHROMIUM | tags::TTS | tags::DIFFUSION
    )
}

impl SemaphoreGate {
    /// `slots` = recursos pesados simultáneos permitidos (perfil `resources.heavy_slots`, def. 1).
    pub fn new(slots: usize) -> Self {
        let slots = slots.max(1);
        Self {
            sem: Arc::new(Semaphore::new(slots)),
            active: Arc::default(),
            current: Arc::default(),
            peak: Arc::default(),
            slots,
            host_lock: None,
        }
    }

    pub fn with_host_lock(mut self, path: PathBuf) -> Result<Self, FerimentyError> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| {
                FerimentyError::Internal(format!("turno local {}: {e}", path.display()))
            })?;
        }
        self.host_lock = Some(path);
        Ok(self)
    }

    fn lock_host(&self, tag: &str) -> Result<Option<File>, FerimentyError> {
        let Some(path) = self.host_lock.as_ref().filter(|_| uses_host_turn(tag)) else {
            return Ok(None);
        };
        let report = |e| FerimentyError::Internal(format!("turno local {}: {e}", path.display()));
        let mut options = File::options();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        options.mode(0o600);
        let file = options.open(path).map_err(report)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(TryLockError::WouldBlock) => Err(FerimentyError::ResourceBusy(format!(
                "{tag}: otro proceso Ferimenty tiene el turno local"
            ))),
            Err(TryLockError::Error(error)) => Err(report(error)),
        }
    }

    pub fn slots(&self) -> usize {
        self.slots
    }

    /// Etiquetas que tienen hoy un hueco.
    pub fn active(&self) -> Vec<String> {
        self.active.lock().unwrap().clone()
    }

    /// Máximo de recursos pesados simultáneos observado (para las pruebas).
    pub fn peak(&self) -> usize {
        self.peak.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl ResourceGate for SemaphoreGate {
    fn shares_host_turn(&self) -> bool {
        self.host_lock.is_some()
    }

    async fn try_acquire(&self, tag: &str) -> Result<GateGuard, FerimentyError> {
        let permit = self.sem.clone().try_acquire_owned().map_err(|_| {
            FerimentyError::ResourceBusy(format!(
                "{tag}: recurso pesado ocupado por {}",
                self.active().join(", ")
            ))
        })?;
        let host = self.lock_host(tag)?;
        let now = self.current.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(now, Ordering::SeqCst);
        self.active.lock().unwrap().push(tag.to_string());
        let (active, current, t) = (self.active.clone(), self.current.clone(), tag.to_string());
        Ok(GateGuard::new(tag, move || {
            {
                let mut a = active.lock().unwrap();
                if let Some(i) = a.iter().position(|x| *x == t) {
                    a.remove(i);
                }
            }
            current.fetch_sub(1, Ordering::SeqCst);
            drop(host);
            drop(permit);
        }))
    }
}
