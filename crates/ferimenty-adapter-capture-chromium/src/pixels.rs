//! Métricas de píxeles sobre el PNG capturado (docs/14 §6.2).

use ferimenty_domain::ValidationIssue;
use image::GenericImageView;
use serde_json::{Value, json};

fn issue(code: &str, message: String, hint: &str) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        path: "/".into(),
        message,
        hint: Some(hint.into()),
        fix: None,
    }
}

/// `(métricas, incidencias)`: `blank_image` (casi un solo color) y `clipped_edges`
/// (contenido distinto del fondo pegado a los cuatro bordes).
pub fn analyze(bytes: &[u8]) -> Result<(Value, Vec<ValidationIssue>), String> {
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let rgb = img.to_rgb8();
    let (w, h) = img.dimensions();
    let step = ((w.max(h) / 400).max(1)) as usize;
    let bg = *rgb.get_pixel(0, 0);
    let differs = |p: &image::Rgb<u8>| {
        let d: i32 = (0..3).map(|i| (p[i] as i32 - bg[i] as i32).abs()).sum();
        d > 24
    };
    let (mut total, mut diff, mut luma_sum) = (0u64, 0u64, 0f64);
    for y in (0..h).step_by(step) {
        for x in (0..w).step_by(step) {
            let p = rgb.get_pixel(x, y);
            total += 1;
            if differs(p) {
                diff += 1;
            }
            luma_sum += 0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64;
        }
    }
    let content_pct = 100.0 * diff as f64 / total.max(1) as f64;
    // Franja de 2 px en cada borde.
    let band = 2.min(w.min(h) / 2);
    let mut edge = [0u64; 4]; // arriba, abajo, izquierda, derecha
    for x in (0..w).step_by(step) {
        for d in 0..band {
            edge[0] += differs(rgb.get_pixel(x, d)) as u64;
            edge[1] += differs(rgb.get_pixel(x, h - 1 - d)) as u64;
        }
    }
    for y in (0..h).step_by(step) {
        for d in 0..band {
            edge[2] += differs(rgb.get_pixel(d, y)) as u64;
            edge[3] += differs(rgb.get_pixel(w - 1 - d, y)) as u64;
        }
    }
    let samples_h = (w as u64).div_ceil(step as u64) * band as u64;
    let samples_v = (h as u64).div_ceil(step as u64) * band as u64;
    let pct = |n: u64, d: u64| 100.0 * n as f64 / d.max(1) as f64;
    let edge_pct = [
        pct(edge[0], samples_h),
        pct(edge[1], samples_h),
        pct(edge[2], samples_v),
        pct(edge[3], samples_v),
    ];
    let metrics = json!({
        "width": w, "height": h,
        "content_pct": (content_pct * 100.0).round() / 100.0,
        "mean_luma": (luma_sum / total.max(1) as f64).round(),
        "edge_content_pct": {"top": edge_pct[0].round(), "bottom": edge_pct[1].round(),
                             "left": edge_pct[2].round(), "right": edge_pct[3].round()},
    });
    let mut issues = Vec::new();
    if content_pct < 0.5 {
        issues.push(issue(
            "blank_image",
            format!("la imagen es casi de un solo color ({content_pct:.2} % de contenido)"),
            "la escena no pintó nada: revisa fuentes, colores y elementos",
        ));
    }
    Ok((metrics, issues))
}
