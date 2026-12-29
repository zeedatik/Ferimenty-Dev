//! Output the same compact speech object used in automatic v3 scenes.
use serde_json::{Value, json};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 3 {
        return Err("voice_3d audio.wav speaker(0|1) < audio.json".into());
    }
    let speaker: usize = args[2].parse()?;
    if speaker > 1 {
        return Err("speaker must be 0 or 1".into());
    }
    let meta: Value = serde_json::from_reader(std::io::stdin())?;
    let words: Vec<ferimenty_domain::AlignedWord> =
        serde_json::from_value(meta["palabras"].clone())?;
    let (curve, _) = ferimenty_render_plan::voice_curve_3d(
        meta["duracion_real_seg"].as_f64().ok_or("duration")? as f32,
        &std::fs::read(&args[1])?,
        &words,
    )
    .ok_or("no track")?;
    println!("{}", json!({"speaker":speaker,"curve":curve}));
    Ok(())
}
