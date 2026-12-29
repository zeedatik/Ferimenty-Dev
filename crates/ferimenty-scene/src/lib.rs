//! ferimenty-scene: lógica pura de escenas (docs/14 §3.4). Validar, sanitizar, autocorregir y
//! compilar una `SceneSpec` a HTML estático determinista. Sin red, procesos ni reloj.

mod art_assets;
mod art_review;
mod atmosphere;
mod autofix;
mod cast_art;
pub mod compact_3d;
mod compile;
pub mod composition;
pub mod continuity;
pub mod design_3d;
pub mod direction_3d;
mod fallback;
pub mod image_metrics;
mod info;
mod layout;
mod lighting;
pub mod models_3d;
mod object_art;
pub mod phones_3d;
pub mod review;
mod rig;
mod roles;
pub mod subject_guard;
mod svg;
mod validate;

pub mod bg_signature;
pub use art_assets::{covered_actor, expand_assets, split_assets, used_assets};
pub use art_review::{
    DEFORM_ABSOLUTE, DEFORM_CHANGE, ReviewScene, SIZE_RATIO_MARGIN, face_probes, size_warnings,
    with_face_probes,
};
pub use autofix::autofix;
pub use compile::{CompiledScene, compile_to_html, compile_to_html_at, compile_to_html_with_title};
pub use fallback::fallback_spec;
pub use ferimenty_playbook::{AssetCatalog, StyleTokens};
pub use roles::element_items;
pub use svg::{
    ART_MAX_BYTES, ART_MAX_NODES, ART_MIN_NODES, ASSETS_MAX_BYTES, ASSETS_MAX_NODES,
    CINE_ART_MAX_BYTES, CINE_ART_MAX_NODES, CINE_ASSETS_MAX_BYTES, CINE_ASSETS_MAX_NODES,
    CINE_EXPANDED_MAX_BYTES, CINE_EXPANDED_MAX_NODES, CINE_MOTION_MAX_KEYS, CINE_MOTION_MAX_TRACKS,
    CleanArt, EXPANDED_MAX_BYTES, EXPANDED_MAX_NODES, MAX_BYTES as FRAGMENT_MAX_BYTES,
    MAX_NODES as FRAGMENT_MAX_NODES, MAX_PNG_EDGE, MAX_PNG_LAYERS, MOTION_MAX_KEYS,
    MOTION_MAX_TRACKS, allowed_tags as fragment_allowed_tags, art_minimum, check_art_motion,
    check_art_motion_for, count_nodes, sanitize_art, sanitize_art_for, sanitize_art_stored,
    sanitize_art_stored_for, sanitize_assets, sanitize_assets_for, sanitize_svg,
};
pub use validate::validate_spec;

use ferimenty_domain::SceneSpec;
use sha2::{Digest, Sha256};

/// Versión del compilador; entra en el hash de entrada de la escena (docs/14 §3.1).
pub const COMPILER_VERSION: &str = "scene-compiler/27";

/// Solo se pintan píxeles estáticos recodificados, nunca la cadena del proyecto.
pub fn local_backdrop_uri(data: &str) -> Option<String> {
    local_backdrop(data).map(|(uri, _)| uri)
}

fn local_backdrop(data: &str) -> Option<(String, lighting::Environment)> {
    if data.len() > 393216 {
        return None;
    }
    svg::normalize_layer(&format!("data:image/png;base64,{data}")).ok()
}

/// Prop que ocupa un slot normal y toma su arte del fragmento de la escena.
pub const DRAWN_PROP_ID: &str = "dibujo-local";

/// SHA-256 (hex) de la spec canónica (claves ordenadas).
pub fn spec_hash(spec: &SceneSpec) -> String {
    let v = serde_json::to_value(spec).unwrap_or_default();
    let bytes = serde_json::to_vec(&v).unwrap_or_default();
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod story_contract {
    use serde_json::Value as V;
    #[test]
    #[ignore = "requiere ejemplos locales y validador del workspace"]
    fn palanca_schema() {
        let root = std::path::PathBuf::from(std::env::var_os("PILOTO").unwrap());
        let schema: V = serde_json::from_str(include_str!(
            "../../../tools/ferimenty-3d/story.schema.json"
        ))
        .unwrap();
        let validator = jsonschema::validator_for(&schema).unwrap();
        for prefix in ["s", "b"] {
            for i in 16..=19 {
                let doc: V = serde_json::from_slice(
                    &std::fs::read(root.join(format!("{prefix}{i}.json"))).unwrap(),
                )
                .unwrap();
                if let Some(e) = validator.iter_errors(&doc).next() {
                    panic!("{prefix}{i} {} {e}", e.instance_path());
                }
            }
        }
    }
}
