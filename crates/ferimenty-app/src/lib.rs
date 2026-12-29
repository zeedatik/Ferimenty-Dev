//! ferimenty-app: casos de uso (docs/14 §3.6), ejecutor de etapas, bus de eventos, `ResourceGate`
//! y bucle de autocorrección de escenas. Compone SOLO contra los puertos de `ferimenty-ports`.
//!
//! Punto de entrada: [`App::new`] con [`AppDeps`]; `App` implementa `ProjectService`,
//! `PipelineService`, `SceneEditService`, `CatalogService` y `EventQuery`.

mod catalog_svc;
mod core;
mod delivery;
mod design_3d;
pub use design_3d::generate_design_3d;
mod dialogue;
mod edit_svc;
mod events;
mod gate;
mod import_svc;
mod ids;
mod illustration_svc;
mod llm;
pub mod llm_trace;
mod memory;
mod montage_svc;
mod pipeline_svc;
mod project_svc;
mod publication_svc;
mod variant_svc;
pub use publication_svc::cover_html;
mod outputs_svc;
mod research;
mod scene3d;
mod script_prompts;
mod segmenter;
mod stages;
mod status;
mod vision;
mod voice_svc;

pub mod scenario;

pub use crate::core::{App, AppConfig, AppDeps};
pub use events::EventBus;
pub use gate::SemaphoreGate;
pub use ids::{RandomIdGen, SequentialIdGen};
pub use segmenter::{RuleSegmenter, SegmentProposal};

/// Etiquetas de `ResourceGate` que usa el ejecutor de etapas.
pub mod tags {
    pub const LLM: &str = "llm";
    pub const TTS: &str = "tts";
    pub const DIFFUSION: &str = "diffusion";
    pub const CHROMIUM: &str = "chromium";
}
