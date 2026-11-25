//! Geometría compartida por el validador y el compilador: ajuste del título y colocación.

use ferimenty_domain::{Aspect, SceneSpec};
use ferimenty_playbook::{LayoutDef, StyleTokens, TitleBox};

pub fn is_vertical(a: Aspect) -> bool {
    !matches!(a, Aspect::Horizontal)
}

pub struct TitleLayout {
    pub lines: Vec<String>,
    /// Tamaño de fuente en px del lienzo.
    pub size_px: f32,
    /// No cabe en `max_lines` ni con el tamaño mínimo legible.
    pub overflow: bool,
    /// Una palabra sola no cabe en una línea con el tamaño mínimo legible.
    pub unreadable: bool,
}

fn greedy(words: &[&str], cpl: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for w in words {
        match lines.last_mut() {
            Some(l) if l.chars().count() + 1 + w.chars().count() <= cpl => {
                l.push(' ');
                l.push_str(w);
            }
            _ => lines.push((*w).to_string()),
        }
    }
    lines
}

fn balanced(words: &[&str], cpl: usize, longest: usize) -> Vec<String> {
    let n = greedy(words, cpl).len();
    (longest..=cpl)
        .map(|c| greedy(words, c))
        .find(|l| l.len() <= n)
        .unwrap_or_else(|| greedy(words, cpl))
}

/// Ajusta el título (mayúsculas) probando tamaños de mayor a menor hasta que quepa.
pub fn layout_title(
    text: &str,
    w: f32,
    h: f32,
    vert: bool,
    st: &StyleTokens,
    tb: &TitleBox,
) -> TitleLayout {
    let up = text.to_uppercase();
    let words: Vec<&str> = up.split_whitespace().collect();
    let longest = words.iter().map(|x| x.chars().count()).max().unwrap_or(0);
    let r = &st.title;
    let size_min = (if vert { r.size_min_v } else { r.size_min_h }).min(tb.size_max);
    let width = (if vert { r.width_v } else { r.width_h }) * w;
    let max_lines = tb.max_lines.min(r.max_lines);
    let cpl = |s: f32| (width / (r.char_w * s * h)).floor() as usize;
    let mut s = tb.size_max;
    loop {
        let c = cpl(s);
        if longest <= c {
            let lines = greedy(&words, c);
            if lines.len() <= max_lines {
                return TitleLayout {
                    lines: balanced(&words, c, longest),
                    size_px: (s * h).round(),
                    overflow: false,
                    unreadable: false,
                };
            }
        }
        if s <= size_min + 1e-4 {
            break;
        }
        s = (s - 0.002).max(size_min);
    }
    let cmin = cpl(size_min);
    TitleLayout {
        lines: greedy(&words, cmin.max(1)),
        size_px: (size_min * h).round(),
        overflow: longest <= cmin,
        unreadable: longest > cmin,
    }
}

/// Elemento colocado (personaje o prop). Tamaños y centros en px.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub is_cast: bool,
    pub idx: usize,
    pub cx: f32,
    pub cy: f32,
    pub size: f32,
    /// Extensión (px) por encima, por debajo y a cada lado del centro que cuenta para la zona segura.
    pub up: f32,
    pub down: f32,
    pub hw: f32,
    /// Distancia (px) de los pies bajo el centro; 0 si es un busto o un prop.
    pub feet: f32,
}

impl Item {
    pub fn new(is_cast: bool, idx: usize, cx: f32, cy: f32, size: f32) -> Self {
        let half = size * if is_cast { 0.49 } else { 0.5 };
        Self {
            is_cast,
            idx,
            cx,
            cy,
            size,
            up: half,
            down: half,
            hw: half,
            feet: 0.0,
        }
    }

    pub fn half(&self) -> f32 {
        self.up.max(self.down)
    }
}

/// Coloca reparto y props según la plantilla; omite los slots que la plantilla no tiene.
pub fn place(spec: &SceneSpec, lay: &LayoutDef, w: f32, h: f32, vert: bool) -> Vec<Item> {
    let base = if vert { w } else { h };
    let mut v = Vec::new();
    for (i, c) in spec.cast.iter().enumerate() {
        if let Some(g) = lay.cast.get(&c.slot) {
            v.push(Item::new(
                true,
                i,
                g[0] * w,
                g[1] * h,
                g[2] * base * c.scale,
            ));
        }
    }
    for (i, p) in spec.props.iter().enumerate() {
        if let Some(g) = lay.props.get(&p.slot) {
            v.push(Item::new(false, i, g[0] * w, g[1] * h, g[2] * base));
        }
    }
    v
}

/// Distancia (px) que el elemento se sale de la zona segura; `None` si cabe.
pub fn overflow_px(it: &Item, w: f32, h: f32, vert: bool, st: &StyleTokens) -> Option<f32> {
    let s = &st.safe;
    let (l, r) = (s.x * w, (1.0 - s.x) * w);
    let (t, b) = (s.top * h, (if vert { s.bottom_v } else { s.bottom_h }) * h);
    let worst = [
        l - (it.cx - it.hw),
        (it.cx + it.hw) - r,
        t - (it.cy - it.up),
        (it.cy + it.down) - b,
    ]
    .into_iter()
    .fold(0.0_f32, f32::max);
    (worst > 0.5).then_some(worst)
}

/// Zoom máximo que aplica ffmpeg para un movimiento de cámara (docs/02 §6.2).
pub fn max_zoom(m: ferimenty_domain::CameraMove, amount: u8) -> f32 {
    use ferimenty_domain::CameraMove::*;
    let a = f32::from(amount.clamp(1, 3));
    match m {
        None => 1.0,
        PushIn | PullOut => 1.0 + 0.03 * a + 0.01,
        PanLeft | PanRight => 1.06,
        DriftUp | DriftDown => 1.05,
        ShakeSoft => 1.04,
    }
}

/// Margen mínimo (fracción) que el foco debe respetar para no recortarse con el zoom.
pub fn focus_margin(z: f32) -> f32 {
    (1.0 - 1.0 / z) / 2.0 + 0.05
}
