//! Herramienta de medición (no forma parte del producto): lee specs JSON de un directorio, aplica
//! la composición determinista (`--compose`) y escribe un HTML por escena más `metricas.json`.
//! Uso: hoja SPECS_DIR OUT_DIR NARRACIONES.json [--compose]

use ferimenty_domain::{Emotion, SceneSpec, ShotScale};
use ferimenty_scene::composition::{self, ComposeContext};
use ferimenty_scene::{AssetCatalog, StyleTokens, compile_to_html};
use serde_json::{Value, json};
use std::fs;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (dir, out, nar) = (&a[1], &a[2], &a[3]);
    let compose = a.iter().any(|x| x == "--compose");
    fs::create_dir_all(out).expect("out");
    let narr: Value =
        serde_json::from_str(&fs::read_to_string(nar).expect("narraciones")).expect("json");
    let st = StyleTokens::load("simple-eficaz", None).expect("estilo");
    let cat = AssetCatalog::embedded();
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("dir")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".json"))
        .collect();
    names.sort();
    let mut prev: Option<SceneSpec> = None;
    let mut all = Vec::new();
    for name in names {
        let key = name.trim_end_matches(".json").to_string();
        let mut spec: SceneSpec =
            serde_json::from_str(&fs::read_to_string(format!("{dir}/{name}")).expect("spec"))
                .expect("spec json");
        let n = narr["narraciones"]
            .as_array()
            .and_then(|v| {
                v.iter()
                    .find(|n| n["id"].as_str().is_some_and(|i| i.starts_with(&key)))
            })
            .cloned()
            .unwrap_or(Value::Null);
        let text = n["texto"].as_str().unwrap_or("").to_string();
        let emotion = match n["emocion"].as_str() {
            Some("tension") => Some(Emotion::Tension),
            Some("humor") => Some(Emotion::Humor),
            Some("revelation") => Some(Emotion::Revelation),
            Some("calm") => Some(Emotion::Calm),
            _ => Some(Emotion::Neutral),
        };
        let form = match n["tipo"].as_str() {
            Some("list") => Some("pasos"),
            _ => None,
        };
        let (w, h) = (1080.0, 1920.0);
        let mut notes = Vec::new();
        if compose {
            spec.bg.scene = if matches!(key.as_str(), "N01" | "N02") {
                spec.bg.scene.clone()
            } else {
                None
            };
            notes = composition::compose(
                &mut spec,
                &st,
                &ComposeContext {
                    shot_hint: None::<ShotScale>,
                    previous: prev.as_ref(),
                    emotion,
                    narration: &text,
                    form,
                    data_point: None,
                },
                w,
                h,
            );
        }
        let (m, warns) = composition::check(&spec, prev.as_ref(), &st, cat, w, h);
        fs::write(
            format!("{out}/{key}.html"),
            compile_to_html(&spec, &st, cat).html,
        )
        .expect("html");
        fs::write(
            format!("{out}/{key}.spec.json"),
            serde_json::to_string_pretty(&spec).unwrap(),
        )
        .expect("spec");
        all.push(json!({
            "id": key, "template": spec.template, "shot": m.shot,
            "hero_h_pct": (m.hero_h_pct * 1000.0).round() / 10.0,
            "hero_w_pct": (m.hero_w_pct * 1000.0).round() / 10.0,
            "hero_area_pct": (m.hero_area_pct * 1000.0).round() / 10.0,
            "max_empty_pct": (m.max_empty_pct * 1000.0).round() / 10.0,
            "errors": ferimenty_scene::validate_spec(&serde_json::to_value(&spec).unwrap(), &ferimenty_domain::StyleConfig::default())
                .errors.iter().map(|e| format!("{} {} {}", e.code, e.path, e.message)).collect::<Vec<_>>(),
            "warnings": warns.iter().map(|w| w.code.clone()).collect::<Vec<_>>(),
            "notes": notes.iter().map(|w| w.message.clone()).collect::<Vec<_>>(),
        }));
        prev = Some(spec);
    }
    fs::write(
        format!("{out}/metricas.json"),
        serde_json::to_string_pretty(&all).unwrap(),
    )
    .expect("m");
}
