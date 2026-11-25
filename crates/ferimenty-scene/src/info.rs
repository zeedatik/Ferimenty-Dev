//! Geometría de las plantillas de información (contrato v12): `flow-steps` (pasos en orden),
//! `data-figures` («N de cada M» con figuras resaltadas) y `compare-split` (dos paneles).
//! La comparten el compilador y las métricas de composición.

use crate::composition::{self, HEAD_DOWN, HEAD_HW, HEAD_UP};
use crate::layout::{self, Item};
use ferimenty_domain::{SceneSpec, Template};
use ferimenty_playbook::{AssetCatalog, StyleTokens};

#[derive(Clone, Debug, Default)]
pub struct Row {
    pub rect: [f32; 4],
    /// Disco numerado: centro y radio (flow-steps).
    pub disc: [f32; 3],
    /// Icono: centro y tamaño.
    pub icon: [f32; 3],
    /// Texto: x izquierdo, centro vertical y ancho.
    pub text: [f32; 3],
    pub label: String,
    pub icon_id: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Cell {
    pub cx: f32,
    pub cy: f32,
    pub size: f32,
    pub on: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Geo {
    /// Cajas ocupadas (x0, y0, x1, y1) para las métricas.
    pub rects: Vec<[f32; 4]>,
    pub rows: Vec<Row>,
    pub cells: Vec<Cell>,
    /// Cifra grande de `data-figures`: centro x, centro y y tamaño de fuente.
    pub head: Option<[f32; 3]>,
    /// Disco «VS» de `compare-split`: centro y radio.
    pub vs: Option<[f32; 3]>,
    pub font_px: f32,
}

fn label_font(h: f32) -> f32 {
    (0.040 * h).round()
}

pub fn geometry(spec: &SceneSpec, st: &StyleTokens, w: f32, h: f32, vert: bool) -> Geo {
    let cat = AssetCatalog::embedded();
    let tpl = cat.template(spec.template);
    let lay = if vert { &tpl.v } else { &tpl.h };
    let f = composition::field(spec, lay, st, w, h, vert);
    let (top, sb) = (f.top, f.safe_bottom);
    let mut g = Geo {
        font_px: label_font(h),
        ..Geo::default()
    };
    match spec.template {
        Template::FlowSteps => {
            let n = spec.panels.len().clamp(1, 4);
            let gap = 0.025 * h;
            let rh = ((sb - top - gap * (n as f32 - 1.0)) / n as f32).min(0.22 * h);
            let used = rh * n as f32 + gap * (n as f32 - 1.0);
            let y0 = top + ((sb - top) - used).max(0.0) / 2.0;
            for (i, p) in spec.panels.iter().take(4).enumerate() {
                let y = y0 + i as f32 * (rh + gap);
                let (x0, x1) = (0.06 * w, 0.94 * w);
                let cy = y + rh / 2.0;
                g.rects.push([x0, y, x1, y + rh]);
                g.rows.push(Row {
                    rect: [x0, y, x1, y + rh],
                    disc: [x0 + rh * 0.38, cy, rh * 0.27],
                    icon: [x0 + rh * 1.08, cy, rh * 0.62],
                    text: [x0 + rh * 1.52, cy, x1 - (x0 + rh * 1.52) - 0.025 * w],
                    label: p.label.clone(),
                    icon_id: p.icon.clone(),
                });
            }
        }
        Template::DataFigures => {
            let fg = spec.figures.clone().unwrap_or(ferimenty_domain::Figures {
                total: 10,
                highlighted: 5,
                icon: "cuerpo".into(),
            });
            let total = usize::from(fg.total.clamp(2, 12));
            let cols = match total {
                0..=4 => 2,
                5..=9 => 3,
                _ => 4,
            };
            let rows = total.div_ceil(cols);
            let head_h = 0.10 * h;
            g.head = Some([0.5 * w, top + head_h * 0.5, 0.085 * h]);
            g.rects.push([0.1 * w, top, 0.9 * w, top + head_h]);
            let gy0 = top + head_h + 0.015 * h;
            let (gw, gh) = (0.9 * w, sb - gy0);
            let cell = (gw / cols as f32).min(gh / rows as f32);
            let ox = (w - cell * cols as f32) / 2.0;
            let oy = gy0 + (gh - cell * rows as f32).max(0.0) / 2.0;
            for i in 0..total {
                let (r, c) = (i / cols, i % cols);
                // la última fila se centra
                let in_row = if r == rows - 1 {
                    total - r * cols
                } else {
                    cols
                };
                let shift = (cols - in_row) as f32 * cell / 2.0;
                let cx = ox + shift + (c as f32 + 0.5) * cell;
                let cy = oy + (r as f32 + 0.5) * cell;
                g.rects.push([
                    cx - cell * 0.42,
                    cy - cell * 0.42,
                    cx + cell * 0.42,
                    cy + cell * 0.42,
                ]);
                g.cells.push(Cell {
                    cx,
                    cy,
                    size: cell * 0.92,
                    on: i < usize::from(fg.highlighted.min(fg.total)),
                });
            }
        }
        Template::CompareSplit => {
            let gap = 0.02 * h;
            let (a, b): ([f32; 4], [f32; 4]) = if vert {
                let mid = (top + sb) / 2.0;
                (
                    [0.05 * w, top, 0.95 * w, mid - gap / 2.0],
                    [0.05 * w, mid + gap / 2.0, 0.95 * w, sb],
                )
            } else {
                let mid = w / 2.0;
                (
                    [0.04 * w, top, mid - gap / 2.0, sb],
                    [mid + gap / 2.0, top, 0.96 * w, sb],
                )
            };
            for (i, r) in [a, b].into_iter().enumerate() {
                g.rects.push(r);
                let p = spec.panels.get(i);
                let (pw, ph) = (r[2] - r[0], r[3] - r[1]);
                let (lx, ly) = if vert {
                    (r[0] + pw * 0.58, r[1] + ph * 0.5)
                } else {
                    (r[0] + pw * 0.5, r[1] + ph * 0.84)
                };
                g.rows.push(Row {
                    rect: r,
                    disc: [0.0; 3],
                    icon: [0.0; 3],
                    text: [lx, ly, if vert { pw * 0.38 } else { pw * 0.9 }],
                    label: p.map(|p| p.label.clone()).unwrap_or_default(),
                    icon_id: p.and_then(|p| p.icon.clone()),
                });
            }
            let c = [(a[0] + a[2]) / 2.0, (a[3] + b[1]) / 2.0];
            g.vs = Some(if vert {
                [0.5 * w, c[1], 0.04 * h]
            } else {
                [w / 2.0, (top + sb) / 2.0, 0.045 * h]
            });
        }
        _ => {}
    }
    if !g.rects.is_empty() {
        g.rects.push(footer(h, w, sb));
    }
    g
}

/// Franja inferior de las plantillas de información: usa el espacio bajo la zona segura.
pub fn footer(h: f32, w: f32, safe_bottom: f32) -> [f32; 4] {
    [0.0, safe_bottom + 0.03 * h, w, h]
}

/// Personajes de `compare-split`: uno en cada panel, a la altura de la cabeza.
pub fn items(spec: &SceneSpec, st: &StyleTokens, w: f32, h: f32, vert: bool) -> Vec<Item> {
    let g = geometry(spec, st, w, h, vert);
    let mut out = Vec::new();
    for (i, c) in spec.cast.iter().enumerate().take(2) {
        let side = usize::from(c.slot == "right" || c.slot == "bottom");
        let Some(row) = g.rows.get(side) else {
            continue;
        };
        let r = row.rect;
        let (pw, ph) = (r[2] - r[0], r[3] - r[1]);
        let s = if vert {
            (ph * 0.92 / (HEAD_UP + HEAD_DOWN)).min(pw * 0.50 / HEAD_HW / 2.0)
                * c.scale.clamp(0.6, 1.1)
        } else {
            (ph * 0.62 / (HEAD_UP + HEAD_DOWN)).min(pw * 0.8 / HEAD_HW / 2.0)
                * c.scale.clamp(0.6, 1.1)
        };
        let (cx, cy) = if vert {
            (
                r[0] + pw * 0.27,
                r[1] + ph * 0.5 + (HEAD_DOWN - HEAD_UP) * s / 2.0,
            )
        } else {
            (r[0] + pw * 0.5, r[1] + ph * 0.36)
        };
        let mut it = Item::new(true, i, cx, cy, s);
        it.up = HEAD_UP * s;
        it.down = HEAD_DOWN * s;
        it.hw = HEAD_HW * s;
        out.push(it);
    }
    let _ = layout::is_vertical;
    out
}
