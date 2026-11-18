use ferimenty_domain::IdGen;
use std::sync::atomic::{AtomicU64, Ordering};

/// Ids deterministas `<prefijo>-0001`, `-0002`... (pruebas).
pub struct SequentialIdGen {
    prefix: String,
    n: AtomicU64,
}

impl SequentialIdGen {
    pub fn new(prefix: impl Into<String>) -> Self {
        Self {
            prefix: prefix.into(),
            n: AtomicU64::new(0),
        }
    }
}

impl IdGen for SequentialIdGen {
    fn new_id(&self) -> String {
        format!(
            "{}-{:04}",
            self.prefix,
            self.n.fetch_add(1, Ordering::SeqCst) + 1
        )
    }
}

/// Ids con forma de UUID v4 derivados de un hash de (contador, reloj del sistema, dirección).
/// Suficiente para ids locales; la raíz de composición puede inyectar otro `IdGen`.
#[derive(Default)]
pub struct RandomIdGen {
    n: AtomicU64,
}

impl IdGen for RandomIdGen {
    fn new_id(&self) -> String {
        let n = self.n.fetch_add(1, Ordering::SeqCst);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let seed = format!("{n}:{nanos}:{:p}", self);
        let h = ferimenty_domain::logic::hash::sha256_hex(seed.as_bytes());
        format!(
            "{}-{}-4{}-a{}-{}",
            &h[0..8],
            &h[8..12],
            &h[13..16],
            &h[17..20],
            &h[20..32]
        )
    }
}
