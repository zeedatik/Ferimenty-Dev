//! Vía RGB por tubería con un FFmpeg falso (`/bin/sh`): bytes exactos, fallos, cancelación y caché.
#![cfg(unix)]

use async_trait::async_trait;
use ferimenty_adapter_ffmpeg::{FfmpegAssembler, FfmpegConfig};
use ferimenty_domain::{Aspect, CancelToken, FerimentyError, FrameSize};
use ferimenty_ports::{
    AssembleRequest, FrameSource, ProgressSink, RawClip, RawFrames, VideoAssembler,
};
use ferimenty_render_plan::{BeatInput, CaptionStyle, ClipFx, MotionInput, PlanInput, build_plan};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const FRAME: usize = 64 * 64 * 3;

#[derive(Clone, Copy, PartialEq)]
enum Engine {
    Exact,
    Short,
    Long,
    Fails,
    Hangs,
}

struct Stream {
    left: usize,
    mode: Engine,
    sent: usize,
    aborted: Arc<AtomicBool>,
}

#[async_trait]
impl RawFrames for Stream {
    async fn read(&mut self, buf: &mut [u8]) -> Result<usize, FerimentyError> {
        if self.mode == Engine::Hangs && self.sent >= FRAME {
            std::future::pending::<()>().await;
        }
        let n = buf.len().min(self.left).min(1000);
        buf[..n].fill((self.sent / FRAME) as u8);
        self.left -= n;
        self.sent += n;
        Ok(n)
    }
    async fn finish(&mut self) -> Result<(), FerimentyError> {
        if self.mode == Engine::Fails {
            return Err(FerimentyError::Internal("el motor cayó".into()));
        }
        Ok(())
    }
    async fn abort(&mut self) {
        self.aborted.store(true, Ordering::SeqCst);
    }
}

struct Source {
    mode: Mutex<Engine>,
    opened: Mutex<Vec<usize>>,
    aborted: Arc<AtomicBool>,
    frames: u32,
}

#[async_trait]
impl FrameSource for Source {
    async fn open(&self, index: usize) -> Result<Option<RawClip>, FerimentyError> {
        self.opened.lock().unwrap().push(index);
        let mode = *self.mode.lock().unwrap();
        let exact = FRAME * self.frames as usize;
        let left = match mode {
            Engine::Exact | Engine::Hangs => exact,
            Engine::Short | Engine::Fails => exact / 2 + 7,
            Engine::Long => exact + 1,
        };
        Ok(Some(RawClip {
            width: 64,
            height: 64,
            frames: self.frames,
            stream: Box::new(Stream {
                left,
                mode,
                sent: 0,
                aborted: self.aborted.clone(),
            }),
        }))
    }
}

struct Silent;
impl ProgressSink for Silent {
    fn emit(&self, _: u32, _: u32, _: &str) {}
}

fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Bench {
    dir: tempfile::TempDir,
    assembler: FfmpegAssembler,
    source: Source,
}

fn bench() -> Bench {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().display();
    let ffmpeg = dir.path().join("ffmpeg");
    script(
        &ffmpeg,
        &format!(
            r#"for last; do :; done
case "$*" in
*-filters*) echo " .. subtitles  V->V" ;;
*pipe:0*) echo $$ >> '{d}/pids'
  case "$(cat '{d}/mode' 2>/dev/null)" in
  full) head -c 100 > "$last"; echo "No space left on device" >&2; exit 1 ;;
  early) head -c 10 > /dev/null; echo "entrada cerrada" >&2; exit 0 ;;
  *) exec cat > "$last" ;;
  esac ;;
*blackdetect*) ;;
*) echo x > "$last" ;;
esac
"#
        ),
    );
    let ffprobe = dir.path().join("ffprobe");
    script(
        &ffprobe,
        r#"echo '{"streams":[{"codec_type":"video","width":64,"height":64},{"codec_type":"audio"}],"format":{"duration":"2.0"}}'
"#,
    );
    let assembler = FfmpegAssembler::new(FfmpegConfig {
        ffmpeg: Some(ffmpeg),
        ffprobe: Some(ffprobe),
    })
    .unwrap();
    let source = Source {
        mode: Mutex::new(Engine::Exact),
        opened: Mutex::default(),
        aborted: Arc::default(),
        frames: 30,
    };
    Bench {
        dir,
        assembler,
        source,
    }
}

impl Bench {
    fn request(&self, tags: [&str; 2]) -> AssembleRequest {
        let d = self.dir.path();
        let beats = tags
            .iter()
            .enumerate()
            .map(|(i, tag)| BeatInput {
                tempo: 1.0,
                beat_id: format!("b{i}"),
                png: d.join("s.png"),
                wav: d.join("a.wav"),
                png_sha256: format!("png{i}"),
                wav_sha256: format!("wav{i}"),
                audio_duration_s: 1.0,
                words: vec![],
                second: None,
                montage: None,
                motion: Some(MotionInput {
                    frames_dir: d.join(format!("f{i}")),
                    tag: (*tag).into(),
                }),
                fx: ClipFx::default(),
            })
            .collect();
        let plan = build_plan(PlanInput {
            aspect: Aspect::Vertical,
            resolution: Some(FrameSize {
                ancho: 64,
                alto: 64,
            }),
            fps: 30,
            beats,
            incluir_subtitulos: false,
            brand_watermark: false,
            partes_video: 1,
            caption_style: CaptionStyle::default(),
            ass_path: d.join("c.ass"),
            fonts_dir: None,
            soundtrack: None,
        })
        .plan;
        AssembleRequest {
            plan,
            out_mp4: d.join("renders/video.mp4"),
        }
    }
    async fn run(&self, cancel: &CancelToken) -> Result<serde_json::Value, FerimentyError> {
        self.assembler
            .assemble_raw(self.request(["a", "b"]), &self.source, &Silent, cancel)
            .await
            .map(|r| r.report)
    }
    fn set(&self, engine: Engine, ffmpeg: &str) {
        *self.source.mode.lock().unwrap() = engine;
        self.source.aborted.store(false, Ordering::SeqCst);
        std::fs::write(self.dir.path().join("mode"), ffmpeg).unwrap();
    }
    fn clips(&self) -> Vec<PathBuf> {
        std::fs::read_dir(self.dir.path().join("renders/.clips"))
            .map(|d| d.map(|e| e.unwrap().path()).collect())
            .unwrap_or_default()
    }
    fn assert_nothing_left(&self) {
        assert!(self.clips().is_empty(), "{:?}", self.clips());
        assert!(!self.dir.path().join("renders/video.mp4").exists());
        let pids = std::fs::read_to_string(self.dir.path().join("pids")).unwrap_or_default();
        for pid in pids.split_whitespace() {
            let alive = std::process::Command::new("/bin/kill")
                .args(["-0", pid])
                .stderr(std::process::Stdio::null())
                .status()
                .unwrap()
                .success();
            assert!(!alive, "FFmpeg {pid} sigue vivo");
        }
    }
}

#[tokio::test]
async fn exact_bytes_publish_a_warm_cache_skips_the_engine_and_an_edit_redoes_one() {
    let b = bench();
    b.run(&CancelToken::new()).await.unwrap();
    assert_eq!(*b.source.opened.lock().unwrap(), [0, 1]);
    let clips = b.clips();
    assert_eq!(clips.len(), 2);
    for clip in &clips {
        assert_eq!(std::fs::metadata(clip).unwrap().len(), (FRAME * 30) as u64);
    }
    let report = b.run(&CancelToken::new()).await.unwrap();
    assert_eq!(report["clips_reused"], 2);
    assert_eq!(*b.source.opened.lock().unwrap(), [0, 1], "caché caliente");
    b.assembler
        .assemble_raw(
            b.request(["a", "editada"]),
            &b.source,
            &Silent,
            &CancelToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(*b.source.opened.lock().unwrap(), [0, 1, 1]);
}

#[tokio::test]
async fn wrong_byte_counts_and_engine_failures_publish_nothing() {
    for (engine, expected) in [
        (Engine::Short, "salida RGB inválida"),
        (Engine::Long, "salida RGB inválida"),
        (Engine::Fails, "el motor cayó"),
    ] {
        let b = bench();
        b.set(engine, "");
        let error = b.run(&CancelToken::new()).await.unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
        assert!(b.source.aborted.load(Ordering::SeqCst));
        b.assert_nothing_left();
    }
}

#[tokio::test]
async fn an_ffmpeg_that_stops_early_or_runs_out_of_disk_is_an_error() {
    for (mode, expected) in [
        ("early", "entrada cerrada"),
        ("full", "No space left on device"),
    ] {
        let b = bench();
        b.set(Engine::Exact, mode);
        let error = b.run(&CancelToken::new()).await.unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
        assert!(b.source.aborted.load(Ordering::SeqCst));
        b.assert_nothing_left();
    }
}

#[tokio::test]
async fn a_failed_publish_removes_the_temporary_clip() {
    let b = bench();
    let req = b.request(["a", "b"]);
    b.run(&CancelToken::new()).await.unwrap();
    // Un directorio donde va el clip impide el renombrado.
    let clip = b
        .clips()
        .into_iter()
        .find(|p| p.to_string_lossy().contains("png0"))
        .unwrap();
    std::fs::remove_file(&clip).unwrap();
    std::fs::create_dir(&clip).unwrap();
    assert!(
        b.assembler
            .assemble_raw(req, &b.source, &Silent, &CancelToken::new())
            .await
            .is_err()
    );
    assert!(
        b.clips()
            .iter()
            .all(|p| !p.to_string_lossy().ends_with(".part.mov"))
    );
}

#[tokio::test]
async fn cancelling_mid_shot_stops_both_and_leaves_no_partial_clip() {
    let b = bench();
    b.set(Engine::Hangs, "");
    let cancel = CancelToken::new();
    let (result, ()) = tokio::join!(b.run(&cancel), async {
        while !b.dir.path().join("pids").exists() {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        cancel.cancel();
    });
    assert_eq!(result.unwrap_err(), FerimentyError::Cancelled);
    assert!(b.source.aborted.load(Ordering::SeqCst));
    b.assert_nothing_left();
}

#[tokio::test]
#[ignore = "requires local FFmpeg and ffprobe"]
async fn real_single_clip_warmup_matches_cold_assembly() {
    let b = bench();
    let a = FfmpegAssembler::new(FfmpegConfig::default()).unwrap();
    let mut first = b.request(["a", "b"]);
    first.plan.clips.truncate(1);
    first.plan.parts = vec![vec![0]];
    a.silence(&first.plan.clips[0].wav, 1.0).await.unwrap();
    let stop = CancelToken::new();
    assert!(
        a.cache_raw_clip(&first, &b.source, &Silent, &stop)
            .await
            .unwrap()
    );
    assert!(!first.out_mp4.exists());
    assert!(
        !a.cache_raw_clip(&first, &b.source, &Silent, &stop)
            .await
            .unwrap()
    );
    let report = a
        .assemble_raw(first.clone(), &b.source, &Silent, &stop)
        .await
        .unwrap()
        .report;
    assert_eq!(report["clips_reused"], 1);
    assert_eq!(b.source.opened.lock().unwrap().len(), 1);
    let mut cold = first.clone();
    cold.out_mp4 = b.dir.path().join("cold/video.mp4");
    a.assemble_raw(cold.clone(), &b.source, &Silent, &stop)
        .await
        .unwrap();
    assert_eq!(b.source.opened.lock().unwrap().len(), 2);
    let decode = |path: &Path| {
        let r = std::process::Command::new(a.ffmpeg_path())
            .args(["-v", "error", "-i"])
            .arg(path)
            .args(["-map", "0:v", "-map", "0:a", "-f", "framemd5", "-"])
            .output()
            .unwrap();
        assert!(r.status.success());
        assert!(r.stdout.len() > 1000);
        r.stdout
    };
    assert!(decode(&first.out_mp4) == decode(&cold.out_mp4));
}

#[tokio::test]
#[ignore = "requires local FFmpeg and ffprobe"]
async fn captioned_rgb_stream_copy_keeps_audio_and_invalidates_only_edited_text() {
    let b = bench();
    let a = FfmpegAssembler::new(FfmpegConfig::default()).unwrap();
    let dir = b.dir.path();
    let wav = dir.join("audio.wav");
    a.silence(&wav, 1.).await.unwrap();
    let build = |word: &str, brand: bool| {
        let beats = [word, "Dos"]
            .iter()
            .enumerate()
            .map(|(i, w)| BeatInput {
                tempo: 1.,
                beat_id: format!("b{i}"),
                png: dir.join("unused.png"),
                wav: wav.clone(),
                png_sha256: format!("p{i}"),
                wav_sha256: "audio".into(),
                audio_duration_s: 1.,
                words: vec![ferimenty_domain::AlignedWord {
                    texto: w.to_string(),
                    inicio_seg: 0.,
                    fin_seg: 0.9,
                }],
                second: None,
                montage: None,
                motion: Some(MotionInput {
                    frames_dir: dir.into(),
                    tag: "rgb".into(),
                }),
                fx: ClipFx::default(),
            })
            .collect();
        let built = ferimenty_render_plan::plan::build_rgb_plan(PlanInput {
            aspect: Aspect::Vertical,
            resolution: Some(FrameSize {
                ancho: 256,
                alto: 320,
            }),
            fps: 30,
            beats,
            incluir_subtitulos: true,
            brand_watermark: brand,
            partes_video: 1,
            caption_style: CaptionStyle::default(),
            ass_path: dir.join("all.ass"),
            fonts_dir: None,
            soundtrack: None,
        });
        std::fs::write(dir.join("all.ass"), built.ass.unwrap()).unwrap();
        AssembleRequest {
            plan: built.plan,
            out_mp4: dir.join("movie.mp4"),
        }
    };
    let cancel = CancelToken::new();
    let first = build("Uno", true);
    assert!(first.plan.clip_ass.iter().all(|s| s.contains("Ferimenty")));
    let mut warm = first.clone();
    warm.plan.clips.truncate(1);
    warm.plan.clip_ass.truncate(1);
    warm.plan.parts = vec![vec![0]];
    assert!(
        a.cache_raw_clip(&warm, &b.source, &Silent, &cancel)
            .await
            .unwrap()
    );
    let run = a
        .assemble_raw(first.clone(), &b.source, &Silent, &cancel)
        .await
        .unwrap();
    assert!(run.report["audio_present"] == true && run.report["video_stream_copy"] == true);
    assert_eq!(run.report["clips_reused"], 1);
    assert!((run.duration_s - 2.).abs() < 0.06);
    let decode = || {
        let out = std::process::Command::new(a.ffmpeg_path())
            .args(["-v", "error", "-i"])
            .arg(&first.out_mp4)
            .args(["-an", "-pix_fmt", "gray", "-f", "rawvideo", "-"])
            .output()
            .unwrap();
        assert!(out.status.success());
        assert_eq!(out.stdout.len(), 256 * 320 * 60);
        out.stdout
    };
    let before = decode();
    let edit = build("Tres", true);
    let changed = a
        .assemble_raw(edit, &b.source, &Silent, &cancel)
        .await
        .unwrap();
    assert_eq!(changed.report["clips_reused"], 1);
    let after = decode();
    let mid = 256 * 320 * 30;
    assert!(before[..mid] != after[..mid]);
    assert!(before[mid..] == after[mid..]);
    let plain = build("Tres", false);
    assert!(!a.clip_is_cached(&plain, 1).await);
    assert!(
        std::fs::read_dir(dir.join(".clips")).unwrap().all(|p| p
            .unwrap()
            .path()
            .extension()
            .unwrap()
            != "ass")
    );
}
