//! Contenido embebido: esquemas, plantillas, estilos, símbolos, prompts, ejemplos (docs/14 §1)
//! y API de lectura tipada para el compilador de escenas (`ferimenty-scene`).

pub mod brief;
mod catalog;
pub mod facts;
pub mod fidelity;
pub mod icons;
pub mod objects;
pub mod prompts;
pub mod protagonist;
pub mod sequence;
pub mod species;
mod style;
pub mod subject_class;

pub use catalog::{
    AssetCatalog, CastDef, GroundedPropDef, LayoutDef, MarkDef, PropDef, TemplateDef, TitleBox,
};
pub use style::{BgDef, CharacterArt, SafeRules, StyleTokens, TitleRules, contrast, luminance};

use include_dir::{Dir, include_dir};

/// Todo `assets/` embebido en el binario.
pub static ASSETS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/assets");

/// JSON Schema 2020-12 de `SceneSpec` v1 (normativo, docs/14 §3.4).
pub const SCENE_SCHEMA: &str = include_str!("../assets/schemas/scene.schema.json");

/// Lee un archivo embebido como texto.
pub fn asset_str(path: &str) -> Option<&'static str> {
    ASSETS.get_file(path).and_then(|f| f.contents_utf8())
}

/// Ejemplo del playbook: nombre (sin extensión) y JSON crudo.
pub struct Example {
    pub name: &'static str,
    pub json: &'static str,
}

fn examples_in(dir: &str) -> Vec<Example> {
    let mut v: Vec<Example> = ASSETS
        .get_dir(dir)
        .map(|d| {
            d.files()
                .filter_map(|f| {
                    let name = f.path().file_stem()?.to_str()?;
                    Some(Example {
                        name,
                        json: f.contents_utf8()?,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|e| e.name);
    v
}

/// Specs válidas de ejemplo (`assets/examples/valid/*.json`, una `SceneSpec` por archivo).
pub fn valid_examples() -> Vec<Example> {
    examples_in("examples/valid")
}

/// Specs inválidas con diagnóstico esperado (`assets/examples/invalid/*.json`:
/// `{description, style_acento, expect_code, expect_path, spec}`).
pub fn invalid_examples() -> Vec<Example> {
    examples_in("examples/invalid")
}

/// Anti-patrones del playbook (docs/02 §7) en JSON.
pub fn anti_patterns() -> &'static str {
    asset_str("anti-patterns/anti-patterns.json").unwrap_or("[]")
}

/// Etapas E0–E7 del playbook canónico de escenas.
pub fn stage_guide(stage: u8) -> Option<&'static str> {
    const GUIDE: &str = include_str!("../../../docs/02-playbook-escenas-png.md");
    if stage > 7 {
        return None;
    }
    let (_, section) = GUIDE.split_once(&format!("### E{stage}. "))?;
    let end = ["\n### ", "\n---"]
        .iter()
        .filter_map(|marker| section.find(marker))
        .min()
        .unwrap_or(section.len());
    Some(section[..end].trim())
}

/// Contrato compartido por la herramienta MCP y la validación de escenas almacenadas.
pub fn rig_schema() -> serde_json::Value {
    let schema: serde_json::Value = serde_json::from_str(SCENE_SCHEMA).expect("scene schema");
    schema
        .pointer("/properties/art/properties/motion/properties/rig")
        .expect("motion.rig")
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_schema_is_json_and_embedded() {
        let v: serde_json::Value = serde_json::from_str(SCENE_SCHEMA).unwrap();
        assert_eq!(v["title"], "SceneSpec v1");
        assert!(ASSETS.get_file("schemas/scene.schema.json").is_some());
    }

    #[test]
    fn catalog_has_fourteen_templates_and_enough_symbols() {
        let c = AssetCatalog::embedded();
        assert_eq!(c.templates.len(), 14);
        for id in c.bodies.keys() {
            assert!(c.symbol(&format!("bd-{id}")).is_some(), "{id}");
        }
        assert!(c.symbol_count() >= 20, "{}", c.symbol_count());
        for id in c.cast.keys() {
            assert!(c.symbol(&format!("c-{id}")).is_some(), "{id}");
        }
        for e in &c.expressions {
            assert!(c.symbol(&format!("f-{e}")).is_some(), "{e}");
        }
        for id in c.props.keys() {
            assert!(c.symbol(&format!("p-{id}")).is_some(), "{id}");
        }
        for id in c.marks.keys() {
            assert!(c.symbol(&format!("m-{id}")).is_some(), "{id}");
        }
    }

    #[test]
    fn style_tokens_resolve_and_contrast_is_enough() {
        let s = StyleTokens::load("simple-eficaz", None).unwrap();
        for (bg, def) in &s.bgs {
            let c = contrast(s.color(bg).unwrap(), s.color(&def.text).unwrap());
            assert!(c >= 4.5, "texto sobre {bg}: {c}");
            let a = contrast(s.color(bg).unwrap(), s.color(&def.accent).unwrap());
            assert!(a >= 3.0, "acento sobre {bg}: {a}");
            let k = contrast(
                s.color(&def.chip_bg).unwrap(),
                s.color(&def.chip_fg).unwrap(),
            );
            assert!(k >= 4.5, "chip sobre {bg}: {k}");
        }
        assert!(StyleTokens::load("no-existe", None).is_err());
        assert!(StyleTokens::load("simple-eficaz", Some("fucsia")).is_err());
    }

    #[test]
    fn optional_styles_load() {
        for id in ["hud-dark", "flat-night", "comic-warm", "trazo-stickman"] {
            let s = StyleTokens::load(id, None).unwrap();
            for (bg, def) in &s.bgs {
                let c = contrast(s.color(bg).unwrap(), s.color(&def.text).unwrap());
                assert!(c >= 4.5, "{id}: texto sobre {bg}: {c}");
            }
        }
    }

    #[test]
    fn examples_are_embedded() {
        assert_eq!(valid_examples().len(), 6);
        assert_eq!(invalid_examples().len(), 12);
        assert!(anti_patterns().contains("html-libre"));
    }
}
