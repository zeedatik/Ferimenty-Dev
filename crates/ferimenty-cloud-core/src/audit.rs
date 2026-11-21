//! Registro de auditoria minimo: eventos con referencias opacas; nunca correo, IP, codigos ni secretos.

use crate::records::AuditRec;
use crate::service::Cloud;
use crate::store;
use crate::util::random_hex;
use std::collections::BTreeMap;

pub const AUDIT_RETENTION_SECS: i64 = 400 * 86_400;

impl Cloud {
    /// Mejor esfuerzo: un fallo del registro nunca rompe la operacion de negocio.
    pub async fn audit(&self, evento: &str, sujeto: &str, detalle: &[(&str, &str)]) {
        let now = self.clock.now();
        let rec = AuditRec {
            id: random_hex(self.rng.as_ref(), 12),
            evento: evento.to_string(),
            sujeto: sujeto.to_string(),
            en: now,
            detalle: detalle
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect::<BTreeMap<_, _>>(),
            purgar_en: now + AUDIT_RETENTION_SECS,
            v: 0,
        };
        let _ = self.store.transact(vec![store::ins(&rec)]).await;
    }
}
