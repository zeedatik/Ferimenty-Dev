//! Ferimenty Cloud, fase 1 (docs/contratos/CLOUD-C1.md).
//!
//! Dominio, puertos y casos de uso. Este crate NO abre sockets ni toca disco: el tiempo, el azar, el
//! correo, el cobro y la persistencia entran por los puertos de [`ports`] y [`store`].
//! Los bytes de licencias, tickets y pruebas de posesion los define `ferimenty-licensing`.

pub mod admin;
pub mod audit;
pub mod auth;
pub mod billing;
pub mod config;
pub mod device;
pub mod dto;
pub mod entitlements;
pub mod error;
pub mod install;
pub mod keys;
pub mod legal;
pub mod licensing;
pub mod linking;
pub mod ports;
pub mod ratelimit;
pub mod records;
pub mod service;
pub mod social;
pub mod store;
pub mod subscriptions;
pub mod time;
pub mod transfer;
mod usage_ledger;
pub mod util;
pub mod waitlist;

pub use error::ApiError;
pub use service::Cloud;

/// Version del contrato de la nube (CLOUD-C1).
pub const CLOUD_CONTRACT_VERSION: u32 = 1;
