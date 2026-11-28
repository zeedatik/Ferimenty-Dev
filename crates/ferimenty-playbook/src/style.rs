//! Tokens de estilo (`assets/styles/*.json`) y utilidades de color.

use crate::asset_str;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize, Clone, Debug)]
pub struct BgDef {
    /// Token del color de texto sobre este fondo.
    pub text: String,
    /// Token del acento por defecto sobre este fondo.
    pub accent: String,
    pub chip_bg: String,
    pub chip_fg: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct TitleRules {
    /// Fracción del alto, tamaño máximo por línea.
    pub size_max: f32,
    pub size_min_v: f32,
    pub size_min_h: f32,
    pub max_lines: usize,
    /// Ancho útil como fracción del ancho del lienzo.
    pub width_v: f32,
    pub width_h: f32,
    /// Ancho medio de un carácter en mayúsculas, en em (modelo conservador de fuente condensada).
    pub char_w: f32,
    pub line_h: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct SafeRules {
    pub x: f32,
    pub top: f32,
    pub bottom_v: f32,
    pub bottom_h: f32,
}

#[derive(Deserialize, Clone, Debug)]
struct Fonts {
    display: String,
}

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CharacterArt {
    #[default]
    Legacy,
    Human,
    Graphic,
    Comic,
    Hud,
    Stickman,
    Pixel,
}

#[derive(Deserialize, Clone, Debug)]
pub struct StyleTokens {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub character_art: CharacterArt,
    fonts: Fonts,
    /// Token -> `#rrggbb`. Incluye `ink`. Cada token es la variable CSS `--tok-<token>`.
    pub colors: BTreeMap<String, String>,
    pub bgs: BTreeMap<String, BgDef>,
    pub phase_bg: BTreeMap<String, String>,
    /// Paleta narrativa por lugar, luz y emoción para la autoría interna.
    #[serde(default)]
    pub scene_bg: BTreeMap<String, String>,
    pub title: TitleRules,
    pub safe: SafeRules,
    #[serde(skip)]
    pub accent_override: Option<String>,
}

impl StyleTokens {
    /// Carga un preset embebido; `acento` (token) sustituye el acento por fondo.
    pub fn load(id: &str, acento: Option<&str>) -> Result<Self, String> {
        let raw = asset_str(&format!("styles/{id}.json"))
            .ok_or_else(|| format!("preset de estilo desconocido: {id}"))?;
        let mut s: StyleTokens =
            serde_json::from_str(raw).map_err(|e| format!("estilo {id} inválido: {e}"))?;
        if let Some(a) = acento {
            if !s.colors.contains_key(a) {
                return Err(format!("acento desconocido en {id}: {a}"));
            }
            s.accent_override = Some(a.to_string());
        }
        Ok(s)
    }

    pub fn display_font(&self) -> &str {
        &self.fonts.display
    }

    /// Hex de un token de color.
    pub fn color(&self, token: &str) -> Option<&str> {
        self.colors.get(token).map(String::as_str)
    }

    /// Token de acento efectivo sobre un fondo.
    pub fn accent_token(&self, bg: &str) -> Option<&str> {
        match &self.accent_override {
            Some(a) => Some(a.as_str()),
            None => self.bgs.get(bg).map(|b| b.accent.as_str()),
        }
    }
}

fn channel(c: u8) -> f32 {
    let v = f32::from(c) / 255.0;
    if v <= 0.03928 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Luminancia relativa WCAG de `#rrggbb`.
pub fn luminance(hex: &str) -> f32 {
    let h = hex.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    0.2126 * channel(p(0)) + 0.7152 * channel(p(2)) + 0.0722 * channel(p(4))
}

/// Contraste WCAG entre dos colores `#rrggbb` (1..21).
pub fn contrast(a: &str, b: &str) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}
