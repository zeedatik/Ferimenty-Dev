//! Raíz de composición de Ferimenty (docs/14 §1, §3.10): lee la configuración, construye los
//! adaptadores del perfil elegido y los inyecta en `ferimenty-app`. El binario (`main.rs`) y las
//! pruebas de integración usan esta librería.

pub mod arranque;
pub mod compose;
pub mod connect;
pub mod cuenta;
pub mod environment;
mod jsonc;
pub mod presence;
pub mod run;

pub use compose::{Built, SystemClock, build, load_profile};
