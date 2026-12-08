//! Tipos de dominio (docs/14 §3.1). Propiedad: slice A.

pub mod ai;
pub mod beat;
pub mod brief;
pub mod ids;
pub mod job;
pub mod media;
pub mod metrics;
pub mod project;
pub mod report;
pub mod runtime;
pub mod scene;
pub mod script;
pub mod status;
pub mod voice;

pub use ai::*;
pub use beat::*;
pub use brief::*;
pub use ids::*;
pub use job::*;
pub use media::*;
pub use metrics::*;
pub use project::*;
pub use report::*;
pub use runtime::*;
pub use scene::*;
pub use script::*;
pub use status::*;
pub use voice::*;

#[cfg(test)]
mod tests;
