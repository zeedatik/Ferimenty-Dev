//! Usage: cargo run -p ferimenty-scene --example image_metrics -- manifest.json

use std::{
    collections::{BTreeMap, btree_map::Entry},
    error::Error,
    fs,
    path::{Path, PathBuf},
};

use ferimenty_domain::{METRICS_VERSION, MetricsReport, RunInfo, RunMetrics};
use ferimenty_scene::image_metrics::{ImageSequence, PngReferences};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    run: RunInfo,
    min_subject_height: Option<f32>,
    sequences: Vec<Vec<Frame>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    id: String,
    png: PathBuf,
    without_subject: Option<PathBuf>,
    without_content: Option<PathBuf>,
}

fn main() -> Result<(), Box<dyn Error>> {
    let manifest_path = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("uso: image_metrics manifest.json")?,
    );
    let manifest: Manifest = serde_json::from_slice(&fs::read(&manifest_path)?)?;
    let directory = manifest_path.parent().unwrap_or(Path::new("."));
    let mut shots = BTreeMap::new();
    for frames in manifest.sequences {
        let mut sequence = ImageSequence::default();
        for frame in frames {
            let Entry::Vacant(shot) = shots.entry(frame.id.clone()) else {
                return Err(format!("id de plano duplicado: {}", frame.id).into());
            };
            let png = fs::read(directory.join(frame.png))?;
            let read =
                |path: Option<PathBuf>| path.map(|p| fs::read(directory.join(p))).transpose();
            let subject = read(frame.without_subject)?;
            let content = read(frame.without_content)?;
            let metrics = sequence
                .measure(
                    &png,
                    PngReferences {
                        without_subject: subject.as_deref(),
                        without_content: content.as_deref(),
                    },
                    manifest.min_subject_height,
                )
                .map_err(|error| format!("{}: {error}", frame.id))?;
            shot.insert(metrics);
        }
    }
    let pairs = shots
        .values()
        .filter_map(|shot| shot.dup_in_window)
        .reduce(|a, b| a + b);
    let totals = RunMetrics {
        dup_in_window: pairs,
        frame_novelty_min: shots
            .values()
            .filter_map(|s| s.frame_novelty)
            .reduce(f32::min),
        sticker_rate: rate(shots.values().filter_map(|s| s.sticker)),
        empty_frame_rate: rate(shots.values().filter_map(|s| s.empty_frame)),
        ..RunMetrics::default()
    };
    let report = MetricsReport {
        metrics_version: METRICS_VERSION,
        run: manifest.run,
        shots,
        totals,
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn rate(values: impl Iterator<Item = bool>) -> Option<f32> {
    let (mut positive, mut measured) = (0u32, 0u32);
    for value in values {
        measured += 1;
        positive += u32::from(value);
    }
    (measured != 0).then(|| positive as f32 / measured as f32)
}
