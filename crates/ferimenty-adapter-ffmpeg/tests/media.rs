//! Pruebas con ffmpeg real: `FERIMENTY_IT_MEDIA=1 cargo test -p ferimenty-adapter-ffmpeg -- --ignored`.

use ferimenty_adapter_ffmpeg::{FfmpegAssembler, FfmpegConfig};
use ferimenty_domain::{AlignedWord, Aspect, CameraMove, CancelToken, FrameSize, TransitionKind};
use ferimenty_ports::{AssembleRequest, ProgressSink, VideoAssembler};
use ferimenty_render_plan::{
    BeatInput, CaptionStyle, ClipFx, MotionInput, PlanInput, SecondImage, build_plan,
};
use ferimenty_testkit::conformance::{assembler as suite, block_on};
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

fn enabled() -> bool {
    std::env::var("FERIMENTY_IT_MEDIA").is_ok_and(|v| v == "1")
}

fn asm() -> FfmpegAssembler {
    FfmpegAssembler::new(FfmpegConfig::default()).expect("ffmpeg con libass")
}

#[ignore = "requiere ffmpeg: FERIMENTY_IT_MEDIA=1"]
#[test]
fn conformance_silence() {
    if enabled() {
        block_on(async { suite::silence_writes_probeable_wav(&asm()).await });
    }
}

#[ignore = "requiere ffmpeg: FERIMENTY_IT_MEDIA=1"]
#[test]
fn conformance_assemble() {
    if enabled() {
        block_on(async { suite::assemble_writes_mp4_and_reports_duration(&asm()).await });
    }
}

#[ignore = "requiere ffmpeg: FERIMENTY_IT_MEDIA=1"]
#[test]
fn conformance_cancelled() {
    if enabled() {
        block_on(async { suite::assemble_cancelled_returns_cancelled(&asm()).await });
    }
}

#[derive(Default)]
struct Rec(Mutex<Vec<(u32, u32)>>);
impl ProgressSink for Rec {
    fn emit(&self, step: u32, total: u32, _m: &str) {
        self.0.lock().unwrap().push((step, total));
    }
}

fn ff(a: &FfmpegAssembler, args: &[&str]) -> String {
    let o = Command::new(a.ffmpeg_path())
        .args(["-y", "-hide_banner", "-loglevel", "error"])
        .args(args)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn frame_md5(a: &FfmpegAssembler, mp4: &Path, t: &str) -> String {
    ff(
        a,
        &[
            "-ss",
            t,
            "-i",
            mp4.to_str().unwrap(),
            "-frames:v",
            "1",
            "-f",
            "md5",
            "-",
        ],
    )
}

fn beat(a: &FfmpegAssembler, dir: &Path, i: usize, dur: f32, text: &str, fx: ClipFx) -> BeatInput {
    let png = dir.join(format!("s{i}.png"));
    let colour = ["0x2b6cb0", "0x2f855a", "0x9b2c2c"][i % 3];
    ff(
        a,
        &[
            "-f",
            "lavfi",
            "-i",
            &format!("color=c={colour}:s=1080x1920"),
            "-frames:v",
            "1",
            png.to_str().unwrap(),
        ],
    );
    let wav = dir.join(format!("b{i}.wav"));
    ff(
        a,
        &[
            "-f",
            "lavfi",
            "-i",
            &format!("sine=f={}:d={dur}:r=24000", 330 + i * 110),
            "-ac",
            "1",
            wav.to_str().unwrap(),
        ],
    );
    let ws: Vec<&str> = text.split_whitespace().collect();
    let step = dur / ws.len() as f32;
    BeatInput {
        tempo: 1.0,
        beat_id: format!("b{i}"),
        png,
        wav,
        png_sha256: format!("png{i}"),
        wav_sha256: format!("wav{i}"),
        audio_duration_s: dur,
        words: ws
            .iter()
            .enumerate()
            .map(|(k, t)| AlignedWord {
                texto: (*t).into(),
                inicio_seg: k as f32 * step,
                fin_seg: (k + 1) as f32 * step,
            })
            .collect(),
        fx,
        second: None,
        motion: None,
        montage: None,
    }
}

fn input(a: &FfmpegAssembler, dir: &Path, parts: u32, subs: bool) -> (PlanInput, f32) {
    let durs = [2.02f32, 1.5, 2.7];
    let fxs = [
        ClipFx {
            movement: CameraMove::PushIn,
            amount: 2,
            transition: TransitionKind::Cut,
            focus: (0.5, 0.55),
        },
        ClipFx {
            movement: CameraMove::PanLeft,
            amount: 1,
            transition: TransitionKind::Fade,
            focus: (0.5, 0.5),
        },
        ClipFx {
            movement: CameraMove::None,
            amount: 1,
            transition: TransitionKind::Whip,
            focus: (0.5, 0.5),
        },
    ];
    let texts = [
        "El hábito dibuja el camino sin que lo notes",
        "cada día suma",
        "y al final todo cambia para siempre",
    ];
    let beats = (0..3)
        .map(|i| beat(a, dir, i, durs[i], texts[i], fxs[i]))
        .collect();
    (
        PlanInput {
            aspect: Aspect::Vertical,
            resolution: None,
            fps: 30,
            beats,
            incluir_subtitulos: subs,
            brand_watermark: false,
            partes_video: parts,
            caption_style: CaptionStyle::default(),
            ass_path: dir.join("captions.ass"),
            fonts_dir: None,
            soundtrack: None,
        },
        durs.iter().sum(),
    )
}

#[ignore = "requiere ffmpeg: FERIMENTY_IT_MEDIA=1"]
#[test]
fn second_png_changes_the_visible_frame_and_preserves_the_audio_in_all_ratios() {
    if !enabled() {
        return;
    }
    block_on(async {
        let assembler = asm();
        let dir = tempfile::tempdir().unwrap();
        let source = || {
            beat(
                &assembler,
                dir.path(),
                0,
                4.0,
                "uno dos tres cuatro cinco seis siete ocho",
                ClipFx::default(),
            )
        };
        let alternate = beat(
            &assembler,
            dir.path(),
            1,
            4.0,
            "uno dos tres cuatro",
            ClipFx::default(),
        );
        let audio_hash = |path: &Path| {
            ff(
                &assembler,
                &[
                    "-i",
                    path.to_str().unwrap(),
                    "-map",
                    "0:a:0",
                    "-c:a",
                    "pcm_s16le",
                    "-f",
                    "md5",
                    "-",
                ],
            )
        };
        let layouts = [
            (Aspect::Vertical, 288, 512),
            (Aspect::Horizontal, 512, 288),
            (Aspect::Square, 256, 256),
            (Aspect::Portrait, 256, 320),
        ];
        for (index, (aspect, ancho, alto)) in layouts.into_iter().enumerate() {
            let plan = |first| {
                build_plan(PlanInput {
                    aspect,
                    resolution: Some(FrameSize { ancho, alto }),
                    fps: 24,
                    beats: vec![first],
                    incluir_subtitulos: false,
                    brand_watermark: false,
                    partes_video: 1,
                    caption_style: CaptionStyle::default(),
                    ass_path: dir.path().join("caption.ass"),
                    fonts_dir: None,
                    soundtrack: None,
                })
                .plan
            };
            let mut split = source();
            split.second = Some(SecondImage {
                cut_sec: 2.0,
                png: alternate.png.clone(),
                png_sha256: alternate.png_sha256.clone(),
                fx: ClipFx::default(),
            });
            let split = plan(split);
            assert_eq!(split.clips.len(), 1);
            assert_eq!(split.clips[0].second.as_ref().unwrap().cut_frame, 48);
            let out = dir.path().join(format!("render/{index}-split.mp4"));
            let baseline = dir.path().join(format!("render/{index}-whole.mp4"));
            for (plan, path) in [(split, &out), (plan(source()), &baseline)] {
                assembler
                    .assemble(
                        AssembleRequest {
                            plan,
                            out_mp4: path.clone(),
                        },
                        &Rec::default(),
                        &CancelToken::new(),
                    )
                    .await
                    .unwrap();
            }
            assert_eq!(audio_hash(&out), audio_hash(&baseline));
            assert_eq!(
                frame_md5(&assembler, &out, "1.7"),
                frame_md5(&assembler, &baseline, "1.7")
            );
            assert_ne!(
                frame_md5(&assembler, &out, "2.2"),
                frame_md5(&assembler, &baseline, "2.2")
            );
            let info = assembler.probe(&out).await.unwrap();
            assert_eq!((info.width, info.height), (Some(ancho), Some(alto)));
            assert!((info.duration_s - 4.0).abs() <= 1.0 / 24.0);
        }
    });
}

#[ignore = "requiere ffmpeg: FERIMENTY_IT_MEDIA=1"]
#[test]
fn three_png_three_wav_to_mp4_with_burned_subtitles() {
    if !enabled() {
        return;
    }
    block_on(async {
        let a = asm();
        let dir = tempfile::tempdir().unwrap();
        let (inp, sum) = input(&a, dir.path(), 1, true);
        let built = build_plan(inp);
        std::fs::write(
            built.plan.ass_path.as_ref().unwrap(),
            built.ass.as_ref().unwrap(),
        )
        .unwrap();
        let out = dir.path().join("renders/video_v1.mp4");
        let rec = Rec::default();
        let r = a
            .assemble(
                AssembleRequest {
                    plan: built.plan.clone(),
                    out_mp4: out.clone(),
                },
                &rec,
                &CancelToken::new(),
            )
            .await
            .unwrap();

        let m = a.probe(&out).await.unwrap();
        println!("probe: {m:?} | esperado {sum}s | reporte {}", r.report);
        assert!(
            (m.duration_s - sum).abs() <= 1.0 / 30.0 + f32::EPSILON,
            "{} vs {sum}",
            m.duration_s
        );
        assert!(m.has_video && m.has_audio, "{m:?}");
        assert_eq!((m.width, m.height), (Some(1080), Some(1920)));
        assert_eq!(r.report["audio_present"], true);
        assert!(r.report["subtitle_events"].as_u64().unwrap() >= 15);
        assert_eq!(rec.0.lock().unwrap().last().copied(), Some((4, 4)));

        // subtítulos quemados: el mismo plan sin .ass da un fotograma distinto
        let mut plain = built.plan.clone();
        plain.ass_path = None;
        let out2 = dir.path().join("plain/video.mp4");
        a.assemble(
            AssembleRequest {
                plan: plain,
                out_mp4: out2.clone(),
            },
            &Rec::default(),
            &CancelToken::new(),
        )
        .await
        .unwrap();
        let plain_duration = a.probe(&out2).await.unwrap().duration_s;
        assert!((plain_duration - sum).abs() <= 1.0 / 30.0 + f32::EPSILON);
        for video in [&out, &out2] {
            let packets = Command::new("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-select_streams",
                    "a",
                    "-show_packets",
                    "-show_entries",
                    "packet=pts",
                    "-of",
                    "json",
                ])
                .arg(video)
                .output()
                .unwrap();
            assert!(packets.status.success());
            let packets: serde_json::Value = serde_json::from_slice(&packets.stdout).unwrap();
            let pts: Vec<_> = packets["packets"]
                .as_array()
                .unwrap()
                .iter()
                .map(|packet| packet["pts"].as_i64().unwrap())
                .collect();
            assert!(pts.len() > 2 && pts.windows(2).all(|p| p[1] - p[0] == 1024));
        }
        assert_ne!(
            frame_md5(&a, &out, "0.8"),
            frame_md5(&a, &out2, "0.8"),
            "el .ass no se quemó"
        );
        assert_eq!(frame_md5(&a, &out2, "0.8"), frame_md5(&a, &out2, "0.8"));
    });
}

#[ignore = "requiere ffmpeg: FERIMENTY_IT_MEDIA=1"]
#[test]
fn parts_split_and_clip_cache_reuse() {
    if !enabled() {
        return;
    }
    block_on(async {
        let a = asm();
        let dir = tempfile::tempdir().unwrap();
        let (inp, sum) = input(&a, dir.path(), 2, true);
        let built = build_plan(inp);
        std::fs::write(
            built.plan.ass_path.as_ref().unwrap(),
            built.ass.as_ref().unwrap(),
        )
        .unwrap();
        let out = dir.path().join("r/video_v2.mp4");
        let r = a
            .assemble(
                AssembleRequest {
                    plan: built.plan.clone(),
                    out_mp4: out.clone(),
                },
                &Rec::default(),
                &CancelToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(r.parts.len(), 2);
        assert!(
            (r.duration_s - sum).abs() <= 2.0 / 30.0 + 0.04,
            "{} vs {sum}",
            r.duration_s
        );
        for p in &r.parts {
            assert!(a.probe(p).await.unwrap().has_audio);
        }
        // segunda pasada: los clips salen de la caché (mismas claves)
        let cached: Vec<_> = std::fs::read_dir(dir.path().join("r/.clips"))
            .unwrap()
            .collect();
        assert_eq!(cached.len(), 3);
        let t = std::time::Instant::now();
        a.assemble(
            AssembleRequest {
                plan: built.plan,
                out_mp4: dir.path().join("r/video_v3.mp4"),
            },
            &Rec::default(),
            &CancelToken::new(),
        )
        .await
        .unwrap();
        println!("segunda pasada (clips en caché): {:?}", t.elapsed());
        assert_eq!(
            std::fs::read_dir(dir.path().join("r/.clips"))
                .unwrap()
                .count(),
            3
        );
    });
}

/// Ensambla con subtítulos con todas las rutas RELATIVAS al cwd y con espacios/apóstrofe/`:`/`[`/`,`.
#[ignore = "requiere ffmpeg: FERIMENTY_IT_MEDIA=1"]
#[test]
fn relative_and_special_paths() {
    if !enabled() {
        return;
    }
    block_on(async {
        let a = asm();
        // carpeta RELATIVA al cwd (el cwd de `cargo test` es la carpeta del crate)
        struct Rm(std::path::PathBuf);
        impl Drop for Rm {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let name = if cfg!(windows) {
            "it's a [dir], x y"
        } else {
            "it's a [dir], x:y"
        };
        let rel = std::path::PathBuf::from(format!("{name} {}", std::process::id()));
        std::fs::create_dir_all(&rel).unwrap();
        let _rm = Rm(rel.clone());
        assert!(rel.is_relative());
        let dir = &rel;
        let (inp, sum) = input(&a, dir, 2, true);
        let built = build_plan(inp);
        std::fs::write(
            built.plan.ass_path.as_ref().unwrap(),
            built.ass.as_ref().unwrap(),
        )
        .unwrap();
        let out = dir.join("out dir/it's v.mp4");
        let r = a
            .assemble(
                AssembleRequest {
                    plan: built.plan.clone(),
                    out_mp4: out,
                },
                &Rec::default(),
                &CancelToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(r.parts.len(), 2);
        assert!((r.duration_s - sum).abs() <= 2.0 / 30.0 + 0.04);
        assert!(r.report["subtitle_events"].as_u64().unwrap() >= 15);
        // silence y probe también con rutas relativas
        let wav = dir.join("sil ence's.wav");
        a.silence(&wav, 0.5).await.unwrap();
        assert!(a.probe(&wav).await.unwrap().has_audio);
    });
}

#[ignore = "requiere ffmpeg: FERIMENTY_IT_MEDIA=1"]
#[test]
fn motion_frames_encode_into_a_clip_that_moves_and_is_cached() {
    if !enabled() {
        return;
    }
    block_on(async {
        let assembler = asm();
        let dir = tempfile::tempdir().unwrap();
        let frames = dir.path().join("frames");
        std::fs::create_dir_all(&frames).unwrap();
        // 2 s de fotogramas que cambian (patrón con reloj propio de la fuente).
        ff(
            &assembler,
            &[
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=360x640:r=30:d=2",
                "-start_number",
                "1",
                "-q:v",
                "3",
                frames.join("f%05d.jpg").to_str().unwrap(),
            ],
        );
        let mut b = beat(
            &assembler,
            dir.path(),
            0,
            2.0,
            "hola mundo",
            ClipFx {
                movement: CameraMove::PushIn,
                amount: 2,
                transition: TransitionKind::Fade,
                focus: (0.5, 0.5),
            },
        );
        b.motion = Some(MotionInput {
            frames_dir: frames.clone(),
            tag: "t1".into(),
        });
        let built = build_plan(PlanInput {
            aspect: Aspect::Vertical,
            resolution: Some(FrameSize {
                ancho: 360,
                alto: 640,
            }),
            fps: 30,
            beats: vec![b],
            incluir_subtitulos: false,
            brand_watermark: false,
            partes_video: 1,
            caption_style: CaptionStyle::default(),
            ass_path: dir.path().join("c.ass"),
            fonts_dir: None,
            soundtrack: None,
        });
        assert_eq!(built.plan.clips[0].camera_move, "none");
        let out = dir.path().join("renders/video.mp4");
        let req = AssembleRequest {
            plan: built.plan,
            out_mp4: out.clone(),
        };
        assert!(!assembler.clip_is_cached(&req, 0).await);
        let rec = Rec::default();
        let res = assembler
            .assemble(req.clone(), &rec, &CancelToken::new())
            .await
            .unwrap();
        assert!((res.duration_s - 2.0).abs() < 0.1, "{}", res.duration_s);
        assert!(assembler.clip_is_cached(&req, 0).await);
        let hash = |t: &str| {
            ff(
                &assembler,
                &[
                    "-ss",
                    t,
                    "-i",
                    out.to_str().unwrap(),
                    "-frames:v",
                    "1",
                    "-f",
                    "md5",
                    "-",
                ],
            )
        };
        assert_ne!(hash("0.6"), hash("1.4"), "el clip animado debe moverse");
    });
}
