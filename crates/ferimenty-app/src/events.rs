//! `EventBus`: persiste cada evento en el `EventStore` (que asigna el `seq`) y lo difunde a los
//! suscriptores en el mismo orden. Implementa `EventQuery` (polling + SSE).

use async_trait::async_trait;
use ferimenty_domain::{
    Clock, EventKind, FerimentyError, JobId, NewEvent, ProgressEvent, ProjectId,
};
use ferimenty_ports::{EventQuery, EventStore};
use futures::StreamExt;
use futures::stream::BoxStream;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

const CHANNEL_CAP: usize = 1024;
const PAGE: u32 = 500;

pub struct EventBus {
    store: Arc<dyn EventStore>,
    clock: Arc<dyn Clock>,
    chans: Mutex<HashMap<ProjectId, broadcast::Sender<ProgressEvent>>>,
    /// Serializa `append` + `send` para que el orden difundido sea el orden de `seq`.
    order: tokio::sync::Mutex<()>,
}

impl EventBus {
    pub fn new(store: Arc<dyn EventStore>, clock: Arc<dyn Clock>) -> Self {
        Self {
            store,
            clock,
            chans: Mutex::new(HashMap::new()),
            order: tokio::sync::Mutex::new(()),
        }
    }

    fn sender(&self, id: &ProjectId) -> broadcast::Sender<ProgressEvent> {
        self.chans
            .lock()
            .unwrap()
            .entry(id.clone())
            .or_insert_with(|| broadcast::channel(CHANNEL_CAP).0)
            .clone()
    }

    /// Persiste y difunde. Un fallo del almacén se registra y NO tumba la etapa.
    pub async fn emit(
        &self,
        project: &ProjectId,
        job: Option<&JobId>,
        kind: EventKind,
    ) -> Option<u64> {
        let _g = self.order.lock().await;
        let ne = NewEvent {
            project_id: project.clone(),
            job_id: job.cloned(),
            kind: kind.clone(),
        };
        match self.store.append(ne).await {
            Ok(seq) => {
                let ev = ProgressEvent {
                    seq,
                    project_id: project.clone(),
                    ts: self.clock.now(),
                    job_id: job.cloned(),
                    kind,
                };
                let _ = self.sender(project).send(ev);
                Some(seq)
            }
            Err(e) => {
                tracing::warn!(project = %project, error = %e, "no se pudo persistir un evento");
                None
            }
        }
    }

    pub async fn since(
        &self,
        id: &ProjectId,
        after_seq: u64,
    ) -> Result<Vec<ProgressEvent>, FerimentyError> {
        let mut out = Vec::new();
        let mut cursor = after_seq;
        loop {
            let page = self.store.since(id, cursor, PAGE).await?;
            let n = page.len();
            if let Some(last) = page.last() {
                cursor = last.seq;
            }
            out.extend(page);
            if (n as u32) < PAGE {
                return Ok(out);
            }
        }
    }

    /// Eventos nuevos desde la suscripción (el cliente pide antes `since` para el histórico).
    pub fn subscribe(&self, id: &ProjectId) -> BoxStream<'static, ProgressEvent> {
        let rx = self.sender(id).subscribe();
        futures::stream::unfold(rx, |mut rx| async move {
            loop {
                match rx.recv().await {
                    Ok(e) => return Some((e, rx)),
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => return None,
                }
            }
        })
        .boxed()
    }
}

#[async_trait]
impl EventQuery for EventBus {
    async fn since(
        &self,
        id: &ProjectId,
        after_seq: u64,
    ) -> Result<Vec<ProgressEvent>, FerimentyError> {
        EventBus::since(self, id, after_seq).await
    }

    fn subscribe(&self, id: &ProjectId) -> BoxStream<'static, ProgressEvent> {
        EventBus::subscribe(self, id)
    }
}

#[async_trait]
impl EventQuery for crate::App {
    async fn since(
        &self,
        id: &ProjectId,
        after_seq: u64,
    ) -> Result<Vec<ProgressEvent>, FerimentyError> {
        self.inner.bus.since(id, after_seq).await
    }

    fn subscribe(&self, id: &ProjectId) -> BoxStream<'static, ProgressEvent> {
        self.inner.bus.subscribe(id)
    }
}
