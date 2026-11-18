//! `SemaphoreGate`: "un modelo pesado a la vez" (docs/14 §2, `gestor_gpu`). `try_acquire` falla con
//! `ResourceBusy` si no hay hueco; el hueco se libera al caer el `GateGuard`.
//!
//! La descarga del LLM (`unload`) la hace el ejecutor de etapas ANTES de soltar el guard (un `Drop`
//! no puede ser `async`), de modo que el siguiente recurso pesado nunca coincide con el modelo vivo.

use async_trait::async_trait;
use ferimenty_domain::FerimentyError;
use ferimenty_ports::{GateGuard, ResourceGate};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::Semaphore;

pub struct SemaphoreGate {
    sem: Arc<Semaphore>,
    active: Arc<Mutex<Vec<String>>>,
    current: Arc<AtomicUsize>,
    peak: Arc<AtomicUsize>,
    slots: usize,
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
    async fn try_acquire(&self, tag: &str) -> Result<GateGuard, FerimentyError> {
        let permit = self.sem.clone().try_acquire_owned().map_err(|_| {
            FerimentyError::ResourceBusy(format!(
                "{tag}: recurso pesado ocupado por {}",
                self.active().join(", ")
            ))
        })?;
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
            drop(permit);
        }))
    }
}
