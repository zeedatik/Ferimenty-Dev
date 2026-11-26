//! Dominio puro de Ferimenty (docs/14 §3.1-3.3, §3.7). Sin tokio, red, procesos ni reloj del sistema.

pub mod error;
pub mod events;
pub mod logic;
pub mod model;

/// Versión del contrato congelado en N0. Se sube solo por el proceso de docs/14 §4.4.
pub const CONTRACT_VERSION: u32 = 15;

pub use error::FerimentyError;
pub use events::{EventKind, NewEvent, ProgressEvent};
pub use model::*;
