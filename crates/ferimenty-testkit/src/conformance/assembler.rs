use crate::audio::write_silence_wav;
use ferimenty_domain::{Aspect, CancelToken, FerimentyError, PlanClip, RenderPlan};
use ferimenty_ports::{AssembleRequest, ProgressSink, VideoAssembler};
use image::{ImageBuffer, Rgb};
use std::sync::Mutex;

#[derive(Default)]
struct Recorder(Mutex<Vec<(u32, u32)>>);
impl ProgressSink for Recorder {
    fn emit(&self, step: u32, total: u32, _message: &str) {
        self.0.lock().unwrap().push((step, total));
    }
}

fn plan(dir: &tempfile::TempDir) -> RenderPlan {
    let clips = (1..=2)
        .map(|i| {
            let png = dir.path().join(format!("s0{i}.png"));
            ImageBuffer::from_pixel(108, 192, Rgb([200u8, 190, 170]))
                .save(&png)
                .unwrap();
            let wav = dir.path().join(format!("b0{i}.wav"));
            write_silence_wav(&wav, 1.0).unwrap();
            PlanClip {
                tempo: None,
                beat_id: format!("b0{i}"),
                png,
                wav,
                duration_s: 1.0,
                camera_move: "none".into(),
                camera_amount: 1,
                transition: "cut".into(),
                focus: None,
                cache_key: format!("k{i}"),
                second: None,
                frames_dir: None,
                cut: None,
            }
        })
        .collect();
    RenderPlan {
        resolution: None,
        aspect: Aspect::Vertical,
        fps: 10,
        clips,
        ass_path: None,
        fonts_dir: None,
        clip_ass: Vec::new(),
        parts: vec![vec![0, 1]],
        soundtrack: None,
    }
}

pub async fn silence_writes_probeable_wav(a: &dyn VideoAssembler) {
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("s.wav");
    a.silence(&wav, 1.5).await.unwrap();
    let m = a.probe(&wav).await.unwrap();
    assert!((m.duration_s - 1.5).abs() < 0.1, "{m:?}");
    assert!(m.has_audio && !m.has_video);
}

pub async fn assemble_writes_mp4_and_reports_duration(a: &dyn VideoAssembler) {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("renders/video_v1.mp4");
    let rec = Recorder::default();
    let r = a
        .assemble(
            AssembleRequest {
                plan: plan(&dir),
                out_mp4: out.clone(),
            },
            &rec,
            &CancelToken::new(),
        )
        .await
        .unwrap();
    assert!(out.metadata().unwrap().len() > 0, "MP4 escrito");
    assert!((r.duration_s - 2.0).abs() < 0.5, "{r:?}");
    assert_eq!(r.parts.len(), 1);
    assert!(!rec.0.lock().unwrap().is_empty(), "debe emitir progreso");
    let m = a.probe(&out).await.unwrap();
    assert!(m.has_video);
}

pub async fn assemble_cancelled_returns_cancelled(a: &dyn VideoAssembler) {
    let dir = tempfile::tempdir().unwrap();
    let c = CancelToken::new();
    c.cancel();
    let e = a
        .assemble(
            AssembleRequest {
                plan: plan(&dir),
                out_mp4: dir.path().join("o.mp4"),
            },
            &Recorder::default(),
            &c,
        )
        .await
        .unwrap_err();
    assert_eq!(e, FerimentyError::Cancelled);
}
