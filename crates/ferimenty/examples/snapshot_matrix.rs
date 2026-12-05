//! Render a fixed SceneSpec with every public drawing preset in three aspects.
//! Use the shared benchmark lock before running. No LLM is started.

use std::{error::Error, fs, path::PathBuf};

use ferimenty_adapter_capture_chromium::ChromiumCapturer;
use ferimenty_domain::{Aspect, CancelToken, SceneSpec, logic::catalog::CORE_STYLE_PRESETS};
use ferimenty_ports::{CaptureLevel, CaptureRequest, SceneCapturer};
use ferimenty_scene::{AssetCatalog, StyleTokens, compile_to_html_with_title, subject_guard};
use serde_json::{Value, json};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let input = PathBuf::from(args.next().ok_or("falta scene-spec.json")?);
    let out = PathBuf::from(args.next().ok_or("falta el directorio de salida")?);
    let variant = args.next();
    let marker = match variant.as_deref().and_then(|value| value.to_str()) {
        Some("--placeholder") => Some(args.next().ok_or("falta el nombre del sujeto")?),
        Some("--without-content") | None => None,
        Some(_) => return Err("variante desconocida".into()),
    };
    let mut source: Value = serde_json::from_slice(&fs::read(input)?)?;
    if let Some(fields) = source.as_object_mut() {
        fields.remove("_nota");
    }
    let mut spec: SceneSpec = serde_json::from_value(source)?;
    if let Some(subject) = marker {
        subject_guard::placeholder(
            &mut spec,
            &subject.to_string_lossy(),
            "Sujeto sin representación",
        );
    } else if variant
        .as_deref()
        .is_some_and(|value| value == "--without-content")
    {
        subject_guard::placeholder(&mut spec, "", "");
        spec.resolution = None;
    }
    let capturer = ChromiumCapturer::default();
    let assets_dir = out.join("assets");
    fs::create_dir_all(&assets_dir)?;
    let cancel = CancelToken::new();
    let catalog = AssetCatalog::embedded();
    let mut report = Vec::new();
    for preset in CORE_STYLE_PRESETS {
        let style = StyleTokens::load(preset, None)?;
        spec.style_ref = (*preset).into();
        for aspect in [Aspect::Vertical, Aspect::Square, Aspect::Horizontal] {
            spec.aspect = aspect;
            let compiled = compile_to_html_with_title(
                &spec,
                &style,
                catalog,
                aspect.size(),
                variant.is_none(),
            );
            let name = format!("{preset}-{}.png", aspect.ratio().replace(':', "x"));
            let (width, height) = compiled.expected_size;
            let request = CaptureRequest {
                html: compiled.html,
                assets_dir: assets_dir.clone(),
                width,
                height,
                scale: 1,
                out_png: out.join(&name),
                level: CaptureLevel::DomAndPixels,
            };
            let result = capturer.capture(request, &cancel).await?;
            report.push(json!({
                "png": name,
                "preset": preset,
                "aspect": aspect,
                "sha256": result.sha256,
                "issues": result.issues,
                "pixels": result.pixel_metrics
            }));
        }
    }
    fs::write(
        out.join("snapshots.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    Ok(())
}
