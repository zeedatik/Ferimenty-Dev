//! Contenido embebido: esquemas, plantillas, estilos, símbolos, prompts, ejemplos (docs/14 §1).
//! En N0 solo expone el esquema de escena v1; el resto lo añaden los slices C y G.

use include_dir::{Dir, include_dir};

/// Todo `assets/` embebido en el binario.
pub static ASSETS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/assets");

/// JSON Schema 2020-12 de `SceneSpec` v1 (normativo, docs/14 §3.4).
pub const SCENE_SCHEMA: &str = include_str!("../assets/schemas/scene.schema.json");

#[cfg(test)]
mod tests {
    #[test]
    fn scene_schema_is_json_and_embedded() {
        let v: serde_json::Value = serde_json::from_str(super::SCENE_SCHEMA).unwrap();
        assert_eq!(v["title"], "SceneSpec v1");
        assert!(
            super::ASSETS
                .get_file("schemas/scene.schema.json")
                .is_some()
        );
    }
}
