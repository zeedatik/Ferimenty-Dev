//! Formatos y criptografia de licencias de Ferimenty (docs/18 §7 y §9, docs/19 LIC-xx, docs/20 H-03..H-05).
//!
//! Dominio PURO: sin red, disco, hilos ni reloj del sistema. El tiempo entra siempre como parametro
//! (`Instant` = segundos Unix UTC). La unica criptografia es Ed25519 (`verify_strict`) y SHA-256.
//!
//! Modulos:
//! - [`canon`]: JSON canonico determinista (subconjunto de RFC 8785 / JCS, solo enteros).
//! - [`wire`]: sobre `MAGIC.kid.payload.firma` con separacion de dominio.
//! - [`keys`]: conjunto de claves por `kid` (activa / en retiro / revocada) y conjunto firmado por la raiz (FKS1).
//! - [`license`]: licencia FRL1 (con `lease` premium); [`possession`]: prueba de posesion FPP1.
//! - [`ticket`]: ticket FTK1 y recibo de activacion FTA1.
//! - [`lifecycle`]: maquina de estados del ticket y guardia anti-replay.
//! - [`revocation`]: lista de revocacion firmada FRV1.
//! - [`eval`]: evaluacion pura del estado de una licencia y derechos efectivos.
//! - [`integrity`]: mascara de bits de integridad RE-17 v1 (posiciones fijas).
//! - [`quota`]: motor de cuotas Q-01..Q-12 (tarea C2).

pub mod canon;
pub mod error;
pub mod eval;
pub mod integrity;
pub mod keys;
pub mod license;
pub mod lifecycle;
pub mod possession;
pub mod quota;
pub mod revocation;
pub mod ticket;
pub mod time;
pub mod types;
pub mod wire;

pub use error::VerifyError;
pub use time::Instant;
pub use types::{Effort, Mode, Plan, SubjectKind, TicketKind};

/// Version del formato de las cuatro familias de documentos firmados.
pub const FORMAT_VERSION: u32 = 1;
/// Emisor unico de documentos firmados.
pub const ISSUER: &str = "ferimenty-cloud";
