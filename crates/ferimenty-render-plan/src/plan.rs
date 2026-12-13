//! Construcción del `RenderPlan` a partir de los beats con audio y escena.

use crate::captions::{CaptionStyle, build_groups, generate_ass};
use crate::fx::ClipFx;
use crate::parts::split_parts;
use crate::timing::{snap_frames, timing_warnings};
use ferimenty_domain::{AlignedWord, Aspect, FrameSize, PlanClip, PlanShot, RenderPlan};
use std::path::PathBuf;

#[derive(Clone)]
pub struct BeatInput {
    pub beat_id: String,
    pub png: PathBuf,
    pub wav: PathBuf,
    pub png_sha256: String,
    pub wav_sha256: String,
    pub audio_duration_s: f32,
    /// Palabras alineadas, tiempos locales al beat.
    pub words: Vec<AlignedWord>,
    pub fx: ClipFx,
    pub second: Option<SecondImage>,
    /// Motor `animated_html`: fotogramas ya capturados (o por capturar) de este beat.
    pub motion: Option<MotionInput>,
}

/// Secuencia de fotogramas de un beat animado (contrato v11).
#[derive(Clone)]
pub struct MotionInput {
    /// Directorio con `f%05d.jpg`.
    pub frames_dir: PathBuf,
    /// `motion_tag` del HTML animado: entra en la clave de caché del clip.
    pub tag: String,
}

#[derive(Clone)]
pub struct SecondImage {
    pub png: PathBuf,
    pub png_sha256: String,
    pub cut_sec: f32,
    pub fx: ClipFx,
}

pub struct PlanInput {
    pub aspect: Aspect,
    pub resolution: Option<FrameSize>,
    pub fps: u32,
    pub beats: Vec<BeatInput>,
    pub incluir_subtitulos: bool,
    /// Marca decidida por el backend, independiente de los subtítulos solicitados.
    pub brand_watermark: bool,
    pub partes_video: u32,
    pub caption_style: CaptionStyle,
    /// Dónde escribirá el llamador el `.ass` (se refleja en `RenderPlan.ass_path`).
    pub ass_path: PathBuf,
    pub fonts_dir: Option<PathBuf>,
}

pub struct BuiltPlan {
    pub plan: RenderPlan,
    /// Contenido del `.ass` que el llamador debe escribir en `plan.ass_path`.
    pub ass: Option<String>,
    pub warnings: Vec<String>,
    pub total_frames: u64,
}

fn key_part(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .take(16)
        .collect()
}

pub fn build_plan(input: PlanInput) -> BuiltPlan {
    let fps = input.fps.max(1);
    let (w, h) = input
        .resolution
        .map_or_else(|| input.aspect.size(), FrameSize::size);
    let secs: Vec<f32> = input.beats.iter().map(|b| b.audio_duration_s).collect();
    let frames = snap_frames(&secs, fps);
    let ids: Vec<String> = input.beats.iter().map(|b| b.beat_id.clone()).collect();
    let warnings = timing_warnings(&ids, &secs);

    let clips: Vec<PlanClip> = input
        .beats
        .iter()
        .zip(&frames)
        .map(|(b, &f)| {
            // Con movimiento, la cámara ya va dentro de los fotogramas: FFmpeg solo encuadra,
            // aplica la transición de entrada y codifica.
            let mut fx = b.fx;
            let motion = b.motion.as_ref().filter(|_| b.second.is_none());
            if motion.is_some() {
                fx.movement = ferimenty_domain::CameraMove::None;
            }
            let b_second = b.second.as_ref();
            let second = b_second.and_then(|shot| {
                let cut_frame = (shot.cut_sec * fps as f32).round() as u32;
                (cut_frame > 0 && cut_frame < f).then(|| PlanShot {
                    png: shot.png.clone(),
                    cut_frame,
                    camera_move: shot.fx.camera_move(),
                    camera_amount: shot.fx.amount,
                    focus: shot.fx.focus_field(),
                })
            });
            let mut suffix = match (&second, &b.second) {
                (Some(out), Some(shot)) => format!(
                    "-{}-{}-{}-{}-{}",
                    out.cut_frame,
                    key_part(&shot.png_sha256),
                    shot.fx.cache_tag(),
                    b.fx.amount,
                    shot.fx.amount
                ),
                _ => String::new(),
            };
            if let Some(m) = motion {
                suffix.push_str(&format!("-m{}", m.tag));
            }
            PlanClip {
                beat_id: b.beat_id.clone(),
                png: b.png.clone(),
                wav: b.wav.clone(),
                duration_s: (f64::from(f) / f64::from(fps)) as f32,
                camera_move: fx.camera_move(),
                camera_amount: fx.amount,
                transition: fx.transition_name(),
                focus: fx.focus_field(),
                // legible y sin hash propio: render-plan no depende de sha2
                cache_key: format!(
                    "{}-{}-{}-{w}x{h}-{fps}-{f}{suffix}",
                    key_part(&b.png_sha256),
                    key_part(&b.wav_sha256),
                    fx.cache_tag()
                ),
                second,
                frames_dir: motion.map(|m| m.frames_dir.clone()),
            }
        })
        .collect();

    let captions = input.incluir_subtitulos && input.beats.iter().any(|b| !b.words.is_empty());
    let ass = if captions || input.brand_watermark {
        let mut offset = 0.0f64;
        let mut spans = Vec::new();
        for (b, &f) in input.beats.iter().zip(&frames) {
            let dur = f64::from(f) / f64::from(fps);
            spans.push((offset, dur, b.words.as_slice()));
            offset += dur;
        }
        let groups = if captions {
            build_groups(&spans, input.caption_style.max_words)
        } else {
            Vec::new()
        };
        let mut track = generate_ass(&groups, (w, h), input.aspect, &input.caption_style);
        if input.brand_watermark {
            crate::captions::append_brand_watermark(&mut track, (w, h), offset);
        }
        Some(track)
    } else {
        None
    };

    let plan = RenderPlan {
        aspect: input.aspect,
        resolution: input.resolution,
        fps,
        clips,
        ass_path: ass.as_ref().map(|_| input.ass_path.clone()),
        fonts_dir: input.fonts_dir,
        parts: split_parts(&frames, input.partes_video),
    };
    BuiltPlan {
        total_frames: frames.iter().map(|&f| u64::from(f)).sum(),
        plan,
        ass,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::captions::count_events;

    fn beat(id: &str, dur: f32, text: &str) -> BeatInput {
        let ws: Vec<&str> = text.split_whitespace().collect();
        let step = dur / ws.len().max(1) as f32;
        BeatInput {
            beat_id: id.into(),
            png: format!("/p/{id}.png").into(),
            wav: format!("/p/{id}.wav").into(),
            png_sha256: format!("ab12{id}").repeat(8),
            wav_sha256: format!("cd34{id}").repeat(8),
            audio_duration_s: dur,
            words: ws
                .iter()
                .enumerate()
                .map(|(i, t)| AlignedWord {
                    texto: (*t).into(),
                    inicio_seg: i as f32 * step,
                    fin_seg: (i + 1) as f32 * step,
                })
                .collect(),
            fx: ClipFx::default(),
            second: None,
            motion: None,
        }
    }

    fn input(beats: Vec<BeatInput>, parts: u32) -> PlanInput {
        PlanInput {
            aspect: Aspect::Vertical,
            resolution: None,
            fps: 30,
            beats,
            incluir_subtitulos: true,
            brand_watermark: false,
            partes_video: parts,
            caption_style: CaptionStyle::default(),
            ass_path: "/p/captions.ass".into(),
            fonts_dir: None,
        }
    }

    #[test]
    fn total_duration_is_sum_of_audios_within_one_frame() {
        let durs = [3.337f32, 4.02, 2.711, 5.5, 3.1];
        let beats = durs
            .iter()
            .enumerate()
            .map(|(i, d)| beat(&format!("b{i}"), *d, "uno dos tres cuatro cinco seis siete"))
            .collect();
        let built = build_plan(input(beats, 1));
        let total: f64 = built
            .plan
            .clips
            .iter()
            .map(|c| f64::from(c.duration_s))
            .sum();
        let exact: f64 = durs.iter().map(|&d| f64::from(d)).sum();
        assert!((total - exact).abs() <= 1.0 / 30.0, "{total} vs {exact}");
        assert_eq!(
            built.total_frames as f64 / 30.0,
            (built.total_frames as f64) / 30.0
        );
    }

    #[test]
    fn plan_has_ass_parts_and_keys() {
        let beats = vec![
            beat("a", 3.0, "hola mundo cruel hoy"),
            beat("b", 3.0, "adiós"),
            beat("c", 3.0, "x y z"),
        ];
        let built = build_plan(input(beats, 2));
        assert_eq!(
            built.plan.ass_path.as_deref(),
            Some(std::path::Path::new("/p/captions.ass"))
        );
        assert!(count_events(built.ass.as_deref().unwrap()) >= 8);
        assert_eq!(built.plan.parts.len(), 2);
        let keys: std::collections::BTreeSet<_> = built
            .plan
            .clips
            .iter()
            .map(|c| c.cache_key.clone())
            .collect();
        assert_eq!(keys.len(), 3, "claves de caché distintas entre sí");
        assert!(built.plan.clips[0].cache_key.contains("1080x1920-30-90"));
    }

    #[test]
    fn motion_clip_drops_ffmpeg_camera_and_keys_the_cache_by_tag() {
        let mut b = beat("a", 2.0, "hola mundo");
        b.fx.movement = ferimenty_domain::CameraMove::PushIn;
        b.fx.transition = ferimenty_domain::TransitionKind::Fade;
        let plain = build_plan(input(vec![b.clone()], 1)).plan.clips.remove(0);
        assert_eq!(plain.camera_move, "push-in");
        assert!(plain.frames_dir.is_none());
        b.motion = Some(MotionInput {
            frames_dir: "/p/frames/a".into(),
            tag: "abc123".into(),
        });
        let animated = build_plan(input(vec![b], 1)).plan.clips.remove(0);
        assert_eq!(animated.camera_move, "none");
        assert_eq!(animated.transition, "fade");
        assert_eq!(
            animated.frames_dir.as_deref(),
            Some(std::path::Path::new("/p/frames/a"))
        );
        assert!(animated.cache_key.ends_with("-mabc123"));
        assert_ne!(plain.cache_key, animated.cache_key);
    }

    #[test]
    fn no_subtitles_when_disabled_or_no_words() {
        let mut i = input(vec![beat("a", 2.0, "hola mundo")], 1);
        i.incluir_subtitulos = false;
        let b = build_plan(i);
        assert!(b.ass.is_none() && b.plan.ass_path.is_none());
        let b = build_plan(input(vec![beat("a", 2.0, "")], 1));
        assert!(b.ass.is_none());
    }

    #[test]
    fn free_brand_sits_in_the_corner_even_with_subtitles_disabled() {
        let mut i = input(vec![beat("a", 2.0, "hola mundo")], 1);
        i.incluir_subtitulos = false;
        i.brand_watermark = true;
        let plan = build_plan(i);
        let ass = plan.ass.unwrap();
        assert_eq!(ass.matches("Ferimenty").count(), 1);
        assert!(ass.contains(r"\an3\pos(")); // esquina inferior derecha, no el centro
        assert!(!ass.contains(r"\an5"));
        assert_eq!(count_events(&ass), 0);
        assert!(plan.plan.ass_path.is_some());
    }

    #[test]
    fn snapshot_plan_json() {
        let beats = vec![beat("b1", 1.0, "hola mundo")];
        let built = build_plan(input(beats, 1));
        let j = serde_json::to_string(&built.plan).unwrap();
        assert_eq!(
            j,
            r#"{"aspect":"9:16","fps":30,"clips":[{"beat_id":"b1","png":"/p/b1.png","wav":"/p/b1.wav","duration_s":1.0,"camera_move":"none","camera_amount":1,"transition":"cut","focus":null,"cache_key":"ab12b1ab12b1ab12-cd34b1cd34b1cd34-none-1080x1920-30-30"}],"ass_path":"/p/captions.ass","fonts_dir":null,"parts":[[0]]}"#
        );
    }
}
