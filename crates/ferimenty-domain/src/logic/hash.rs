//! Hashes de obsolescencia (docs/14 §3.1). Firmas congeladas en N0; el slice B las implementa.

use crate::model::{Beat, ProjectSettings};

/// H(texto_narracion, voz, idioma, version_adaptador_tts)
pub fn audio_input_hash(_b: &Beat, _s: &ProjectSettings, _tts_version: &str) -> String {
    unimplemented!("N1 (slice B)")
}

/// H(spec_hash, preset, aspecto, version_compilador)
pub fn scene_input_hash(_spec_hash: &str, _s: &ProjectSettings, _compiler_version: &str) -> String {
    unimplemented!("N1 (slice B)")
}
