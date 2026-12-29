//! Capas vectoriales reproducibles entre el fondo y el reparto.
use ferimenty_domain::{AmbientEffect, SceneSpec};
use std::fmt::Write;

pub(crate) fn draw(out: &mut String, scene: &SceneSpec, w: f32, h: f32, feet: Option<f32>) {
    use AmbientEffect::*;
    if scene.atmosphere.is_empty() {
        return;
    }
    let unit = w.min(h) / 100.;
    let (width, height) = (w / unit, h / unit);
    let _ = write!(
        out,
        r#"<g data-ambient-size="{width} {height}" transform="scale({unit})" pointer-events="none">"#
    );
    let mut seed = scene.seed;
    let mut rng = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((seed >> 40) as f32) / 16777216.
    };
    for effect in &scene.atmosphere {
        match effect {
            Vegetation => {
                for i in 0..14 {
                    let x = if i % 2 == 0 {
                        rng() * 14.
                    } else {
                        width - rng() * 14.
                    };
                    let y = height * (0.71 + rng() * 0.27);
                    let size = 0.42 + rng() * 0.84;
                    let sign = if i % 2 == 0 { 1 } else { -1 };
                    let fill = if i % 3 == 0 { "#5e964e" } else { "#326b54" };
                    let _ = write!(
                        out,
                        r##"<g transform="translate({x:.2} {y:.2}) scale({sign} 1) scale({size:.2})"><g data-weather="plant"><path d="M0 0Q-2-12 3-21M0-6L5-12M0-10L-4-16" fill="none" stroke="#285242" stroke-width=".65"/><path d="M0-4Q-7-4-7-10Q-1-10 0-4M1-6Q0-13 8-14Q8-8 1-6M0-11Q-7-11-6-18Q0-17 0-11M1-14Q1-21 6-23Q8-17 1-14" fill="{fill}" stroke="#244f43" stroke-width=".36"/><path d="M1-7L6-12M0-5L-5-9M1-15L5-21" stroke="#bdd373" opacity=".58" stroke-width=".47"/></g></g>"##
                    );
                }
            }
            Wind | Rain => {
                let rain = *effect == Rain;
                let (name, count) = if rain { ("rain", 118) } else { ("leaf", 15) };
                for i in 0..count {
                    let x = rng() * width;
                    let y = rng() * height;
                    let size = 0.55 + rng() * 0.8;
                    let _ = write!(
                        out,
                        r#"<g data-weather="{name}" data-drift="{x:.2} {y:.2} {size:.2}" transform="translate({x:.2} {y:.2})">"#
                    );
                    if rain {
                        let _ = write!(
                            out,
                            r##"<path d="M0 0l-1 4" fill="none" stroke="#d8eeff" opacity="{:.2}" stroke-width="{:.2}" stroke-linecap="round"/>"##,
                            size * 0.48,
                            size * 0.24
                        );
                    } else {
                        let color = ["#ebbc50", "#94b452", "#d88540"][i % 3];
                        let _ = write!(
                            out,
                            r##"<path d="M-2 0Q-1-2 2 0Q0 2-2 0" fill="{color}"/><path d="M-2.4 0H1" stroke="#664736" stroke-width=".16"/>"##
                        );
                    }
                    out.push_str("</g>");
                }
            }
            Water => {
                for i in 0..30 {
                    let x = rng() * width;
                    let y = height * (0.61 + rng() * 0.37);
                    let _ = write!(
                        out,
                        r##"<g transform="translate({x:.2} {y:.2})"><path data-weather="ripple" d="M-5 0Q-2-1 1 0T6 0M2 1.2H5" stroke="#cdfbff" fill="none" stroke-linecap="round" stroke-width="{}" opacity=".6"/></g>"##,
                        if i % 3 == 0 { 0.52 } else { 0.28 }
                    );
                }
            }
            // Con el humo dibujado junto a lo que lo produce, la chimenea de ambiente sobra.
            Smoke
                if scene
                    .props
                    .iter()
                    .any(|p| ferimenty_playbook::objects::is_emission(&p.id)) => {}
            Smoke => {
                let x = width * 0.82;
                let y = height * 0.41;
                let _ = write!(
                    out,
                    r##"<g transform="translate({x:.2} {y:.2})"><path d="M-11 10H11V80H-11Z" fill="#aa7561"/><path d="M3 10H11V80H3Z" fill="#734d49"/><path d="M-8 15H-3V22H-8ZM-8 27H-3V34H-8Z" fill="#ffc884"/><path d="M-4 9V0H4V9" fill="#995a46" stroke="#53363a" stroke-width=".7"/><path d="M-12 10L-3 6L12 10V11H-12Z" fill="#693b3c"/><rect x="-5" y="-1" width="10" height="2.4" fill="#583f49"/>"##
                );
                for i in 0..9 {
                    let _ = write!(
                        out,
                        r##"<path data-weather="smoke" transform="translate({} -{})" d="M-4 0Q-6-3-2-4Q0-7 3-4Q7-3 5 0Q4 3 1 2Q-3 4-4 0" fill="#e8e1d6" opacity=".27"/>"##,
                        i,
                        i * 4
                    );
                }
                out.push_str("</g>");
            }
        }
    }
    if let Some(y) = feet.map(|f| f / unit - 5.)
        && scene.bg.local_png.is_none()
        && scene
            .composition
            .as_ref()
            .is_none_or(|c| c.staging.is_none())
    {
        let _ = write!(out, r#"<g transform="translate(0 {y})">"#);
        match scene.bg.scene.as_deref() {
            Some("mar-abierto") if scene.atmosphere.contains(&Water) => {
                let _ = write!(
                    out,
                    r##"<path d="M0 9H{width}V13H0Z" fill="#563c3a"/><path d="M0 0H{width}V10H0Z" fill="#c39061" stroke="#643e36" stroke-width=".6"/><path d="M0 3H{width}M0 6H{width}" stroke="#835339" stroke-width=".5"/>"##
                );
                for x in (8..width as usize).step_by(28) {
                    let _ = write!(
                        out,
                        r##"<g transform="translate({x} 0)"><path d="M0 0L-2 10M0 13V22H4V13" fill="#79513f" stroke="#563c3a" stroke-width=".6"/><ellipse cx="2" cy="22" rx="6" ry=".8" fill="#d6f1ea" opacity=".4"/></g>"##
                    );
                }
            }
            Some("ciudad") if scene.atmosphere.contains(&Smoke) => {
                let _ = write!(
                    out,
                    r##"<path d="M0 0H{width}V{height}H0Z" fill="#455563"/><path d="M0 0H{width}V10H0Z" fill="#84909b"/><path d="M0 1H{width}M0 10H{width}" stroke="#bcc5bd" stroke-width=".7"/>"##
                );
            }
            _ => {}
        }
        out.push_str("</g>");
    }
    out.push_str("</g>");
}
