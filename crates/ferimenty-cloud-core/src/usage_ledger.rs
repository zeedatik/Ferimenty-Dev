//! Asientos de uso consumidos por la fusión de una instalación con una cuenta.

use crate::error::ApiError;
use crate::records::{LedgerRow, TicketRec};
use crate::service::Cloud;
use crate::store::{self, Cond, Op, Sort};
use ferimenty_licensing::quota::LedgerEvent;

impl Cloud {
    pub(crate) async fn load_ledger(
        &self,
        kind: &str,
        id: &str,
    ) -> Result<Vec<LedgerEvent>, ApiError> {
        let mut events = Vec::new();
        let mut previous = 0;
        loop {
            let rows = store::find::<LedgerRow>(
                self.store.as_ref(),
                &[
                    Cond::eq("sujeto_tipo", kind),
                    Cond::eq("sujeto_id", id),
                    Cond::gt("idx", previous),
                ],
                Some(Sort {
                    field: "idx",
                    desc: false,
                }),
                500,
            )
            .await?;
            if rows.is_empty() {
                return Ok(events);
            }
            for row in rows {
                previous = row.idx;
                events
                    .push(serde_json::from_value(row.evento).map_err(|_| ApiError::unavailable())?);
            }
        }
    }

    pub(crate) async fn next_ledger_index(&self, kind: &str, id: &str) -> Result<u64, ApiError> {
        let row = store::find::<LedgerRow>(
            self.store.as_ref(),
            &[Cond::eq("sujeto_tipo", kind), Cond::eq("sujeto_id", id)],
            Some(Sort {
                field: "idx",
                desc: true,
            }),
            1,
        )
        .await?
        .pop();
        row.map_or(0, |row| row.idx)
            .checked_add(1)
            .ok_or_else(ApiError::unavailable)
    }

    pub(crate) fn ledger_insert_op(
        &self,
        kind: &str,
        id: &str,
        idx: u64,
        event: &LedgerEvent,
        now: i64,
    ) -> Result<Op, ApiError> {
        let ticket_id = match event {
            LedgerEvent::Ticket { tid, .. } | LedgerEvent::Refund { tid, .. } => Some(tid.clone()),
            LedgerEvent::Grant(_) => None,
        };
        let row = LedgerRow {
            key: format!("{kind}:{id}:{idx}"),
            sujeto_tipo: kind.into(),
            sujeto_id: id.into(),
            idx,
            evento: serde_json::to_value(event).map_err(|_| ApiError::unavailable())?,
            ticket_id,
            instante: now,
            purgar_en: now + self.cfg.ledger_retention_secs,
            v: 0,
        };
        Ok(store::ins(&row))
    }

    pub(crate) async fn pending_installation_tickets(
        &self,
        id: &str,
    ) -> Result<Vec<TicketRec>, ApiError> {
        let mut tickets = Vec::new();
        for state in ["emitido", "activado"] {
            tickets.extend(
                store::find(
                    self.store.as_ref(),
                    &[
                        Cond::eq("sujeto_tipo", "instalacion"),
                        Cond::eq("sujeto_id", id),
                        Cond::eq("estado", state),
                    ],
                    None,
                    1_001,
                )
                .await?,
            );
        }
        if tickets.len() > 1_000 {
            return Err(ApiError::unavailable());
        }
        Ok(tickets)
    }
}
