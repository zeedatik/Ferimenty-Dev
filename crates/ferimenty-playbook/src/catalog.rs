//! Catálogo de símbolos y plantillas (`assets/symbols`, `assets/templates`).

use crate::asset_str;
use ferimenty_domain::Template;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Deserialize, Clone, Debug)]
pub struct CastDef {
    /// Token del color de piel; el compilador define `--skin` y `--skin-d` (`<token>-d`).
    pub skin: String,
    pub label: String,
    pub description: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct PropDef {
    pub label: String,
    #[serde(default)]
    pub aliases: Vec<String>,
}

/// Atuendo reutilizable (contrato v10): símbolo `o-<id>` dibujado en el lienzo 200x200 del personaje.
#[derive(Deserialize, Clone, Debug)]
pub struct OutfitDef {
    pub label: String,
    /// `top`, `face` o `body` (informativo; el símbolo ya está colocado).
    #[serde(default)]
    pub anchor: String,
    #[serde(default)]
    pub aliases: Vec<String>,
}

/// Fondo ambiental: símbolo `bg-<id>` de lienzo 200x355 que ocupa toda la escena.
#[derive(Deserialize, Clone, Debug)]
pub struct BackdropDef {
    pub label: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Personajes que pertenecen a este lugar: la memoria de la historia solo impone el fondo a una
    /// escena que los muestra (contrato v12).
    #[serde(default)]
    pub native_cast: Vec<String>,
}

/// Cuerpo entero (contrato v12): símbolo `bd-<id>` con piernas y torso, en el lienzo 200x360 del
/// personaje. `feet` es la altura de los pies bajo el centro de la cabeza, en tamaños del personaje.
#[derive(Deserialize, Clone, Debug)]
pub struct BodyDef {
    pub label: String,
    pub feet: f32,
    #[serde(default)]
    pub aliases: Vec<String>,
}

/// Parámetros de una pose: el compilador solo los aplica (inclinación en grados hacia el centro,
/// desplazamiento vertical en fracción del tamaño, escala x/y, sombra, brazos y corrimiento de la cara).
#[derive(Deserialize, Clone, Debug)]
pub struct PoseDef {
    pub rot: f32,
    pub dy: f32,
    pub sx: f32,
    pub sy: f32,
    pub shadow: f32,
    pub arms: String,
    pub face_dx: f32,
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Deserialize, Clone, Copy, Debug)]
pub struct MarkDef {
    /// Desplazamiento respecto al centro del personaje, en unidades de su tamaño.
    pub dx: f32,
    pub dy: f32,
    pub size: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct TitleBox {
    pub y: f32,
    pub size_max: f32,
    pub max_lines: usize,
}

/// Geometría de una plantilla para un aspecto. Los slots son `[cx, cy, size]` con cx/cy como
/// fracción del lienzo y `size` como fracción del ancho (9:16) o del alto (16:9). Los formatos 1:1 y 4:5 usan la plantilla vertical.
#[derive(Deserialize, Clone, Debug)]
pub struct LayoutDef {
    pub title: TitleBox,
    pub chip_y: f32,
    pub cast: BTreeMap<String, [f32; 3]>,
    pub props: BTreeMap<String, [f32; 3]>,
    pub fragment: [f32; 3],
}

#[derive(Deserialize, Clone, Debug)]
pub struct TemplateDef {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub description: String,
    pub phase_fit: Vec<String>,
    pub emotion_fit: Vec<String>,
    pub cast_min: usize,
    pub cast_max: usize,
    pub props_max: usize,
    pub deco: Vec<String>,
    pub requires_fragment: bool,
    pub v: LayoutDef,
    pub h: LayoutDef,
}

impl TemplateDef {
    pub fn has_deco(&self, d: &str) -> bool {
        self.deco.iter().any(|x| x == d)
    }
}

/// Medidas relativas en una composición donde objeto y personaje comparten suelo.
#[derive(Deserialize, Clone, Debug)]
pub struct GroundedPropDef {
    pub symbol: String,
    pub height_in_people: f32,
    pub width_over_height: f32,
}

#[derive(Deserialize)]
struct RawCatalog {
    files: Vec<String>,
    cast: BTreeMap<String, CastDef>,
    poses: Vec<String>,
    #[serde(default)]
    pose_defs: BTreeMap<String, PoseDef>,
    #[serde(default)]
    outfits: BTreeMap<String, OutfitDef>,
    #[serde(default)]
    backdrops: BTreeMap<String, BackdropDef>,
    #[serde(default)]
    bodies: BTreeMap<String, BodyDef>,
    expressions: Vec<String>,
    props: BTreeMap<String, PropDef>,
    #[serde(default)]
    grounded_props: BTreeMap<String, GroundedPropDef>,
    marks: BTreeMap<String, MarkDef>,
}

/// Símbolos SVG y plantillas embebidos. Solo lectura, construido una vez.
#[derive(Debug)]
pub struct AssetCatalog {
    pub cast: BTreeMap<String, CastDef>,
    pub poses: Vec<String>,
    pub pose_defs: BTreeMap<String, PoseDef>,
    pub outfits: BTreeMap<String, OutfitDef>,
    pub backdrops: BTreeMap<String, BackdropDef>,
    pub bodies: BTreeMap<String, BodyDef>,
    pub expressions: Vec<String>,
    pub props: BTreeMap<String, PropDef>,
    pub grounded_props: BTreeMap<String, GroundedPropDef>,
    pub marks: BTreeMap<String, MarkDef>,
    pub templates: BTreeMap<String, TemplateDef>,
    /// id DOM (`c-cuerpo`, `f-happy`, `p-flor`, `m-sweat`, `sh`, `a-up`...) -> `<symbol>` completo.
    symbols: BTreeMap<String, String>,
}

static EMBEDDED: OnceLock<AssetCatalog> = OnceLock::new();

fn split_symbols(svg: &str, out: &mut BTreeMap<String, String>) {
    let mut rest = svg;
    while let Some(i) = rest.find("<symbol ") {
        let Some(j) = rest[i..].find("</symbol>") else {
            break;
        };
        let block = &rest[i..i + j + "</symbol>".len()];
        if let Some(id) = block
            .split("id=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
        {
            out.insert(id.to_string(), block.to_string());
        }
        rest = &rest[i + j + "</symbol>".len()..];
    }
}

impl AssetCatalog {
    /// Catálogo embebido en el binario (`assets/`).
    pub fn embedded() -> &'static AssetCatalog {
        EMBEDDED.get_or_init(|| Self::build().expect("assets del playbook inválidos"))
    }

    fn build() -> Result<Self, String> {
        let raw: RawCatalog = serde_json::from_str(
            asset_str("symbols/catalog.json").ok_or("falta symbols/catalog.json")?,
        )
        .map_err(|e| format!("catalog.json: {e}"))?;
        let mut symbols = BTreeMap::new();
        for f in &raw.files {
            let svg = asset_str(&format!("symbols/{f}")).ok_or(format!("falta symbols/{f}"))?;
            split_symbols(svg, &mut symbols);
        }
        // contrato v13: los símbolos de la biblioteca ya saneados y estilizados (`p-ic-<id>`)
        for icon in &crate::icons::Library::embedded().icons {
            if crate::objects::is_drawn(&icon.id) {
                // Arte propio del binario, con colores fijos: no pasa por el saneador de trazos.
                symbols.insert(format!("p-{}", icon.id), icon.symbol.clone());
                continue;
            }
            symbols.insert(format!("p-ic-{}", icon.id), icon.symbol.clone());
            symbols.insert(format!("p-scene-ic-{}", icon.id), icon.scene_symbol.clone());
        }
        for (id, def) in &raw.grounded_props {
            if !symbols.contains_key(&def.symbol)
                || !(0.05..=4.0).contains(&def.height_in_people)
                || !(0.1..=6.0).contains(&def.width_over_height)
            {
                return Err(format!("perfil de suelo no válido: {id}"));
            }
        }
        let mut templates = BTreeMap::new();
        for file in crate::ASSETS
            .get_dir("templates")
            .ok_or("falta templates/")?
            .files()
        {
            let t: TemplateDef = serde_json::from_str(file.contents_utf8().ok_or("utf8")?)
                .map_err(|e| format!("{}: {e}", file.path().display()))?;
            templates.insert(t.id.clone(), t);
        }
        Ok(Self {
            cast: raw.cast,
            poses: raw.poses,
            pose_defs: raw.pose_defs,
            outfits: raw.outfits,
            backdrops: raw.backdrops,
            bodies: raw.bodies,
            expressions: raw.expressions,
            props: raw.props,
            grounded_props: raw.grounded_props,
            marks: raw.marks,
            templates,
            symbols,
        })
    }

    pub fn symbol(&self, dom_id: &str) -> Option<&str> {
        self.symbols.get(dom_id).map(String::as_str)
    }

    /// ¿Existe el prop `id` en el catálogo propio o en la biblioteca de símbolos (`ic-<nombre>`)?
    pub fn has_prop(&self, id: &str) -> bool {
        self.props.contains_key(id) || crate::icons::Library::embedded().contains(id)
    }

    pub fn symbol_count(&self) -> usize {
        self.symbols.len()
    }

    pub fn template(&self, t: Template) -> &TemplateDef {
        let id = serde_json::to_value(t)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default();
        &self.templates[&id]
    }

    /// Resuelve un nombre usable en `<use href="#nombre">` de un fragmento (prop, marca o alias)
    /// al id DOM del símbolo (`p-campana`, `m-sweat`).
    pub fn resolve_ref(&self, name: &str) -> Option<String> {
        for (id, p) in &self.props {
            if id == name || p.aliases.iter().any(|a| a == name) {
                return Some(format!("p-{id}"));
            }
        }
        if crate::icons::Library::embedded().contains(name) {
            return Some(format!("p-{name}"));
        }
        self.marks.contains_key(name).then(|| format!("m-{name}"))
    }
}
