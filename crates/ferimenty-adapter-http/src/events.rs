use crate::{HttpState, problem::Problem};
use axum::{
    Json,
    extract::{Path, Query, State, rejection::QueryRejection},
    http::HeaderMap,
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use ferimenty_domain::{EventKind, ProgressEvent, ProjectId};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{convert::Infallible, time::Duration};
use tokio::sync::mpsc;
use tokio_stream::{StreamExt, wrappers::ReceiverStream};

#[derive(Deserialize)]
pub struct Cursor {
    #[serde(default)]
    despues: u64,
}

pub async fn progress(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    query: Result<Query<Cursor>, QueryRejection>,
) -> Result<Json<Value>, Problem> {
    let Query(cursor) = query.map_err(|e| Problem::bad_request(e.body_text()))?;
    let status = s.projects.status(&id).await?;
    let mut percent = None;
    let mut error = None;
    let history = s.events.since(&id, cursor.despues).await?;
    for event in history.iter().rev() {
        match &event.kind {
            EventKind::Progress { percent: value, .. }
                if percent.is_none()
                    && status
                        .job_activo
                        .as_ref()
                        .is_some_and(|j| event.job_id.as_ref() == Some(&j.id)) =>
            {
                percent = Some(*value);
            }
            EventKind::StageFailed { message, .. } if error.is_none() => {
                error = Some(message);
            }
            _ => {}
        }
    }
    Ok(Json(json!({
        "corriendo": status.job_activo.is_some(),
        "eventos": history,
        "error": error,
        "porcentaje": status.job_activo.map(|_| percent.unwrap_or(0.0)),
    })))
}

pub async fn subscribe(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    query: Result<Query<Cursor>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let Query(initial) = query.map_err(|e| Problem::bad_request(e.body_text()))?;
    let mut cursor = initial.despues;
    if let Some(raw) = headers.get("last-event-id") {
        let seq = raw
            .to_str()
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or_else(|| Problem::bad_request("Last-Event-ID debe ser un número"))?;
        cursor = cursor.max(seq);
    }
    s.projects.get(&id).await?;
    // Suscribirse antes de leer lo persistido evita el hueco entre histórico y directo.
    let mut live = s.events.subscribe(&id);
    let history = s.events.since(&id, cursor).await?;
    let (tx, rx) = mpsc::channel(32);
    tokio::spawn(async move {
        for item in history {
            if !send(&tx, &mut cursor, item).await {
                return;
            }
        }
        loop {
            let item = tokio::select! {
                _ = tx.closed() => return,
                item = live.next() => item,
            };
            let Some(item) = item else {
                return;
            };
            if item.seq > cursor.saturating_add(1) {
                // El bus de directo es acotado. Si el consumidor se atrasó, repone desde SQLite.
                let Ok(missed) = s.events.since(&id, cursor).await else {
                    return;
                };
                for event in missed {
                    if !send(&tx, &mut cursor, event).await {
                        return;
                    }
                }
            }
            if !send(&tx, &mut cursor, item).await {
                return;
            }
        }
    });
    Ok((
        [("x-accel-buffering", "no")],
        Sse::new(ReceiverStream::new(rx)).keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(15))
                .text("heartbeat"),
        ),
    )
        .into_response())
}

async fn send(
    tx: &mpsc::Sender<Result<Event, Infallible>>,
    cursor: &mut u64,
    item: ProgressEvent,
) -> bool {
    if item.seq <= *cursor {
        return true;
    }
    // EventKind va serializado dentro del evento, con el nombre de tipo de su contrato Serde.
    let data = json!(item);
    let name = data["type"].as_str().expect("EventKind siempre tiene tipo");
    let event = Event::default()
        .event(name)
        .id(item.seq.to_string())
        .data(data.to_string());
    *cursor = item.seq;
    tx.send(Ok(event)).await.is_ok()
}
