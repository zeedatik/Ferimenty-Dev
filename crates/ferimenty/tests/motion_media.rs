//! Motor `animated_html` con Chromium real (contrato v11):
//! `FERIMENTY_IT_MEDIA=1 cargo test -p ferimenty --test motion_media -- --ignored`.
//! Compila una spec real, le añade el runtime de movimiento y comprueba el seek determinista:
//! dos capturas independientes dan los mismos fotogramas y la escena se mueve de verdad.

use ferimenty_adapter_capture_chromium::ChromiumCapturer;
use ferimenty_domain::{CancelToken, SceneSpec};
use ferimenty_ports::{MotionCapturer, MotionRequest, ProgressSink};
use ferimenty_render_plan::{animate_html, motion_for_spec};
use ferimenty_scene::{AssetCatalog, StyleTokens, compile_to_html_at};
use std::path::{Path, PathBuf};

struct Quiet;
impl ProgressSink for Quiet {
    fn emit(&self, _: u32, _: u32, _: &str) {}
}

fn enabled() -> bool {
    std::env::var("FERIMENTY_IT_MEDIA").is_ok_and(|v| v == "1")
}

fn spec() -> SceneSpec {
    let path = format!(
        "{}/../ferimenty-domain/src/model/fixtures/scene_spec_duo.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn hashes(dir: &Path, frames: u32) -> Vec<String> {
    (1..=frames)
        .map(|i| {
            let bytes = std::fs::read(dir.join(format!("f{i:05}.jpg"))).unwrap();
            ferimenty_adapter_capture_chromium::sha256_hex(&bytes)
        })
        .collect()
}

async fn capture(html: &str, dir: PathBuf, frames: u32) -> ferimenty_ports::MotionResult {
    ChromiumCapturer::default()
        .capture_frames(
            MotionRequest {
                scene_3d: None,
                html: html.into(),
                assets_dir: std::env::temp_dir(),
                width: 540,
                height: 960,
                fps: 30,
                frames,
                out_dir: dir,
            },
            &Quiet,
            &CancelToken::new(),
        )
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
async fn seek_is_deterministic_and_the_scene_moves() {
    if !enabled() {
        return;
    }
    let spec = spec();
    let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
    let compiled = compile_to_html_at(&spec, &tokens, AssetCatalog::embedded(), (540, 960));
    let frames = 45;
    let html = animate_html(
        &compiled.html,
        &motion_for_spec(&spec, frames as f32 / 30.0, None),
    );
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let first = capture(&html, a.path().to_path_buf(), frames).await;
    let second = capture(&html, b.path().to_path_buf(), frames).await;
    assert_eq!(hashes(a.path(), frames), hashes(b.path(), frames));
    assert_eq!(first.first_sha256, second.first_sha256);
    assert!(
        first.distinct_frames >= frames / 2,
        "solo {} fotogramas distintos de {frames}",
        first.distinct_frames
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
async fn html_without_the_runtime_is_rejected() {
    if !enabled() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let err = ChromiumCapturer::default()
        .capture_frames(
            MotionRequest {
                scene_3d: None,
                html: "<html><body>sin runtime</body></html>".into(),
                assets_dir: std::env::temp_dir(),
                width: 270,
                height: 480,
                fps: 30,
                frames: 3,
                out_dir: dir.path().to_path_buf(),
            },
            &Quiet,
            &CancelToken::new(),
        )
        .await
        .unwrap_err();
    assert!(err.to_string().contains("runtime"), "{err}");
}

/// Dibujo de la IA con pistas: un diablo entra por la izquierda, una carta gira y una línea se dibuja sola.
/// Con Chromium real comprueba que las piezas SE MUEVEN (no solo aparecen) y que el seek es determinista.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
async fn art_tracks_move_pieces_across_the_scene_deterministically() {
    if !enabled() {
        return;
    }
    let mut spec = spec();
    let filler = r##"<circle cx="30" cy="30" r="4" fill="#ffffff" opacity=".4"/>"##.repeat(30);
    let svg = format!(
        r##"<svg viewBox="0 0 540 960"><rect width="540" height="960" fill="#241d33"/>{filler}<g id="diablo"><rect x="170" y="380" width="200" height="260" rx="30" fill="#c0392b"/><circle cx="270" cy="360" r="70" fill="#e74c3c"/></g><g id="carta"><rect x="400" y="700" width="90" height="130" fill="#f5f0e1"/></g><path id="raya" d="M60 880 L480 880" stroke="#ffd23f" stroke-width="12" fill="none"/></svg>"##
    );
    let clean = ferimenty_scene::sanitize_art(&svg, (540, 960)).expect("dibujo válido");
    let motion: ferimenty_domain::ArtMotion = serde_json::from_value(serde_json::json!({
        "entrance": "none",
        "tracks": [
            {"target": "diablo", "ease": "back", "keys": [{"t": 0, "x": -600}, {"t": 0.5, "x": 0}]},
            {"target": "carta", "ease": "linear", "repeat": 2, "keys": [{"t": 0, "r": 0}, {"t": 1, "r": 90}]},
            {"target": "raya", "ease": "out", "keys": [{"t": 0, "d": 0}, {"t": 0.8, "d": 1}]}
        ]
    }))
    .unwrap();
    ferimenty_scene::check_art_motion(&clean.svg, &clean.viewbox, &motion).expect("pistas válidas");
    spec.art = Some(ferimenty_domain::SceneArt {
        viewbox: clean.viewbox,
        svg: clean.svg,
        motion: Some(motion),
    });
    let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
    let compiled = compile_to_html_at(&spec, &tokens, AssetCatalog::embedded(), (540, 960));
    let frames = 45;
    let html = animate_html(
        &compiled.html,
        &motion_for_spec(&spec, frames as f32 / 30.0, None),
    );
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let first = capture(&html, a.path().to_path_buf(), frames).await;
    let _ = capture(&html, b.path().to_path_buf(), frames).await;
    assert_eq!(hashes(a.path(), frames), hashes(b.path(), frames));
    assert!(
        first.distinct_frames >= frames / 2,
        "solo {} fotogramas distintos de {frames}",
        first.distinct_frames
    );
    if let Ok(out) = std::env::var("FERIMENTY_IT_OUT") {
        for n in [1, 8, 15, 22, 30, 45] {
            let _ = std::fs::copy(
                a.path().join(format!("f{n:05}.jpg")),
                Path::new(&out).join(format!("art-{n:02}.jpg")),
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
async fn preview_measures_interpolated_contact_in_canvas_coordinates() {
    if !enabled() {
        return;
    }
    let mut spec = spec();
    let svg = format!(
        r##"<svg viewBox="0 0 540 960"><g id="actor" transform="translate(50 30) scale(2)"><g id="hand"><circle r="10" fill="#ffffff"/></g><g id="sleeve"><circle r="5" fill="#cccccc"/></g></g><g id="second"><g id="prop"><rect width="10" height="10" fill="#aaaaaa"/></g></g>{}</svg>"##,
        r##"<circle cx="50" cy="50" r="2" fill="#fff"/>"##.repeat(32)
    );
    let clean = ferimenty_scene::sanitize_art(&svg, (540, 960)).unwrap();
    let motion=serde_json::from_value(serde_json::json!({"tracks":[
        {"target":"actor","ease":"linear","keys":[{"t":0},{"t":1,"y":100}]},
        {"target":"prop","ease":"linear","keys":[{"t":0,"x":50,"y":30},{"t":0.5,"x":90,"y":80},{"t":1,"x":50,"y":130}]}
    ]})).unwrap();
    spec.art = Some(ferimenty_domain::SceneArt {
        svg: clean.svg,
        viewbox: clean.viewbox,
        motion: Some(motion),
    });
    let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
    let compiled = compile_to_html_at(&spec, &tokens, AssetCatalog::embedded(), (540, 960));
    let probe = |target: &str| ferimenty_ports::ContactProbe {
        source: "hand".into(),
        target: target.into(),
        source_xy: [0.0, 0.0],
        target_xy: [0.0, 0.0],
        interval: [0.0, 1.0],
        max_px: 5.0,
    };
    let actor = |root: &str, part: &str| ferimenty_ports::ActorProbe {
        root: root.into(),
        identity: "same".into(),
        parts: vec![part.into()],
        reflection: false,
    };
    let out = ChromiumCapturer::default()
        .preview_motion(ferimenty_ports::MotionPreviewRequest {
            html: animate_html(&compiled.html, &motion_for_spec(&spec, 1.0, None)),
            assets_dir: std::env::temp_dir(),
            size: (540, 960),
            fps: 30,
            frames: 30,
            max_px: 320,
            samples: vec![0, 15, 29],
            actors: vec![actor("actor", "hand"), actor("second", "prop")],
            contacts: vec![probe("sleeve"), probe("prop"), probe("absent")],
        })
        .await
        .unwrap();
    let cast = &out.report["actors"];
    assert_eq!(
        cast[0]["warnings"],
        serde_json::json!(["CAST_CLONE", "RIGID_ACTION"]),
        "{cast}"
    );
    assert_eq!(cast[1]["moved"], serde_json::json!(["prop"]));
    let c = &out.report["contacts"];
    assert_eq!(c[0]["code"], "WITHIN_TOLERANCE", "{c}");
    assert_eq!(c[1]["code"], "MISSED_CONTACT", "{c}");
    assert_eq!(c[1]["checked"], 30);
    assert_eq!(c[1]["first_loss"], 2);
    assert_eq!(c[1]["peak_frame"], 15);
    assert_eq!(c[2]["code"], "UNRESOLVED_ANCHOR");
    assert_eq!(out.frames.len(), 3);
    assert_ne!(out.frames[0], out.frames[1]);
    assert!(out.frames.iter().all(|f| f.starts_with(&[0xff, 0xd8])));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "lanza el navegador; FERIMENTY_IT_MEDIA=1"]
async fn cinematic_png_is_visible_in_chromium() {
    if !enabled() {
        return;
    }
    let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
    let mut hashes = Vec::new();
    for layer in [
        "",
        r#"<image width="200" height="200" href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAEElEQVR4AQEFAPr/AP8AAIAEgQGAGS+FsAAAAABJRU5ErkJggg=="/>"#,
    ] {
        let mut spec = spec();
        let raw = format!(
            r##"<svg viewBox="0 0 540 960"><rect width="540" height="960" fill="#000000"/><g id="portrait" transform="translate(100 300)">{layer}</g></svg>"##
        );
        let clean = ferimenty_scene::sanitize_art_for(&raw, (540, 960), true).unwrap();
        spec.art = Some(ferimenty_domain::SceneArt {
            viewbox: clean.viewbox,
            svg: clean.svg,
            motion: Some(
                serde_json::from_value(serde_json::json!({"entrance":"none","tracks":[]})).unwrap(),
            ),
        });
        let compiled = compile_to_html_at(&spec, &tokens, AssetCatalog::embedded(), (540, 960));
        assert_eq!(compiled.html.contains("img-src data:"), !layer.is_empty());
        let html = animate_html(&compiled.html, &motion_for_spec(&spec, 1.0, None));
        let dir = tempfile::tempdir().unwrap();
        hashes.push(
            capture(&html, dir.path().to_path_buf(), 1)
                .await
                .first_sha256,
        );
    }
    assert_ne!(hashes[0], hashes[1], "Chromium omitió el PNG");
}

/// Repite una prueba local de tres tomas sin tocar los proyectos de la aplicación.
/// El directorio contiene scene.json (defs y scenes), 0.wav, 1.wav y 2.wav.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requiere FERIMENTY_THREE_SHOTS con dibujos y audio locales"]
async fn render_three_shots() {
    use ferimenty_adapter_ffmpeg::{FfmpegAssembler, FfmpegConfig};
    use ferimenty_domain::{Aspect, CameraMove, FrameSize, TransitionKind};
    use ferimenty_ports::{AssembleRequest, VideoAssembler};
    use ferimenty_render_plan::{
        BeatInput, CaptionStyle, ClipFx, MotionInput, PlanInput, build_plan, motion_tag,
    };
    let Ok(dir) = std::env::var("FERIMENTY_THREE_SHOTS") else {
        return;
    };
    let dir = PathBuf::from(dir).canonicalize().unwrap();
    let raw: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("scene.json")).unwrap()).unwrap();
    let defs = ferimenty_scene::sanitize_assets_for(raw["defs"].as_str().unwrap(), true).unwrap();
    let assets = ferimenty_scene::split_assets(&defs);
    let mut beats = vec![];
    let size = (1920, 1080);
    let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
    let cache = tempfile::tempdir().unwrap();
    for (i, count) in [117, 116, 133].into_iter().enumerate() {
        let item = &raw["scenes"][i];
        let mut sc = spec();
        sc.aspect = Aspect::Horizontal;
        sc.camera.movement = CameraMove::None;
        let clean =
            ferimenty_scene::sanitize_art_for(item["svg"].as_str().unwrap(), size, true).unwrap();
        let svg = ferimenty_scene::expand_assets(
            &clean.svg,
            &assets,
            ferimenty_scene::CINE_EXPANDED_MAX_BYTES,
        )
        .unwrap();
        let stored = ferimenty_scene::sanitize_art_stored_for(
            &format!("<svg viewBox=\"{}\">{svg}</svg>", clean.viewbox),
            size,
            true,
        )
        .unwrap();
        let motion = serde_json::from_value(item["motion"].clone()).unwrap();
        ferimenty_scene::check_art_motion_for(&stored.svg, &stored.viewbox, &motion, true).unwrap();
        sc.art = Some(ferimenty_domain::SceneArt {
            svg: stored.svg,
            viewbox: stored.viewbox,
            motion: Some(motion),
        });
        let spec_file = dir.join(format!("spec-{i}.json"));
        std::fs::write(&spec_file, serde_json::to_vec(&sc).unwrap()).unwrap();
        let reopened: SceneSpec =
            serde_json::from_slice(&std::fs::read(&spec_file).unwrap()).unwrap();
        assert_eq!(sc, reopened);
        let dur = count as f32 / 30.0;
        let compiled = compile_to_html_at(&reopened, &tokens, AssetCatalog::embedded(), size);
        assert!(!compiled.html.contains("class=\"t\""));
        let html = animate_html(&compiled.html, &motion_for_spec(&reopened, dur, None));
        let tag = motion_tag(&html, size, 30);
        let frames_dir = cache.path().join(format!("s{i}"));
        let result = ChromiumCapturer::default()
            .capture_frames(
                MotionRequest {
                    scene_3d: None,
                    html,
                    assets_dir: dir.clone(),
                    width: size.0,
                    height: size.1,
                    fps: 30,
                    frames: count,
                    out_dir: frames_dir.clone(),
                },
                &Quiet,
                &CancelToken::new(),
            )
            .await
            .unwrap();
        println!(
            "shot {i}: {} distinct, {} bytes",
            result.distinct_frames,
            std::fs::metadata(spec_file).unwrap().len()
        );
        assert!(result.distinct_frames > count / 2);
        let wav = dir.join(format!("{i}.wav"));
        beats.push(BeatInput {
            tempo: 1.0,
            beat_id: format!("b{i}"),
            png: frames_dir.join("f00001.jpg"),
            png_sha256: result.first_sha256,
            wav_sha256: ferimenty_domain::logic::hash::sha256_hex(&std::fs::read(&wav).unwrap()),
            wav,
            audio_duration_s: dur,
            words: vec![],
            fx: ClipFx {
                movement: CameraMove::None,
                amount: 1,
                transition: TransitionKind::Cut,
                focus: (0.5, 0.5),
            },
            second: None,
            montage: None,
            motion: Some(MotionInput { frames_dir, tag }),
        });
    }
    let built = build_plan(PlanInput {
        aspect: Aspect::Horizontal,
        resolution: Some(FrameSize {
            ancho: 1920,
            alto: 1080,
        }),
        fps: 30,
        beats,
        incluir_subtitulos: false,
        brand_watermark: false,
        partes_video: 1,
        caption_style: CaptionStyle::default(),
        ass_path: dir.join("titles.ass"),
        fonts_dir: None,
        soundtrack: None,
    });
    let result = FfmpegAssembler::new(FfmpegConfig::default())
        .unwrap()
        .assemble(
            AssembleRequest {
                plan: built.plan,
                out_mp4: dir.join("renders/video.mp4"),
            },
            &Quiet,
            &CancelToken::new(),
        )
        .await
        .unwrap();
    assert!((result.duration_s - 12.2).abs() < 0.08);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "Chromium real, FERIMENTY_IT_MEDIA=1"]
async fn rig_solves_reach_and_reports_visible_overlaps() {
    if !enabled() {
        return;
    }
    let raw = r##"<svg viewBox="0 0 540 960"><g id="a" transform="translate(10 10)">
        <g id="face"><rect x="0" y="0" width="520" height="900" fill="#b86"/></g>
        <g id="upper"><rect width="95" height="8" fill="#ccc"/></g>
        <g id="lower"><rect width="80" height="8" fill="#444"/></g>
        <g id="hand"><circle r="5" fill="#fff"/></g></g>
        <g id="goal" transform="translate(160 300)"><circle r="6" fill="#aaa"/></g>
        <g id="b"><use id="face2" href="#head" x="300" y="300"/></g>
        <g id="c"><use id="face3" href="#head" x="380" y="300"/></g>
        <defs><circle id="head" r="15" fill="#bbb"/></defs>
        </svg>"##;
    let clean = ferimenty_scene::sanitize_art_for(raw, (540, 960), true).unwrap();
    let motion:ferimenty_domain::ArtMotion=serde_json::from_value(serde_json::json!({
        "tracks":[{"target":"goal","ease":"linear","keys":[{"t":0},{"t":0.5,"x":50,"y":15},{"t":1,"x":240}]}],
        "rig":{
            "arms":[{"upper":"upper","lower":"lower","hand":"hand","goal":"goal","goal_xy":[0,0],"shoulder":[85,290],"lengths":[95,80],"bend":1}],
            "actors":[{"root":"a","face":"face","identity":"ana","parts":["hand"]},
                {"root":"b","face":"face2","identity":"juan","parts":["face2"]},
                {"root":"c","face":"face3","identity":"paco","parts":["face3"]}],
            "contacts":[{"source":"hand","target":"goal","source_xy":[0,0],"target_xy":[0,0],"interval":[0,0.5],"max_px":0.2,"kind":"grip"}]
        }
    })).unwrap();
    ferimenty_scene::check_art_motion_for(&clean.svg, &clean.viewbox, &motion, true).unwrap();
    let mut sc = spec();
    sc.art = Some(ferimenty_domain::SceneArt {
        svg: clean.svg,
        viewbox: clean.viewbox,
        motion: Some(motion),
    });
    let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
    let compiled = ferimenty_scene::compile_to_html_with_title(
        &sc,
        &tokens,
        AssetCatalog::embedded(),
        (540, 960),
        true,
    );
    let html = animate_html(&compiled.html, &motion_for_spec(&sc, 1.0, None));
    let out = ChromiumCapturer::default()
        .preview_motion(ferimenty_ports::MotionPreviewRequest {
            html,
            assets_dir: std::env::temp_dir(),
            size: (540, 960),
            fps: 30,
            frames: 30,
            max_px: 270,
            samples: vec![0, 15, 29, 0],
            contacts: vec![],
            actors: vec![],
        })
        .await
        .unwrap();
    println!("{}", out.report);
    let contacts = &out.report["contacts"];
    assert_eq!(contacts[0]["code"], "WITHIN_TOLERANCE");
    assert_eq!(contacts[1]["code"], "OUT_OF_REACH");
    assert_eq!(contacts[2]["code"], "WITHIN_TOLERANCE");
    assert_eq!(out.report["actors"][0]["warnings"][0], "TEXT_COLLISION");
    assert_eq!(out.report["actors"][1]["warnings"][0], "CAST_CLONE");
    if let Ok(dir) = std::env::var("FERIMENTY_RIG_OUT") {
        for (i, f) in out.frames.iter().enumerate() {
            std::fs::write(Path::new(&dir).join(format!("frame{i}.jpg")), f).unwrap();
        }
    }
    assert_eq!(
        ferimenty_adapter_capture_chromium::sha256_hex(&out.frames[0]),
        ferimenty_adapter_capture_chromium::sha256_hex(&out.frames[3])
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requiere Chromium y FERIMENTY_IT_MEDIA=1"]
async fn local_performance() {
    if !enabled() {
        return;
    }
    use ferimenty_domain::{CameraMove, Garment, PropRef, Staging::*};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pruebas/movimiento-local");
    let comic = std::env::var("FERIMENTY_IT_COMIC").is_ok_and(|v| v == "1");
    let root = if comic { root.join("comic") } else { root };
    let frames = 90;
    for (name, stage) in [
        ("saludo", None),
        ("dialogo", Some(Conversation)),
        ("entrega", Some(Handoff)),
        ("abrazo", Some(Embrace)),
        ("marcha", None),
    ] {
        let mut scene: SceneSpec = serde_json::from_str(if stage.is_none() {
            include_str!("../../../bench/fidelidad/iluminacion/P01.json")
        } else {
            include_str!("../../../bench/fidelidad/iluminacion/P02.json")
        })
        .unwrap();
        scene.composition.as_mut().unwrap().staging = stage;
        scene.motion = None;
        scene.camera.movement = CameraMove::None;
        for (i, actor) in scene.cast.iter_mut().enumerate() {
            actor.look.as_mut().unwrap().garment = Some(if i == 0 {
                Garment::Coat
            } else {
                Garment::Shirt
            });
            actor.expression = "happy".into();
            if name == "marcha" {
                actor.pose = "marcha".into();
            }
        }
        if stage == Some(Handoff) {
            scene.props.push(PropRef {
                id: "ic-mail".into(),
                slot: "below-right".into(),
                tint: Some("rojo".into()),
                count: None,
                size: None,
                faces: None,
            });
        }
        if comic {
            scene.style_ref = "comic-warm".into();
        }
        let tokens = StyleTokens::load(&scene.style_ref, None).unwrap();
        let page = ferimenty_scene::compile_to_html_with_title(
            &scene,
            &tokens,
            AssetCatalog::embedded(),
            (540, 960),
            false,
        );
        let html = animate_html(&page.html, &motion_for_spec(&scene, 3., None));
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let result = capture(&html, dir.clone(), frames).await;
        println!("{name}: {} / {frames}", result.distinct_frames);
        assert!(result.distinct_frames > frames / 2);
        if stage == Some(Handoff) {
            let other = tempfile::tempdir().unwrap();
            capture(&html, other.path().to_owned(), frames).await;
            assert_eq!(hashes(&dir, frames), hashes(other.path(), frames));
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requiere Chromium y FERIMENTY_IT_MEDIA=1"]
async fn voice_and_travel() {
    if !enabled() {
        return;
    }
    use ferimenty_domain::{AlignedWord, CameraMove, Emotion, PropRef, ShotScale, Staging};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pruebas/voz-recorrido");
    let wav = std::env::var_os("FERIMENTY_TEST_WAV")
        .map(|p| std::fs::read(p).unwrap())
        .unwrap_or_default();
    let words: Vec<_> = [
        ("Hola", 0., 0.35),
        ("Cómo", 0.67, 1.01),
        ("estás", 1.01, 1.48),
        ("Muy", 2.05, 2.28),
        ("bien", 2.28, 2.65),
        ("gracias", 2.86, 3.52),
    ]
    .into_iter()
    .map(|(text, start, end)| AlignedWord {
        texto: text.into(),
        inicio_seg: start,
        fin_seg: end,
    })
    .collect();
    for name in ["dialogo", "sendero", "marcha", "entrando"] {
        let mut s: SceneSpec = serde_json::from_str(if name == "dialogo" {
            include_str!("../../../bench/fidelidad/iluminacion/P02.json")
        } else {
            include_str!("../../../bench/fidelidad/iluminacion/P01.json")
        })
        .unwrap();
        s.camera.movement = CameraMove::None;
        s.motion = None;
        if name == "dialogo" {
            s.composition.as_mut().unwrap().staging = Some(Staging::Conversation);
        } else {
            s.cast[0].pose = if name == "sendero" { "marcha" } else { name }.into();
            s.composition.as_mut().unwrap().shot = ShotScale::General;
            if name == "entrando" {
                s.bg.scene = Some("habitacion".into());
            } else if name == "marcha" {
                s.bg.scene = Some("calle".into());
                s.props.push(PropRef {
                    id: "ic-bike".into(),
                    slot: "below-right".into(),
                    tint: None,
                    count: None,
                    size: None,
                    faces: None,
                });
            }
        }
        let tokens = StyleTokens::load(&s.style_ref, None).unwrap();
        let page = ferimenty_scene::compile_to_html_with_title(
            &s,
            &tokens,
            AssetCatalog::embedded(),
            (540, 960),
            false,
        );
        let mut plan = motion_for_spec(&s, 4., None);
        if name == "dialogo" {
            plan.sync_voice(&wav, &words, Emotion::Humor);
        }
        if name == "marcha" {
            assert!(page.html.contains("data-obstacle="));
        }
        let html = animate_html(&page.html, &plan);
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("escena.html"), &html).unwrap();
        let result = capture(&html, dir, 120).await;
        println!("{name}: {} / 120", result.distinct_frames);
        assert!(result.distinct_frames > 90);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requiere Chromium y FERIMENTY_IT_MEDIA=1"]
async fn acting_and_contacts() {
    if !enabled() {
        return;
    }
    use ferimenty_domain::{CameraMove, PropRef, ShotScale, Staging::*};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pruebas/gestos-contactos");
    let comic = std::env::var("FERIMENTY_IT_COMIC").is_ok_and(|v| v == "1");
    let root = if comic { root.join("comic") } else { root };
    for (name, emotion, stage) in [
        ("sonrisa", "happy", None),
        ("sorpresa", "surprised", None),
        ("tristeza", "sad", None),
        ("miedo", "scared", None),
        ("puerta", "surprised", Some(OpenDoor)),
        ("silla", "relieved", Some(SitDown)),
        ("recoger", "happy", Some(PickUp)),
        ("escalera", "determined", Some(ClimbStairs)),
        ("martillo", "determined", Some(Hammer)),
    ] {
        let mut scene: SceneSpec = serde_json::from_str(include_str!(
            "../../../bench/fidelidad/iluminacion/P01.json"
        ))
        .unwrap();
        if comic {
            scene.style_ref = "comic-warm".into();
            scene.bg.token = "arcilla".into();
        }
        scene.motion = None;
        scene.bg.scene = Some("habitacion".into());
        scene.camera.movement = CameraMove::None;
        let actor = &mut scene.cast[0];
        actor.expression = emotion.into();
        actor.pose = "front".into();
        actor.outfit = None;
        let comp = scene.composition.as_mut().unwrap();
        comp.staging = stage;
        comp.shot = if stage.is_some() {
            ShotScale::General
        } else {
            ShotScale::PrimerPlano
        };
        if stage == Some(PickUp) {
            scene.props.push(PropRef {
                id: "ic-gift".into(),
                slot: "below-right".into(),
                tint: Some("rojo".into()),
                count: None,
                size: None,
                faces: None,
            });
        }
        let tokens = StyleTokens::load(&scene.style_ref, None).unwrap();
        let page = ferimenty_scene::compile_to_html_with_title(
            &scene,
            &tokens,
            AssetCatalog::embedded(),
            (540, 960),
            false,
        );
        let frames = if stage.is_some() { 90 } else { 45 };
        let plan = motion_for_spec(&scene, frames as f32 / 30., None);
        let html = animate_html(&page.html, &plan);
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("escena.html"), &html).unwrap();
        let result = capture(&html, dir, frames).await;
        println!("{name}: {} / {frames}", result.distinct_frames);
        assert!(result.distinct_frames > frames / 2);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requiere Chromium y FERIMENTY_IT_MEDIA=1"]
async fn light_and_cuts() {
    if !enabled() {
        return;
    }
    use ferimenty_domain::{CameraMove, PropRef, ShotScale, Staging};
    use ferimenty_render_plan::continuity::{Shot, link_shots};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pruebas/luz-continuidad");
    let comic = std::env::var("FERIMENTY_IT_COMIC").is_ok_and(|v| v == "1");
    let root = if comic { root.join("comic") } else { root };
    let mut base: SceneSpec = serde_json::from_str(include_str!(
        "../../../bench/fidelidad/iluminacion/P01.json"
    ))
    .unwrap();
    if comic {
        base.style_ref = "comic-warm".into();
        base.bg.token = "arcilla".into();
    }
    base.camera.movement = CameraMove::None;
    base.motion = None;
    base.composition.as_mut().unwrap().shot = ShotScale::General;
    base.cast[0].pose = "marcha".into();
    base.cast[0].expression = "happy".into();
    let mut walk = base.clone();
    walk.cast[0].expression = "neutral".into();
    let mut rest = walk.clone();
    rest.bg.scene = Some("habitacion".into());
    rest.cast[0].pose = "front".into();
    let mut gift = rest.clone();
    gift.cast[0].expression = "happy".into();
    gift.composition.as_mut().unwrap().staging = Some(Staging::PickUp);
    gift.props.push(PropRef {
        id: "ic-gift".into(),
        slot: "below-right".into(),
        tint: Some("rojo".into()),
        count: None,
        size: None,
        faces: None,
    });
    let mut door = rest.clone();
    door.composition.as_mut().unwrap().staging = Some(Staging::OpenDoor);
    let scenes = [base, walk, gift, rest, door];
    let shots: Vec<_> = scenes
        .iter()
        .map(|scene| {
            Some(Shot {
                scene,
                names: &[],
                seconds: 2.,
            })
        })
        .collect();
    let cuts = link_shots(&shots);
    let tokens = StyleTokens::load(&scenes[0].style_ref, None).unwrap();
    for (i, name) in ["camino1", "camino2", "regalo1", "regalo2", "puerta"]
        .iter()
        .enumerate()
    {
        let cut = &cuts[i];
        assert_eq!(cut.source(), [0, 0, 2, 2, 4][i]);
        let mut s = scenes[i].clone();
        cut.apply(&scenes[cut.source()], &mut s);
        let page = ferimenty_scene::compile_to_html_with_title(
            &s,
            &tokens,
            AssetCatalog::embedded(),
            (540, 960),
            false,
        );
        let mut plan = motion_for_spec(&s, 2., None);
        cut.time(&mut plan);
        let html = animate_html(&page.html, &plan);
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("escena.html"), &html).unwrap();
        let result = capture(&html, dir, 60).await;
        println!("{name}: {} / 60", result.distinct_frames);
        assert!(result.distinct_frames > 30);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requiere Chromium y FERIMENTY_IT_MEDIA=1"]
async fn perspective_and_atmosphere() {
    if !enabled() {
        return;
    }
    use ferimenty_domain::{AmbientEffect::*, CameraMove, FigureView::*, ShotScale, ViewAngle::*};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pruebas/perspectiva-ambiente");
    let comic = std::env::var("FERIMENTY_IT_COMIC").is_ok_and(|v| v == "1");
    let root = if comic { root.join("comic") } else { root };
    for (name, view, angle, place, pose, weather) in [
        (
            "giro",
            TurnRight,
            None,
            "bosque",
            "front",
            vec![Vegetation, Wind],
        ),
        (
            "perfil",
            ProfileLeft,
            Some(Low),
            "calle",
            "marcha",
            vec![Rain],
        ),
        (
            "vuelta",
            TurnAway,
            None,
            "bosque",
            "front",
            vec![Vegetation],
        ),
        (
            "sendero",
            Back,
            Some(High),
            "bosque",
            "marcha",
            vec![Vegetation, Wind],
        ),
        (
            "agua",
            ProfileRight,
            None,
            "mar-abierto",
            "front",
            vec![Water],
        ),
        ("humo", TurnLeft, None, "ciudad", "front", vec![Smoke, Wind]),
    ] {
        let mut s: SceneSpec = serde_json::from_str(include_str!(
            "../../../bench/fidelidad/iluminacion/P01.json"
        ))
        .unwrap();
        if comic {
            s.style_ref = "comic-warm".into();
            s.bg.token = "oliva".into();
        }
        s.viewpoint = Some(view);
        s.elevation = angle;
        s.atmosphere = weather;
        s.cast[0].pose = pose.into();
        s.composition.as_mut().unwrap().shot = ShotScale::General;
        s.bg.scene = Some(place.into());
        s.camera.movement = CameraMove::None;
        s.motion = None;
        let tokens = StyleTokens::load(&s.style_ref, None).unwrap();
        let page = ferimenty_scene::compile_to_html_with_title(
            &s,
            &tokens,
            AssetCatalog::embedded(),
            (540, 960),
            false,
        );
        assert!(page.html.contains("data-rotation=") && page.html.contains("data-weather="));
        let html = animate_html(&page.html, &motion_for_spec(&s, 2.5, None));
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("escena.html"), &html).unwrap();
        let result = capture(&html, dir, 75).await;
        println!("{name}: {} / 75", result.distinct_frames);
        assert!(result.distinct_frames > 60);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requiere Chromium y FERIMENTY_IT_MEDIA=1"]
async fn identity_and_camera() {
    if !enabled() {
        return;
    }
    use ferimenty_domain::{
        Emotion::*, FacialHair::*, FigureView::*, Garment::*, HairShape::*, StyleConfig,
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pruebas/identidad-camara");
    for preset in ["simple-eficaz", "comic-warm"] {
        let tokens = StyleTokens::load(preset, None).unwrap();
        let style = StyleConfig {
            preset: preset.into(),
            ..Default::default()
        };
        for (name, emotion, view, hair, garment, facial, outfit, expression) in [
            (
                "tension",
                Tension,
                TurnLeft,
                Shaved,
                Shirt,
                Some(Mustache),
                "gafas",
                "scared",
            ),
            ("calma", Calm, TurnAway, Long, Dress, None, "corona", "calm"),
            (
                "humor",
                Humor,
                TurnAway,
                Curly,
                Sweater,
                Some(Beard),
                "banda",
                "happy",
            ),
            (
                "revelacion",
                Revelation,
                TurnRight,
                Tied,
                Coat,
                None,
                "gafas",
                "surprised",
            ),
        ] {
            let mut s: SceneSpec = serde_json::from_str(include_str!(
                "../../../bench/fidelidad/iluminacion/P01.json"
            ))
            .unwrap();
            s.style_ref = preset.into();
            if preset == "comic-warm" {
                s.bg.token = "oliva".into();
            }
            s.viewpoint = Some(view);
            let actor = &mut s.cast[0];
            actor.pose = "front".into();
            actor.expression = expression.into();
            actor.outfit = Some(outfit.into());
            let look = actor.look.as_mut().unwrap();
            look.hair = hair;
            look.garment = Some(garment);
            look.facial_hair = facial;
            let shot = ferimenty_scene::composition::cinematic_shot(
                &s,
                emotion,
                None,
                &tokens,
                (540, 960),
            )
            .unwrap();
            let report = ferimenty_scene::validate_spec(&serde_json::json!(shot), &style);
            assert!(report.ok, "{name} {:?}", report.errors);
            let page = ferimenty_scene::compile_to_html_with_title(
                &shot,
                &tokens,
                AssetCatalog::embedded(),
                (540, 960),
                false,
            );
            let html = animate_html(&page.html, &motion_for_spec(&shot, 2.5, None));
            let dir = root.join(preset).join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("escena.html"), &html).unwrap();
            std::fs::write(
                dir.join("escena.json"),
                serde_json::to_string_pretty(&shot).unwrap(),
            )
            .unwrap();
            let result = capture(&html, dir, 75).await;
            println!(
                "{preset} {name} {:?} {:?} {} / 75",
                shot.camera, shot.framing, result.distinct_frames
            );
            assert!(result.distinct_frames > 60);
        }
    }
}

/// El motor de desarrollo de `FERIMENTY_3D_BIN`, como lo resolvería la composición.
fn capturer_3d() -> ChromiumCapturer {
    ChromiumCapturer::new(ferimenty_adapter_capture_chromium::ChromiumConfig {
        engine_3d: std::env::var_os("FERIMENTY_3D_BIN").map(PathBuf::from),
        auto_3d: std::env::var("FERIMENTY_3D_AUTO").is_ok_and(|v| v == "1"),
        ..Default::default()
    })
}

#[tokio::test]
#[ignore = "requiere FERIMENTY_3D_BIN absoluto"]
async fn external_3d_frames() {
    let dir = tempfile::tempdir().unwrap();
    let capturer = capturer_3d();
    assert!(capturer.supports_3d());
    let req = MotionRequest {
        scene_3d: Some(include_str!("../../../tools/ferimenty-3d/examples/gift.json").into()),
        html: String::new(),
        assets_dir: dir.path().into(),
        width: 320,
        height: 180,
        fps: 30,
        frames: 3,
        out_dir: dir.path().into(),
    };
    let result = capturer
        .capture_frames(req.clone(), &Quiet, &CancelToken::new())
        .await
        .unwrap();
    assert_eq!(result.distinct_frames, 3);
    assert!(dir.path().join("f00003.jpg").is_file());
    let again = capturer
        .capture_frames(req, &Quiet, &CancelToken::new())
        .await
        .unwrap();
    assert_eq!(result, again);
}

#[tokio::test]
#[ignore = "requiere FERIMENTY_3D_BIN, FERIMENTY_3D_AUTO=1 y FERIMENTY_3D_AUDIO"]
async fn narrated_script_3d() {
    use ferimenty_adapter_ffmpeg::{FfmpegAssembler, FfmpegConfig};
    use ferimenty_domain::{Aspect, CameraMove, FrameSize, TransitionKind};
    use ferimenty_ports::{AssembleRequest, VideoAssembler};
    use ferimenty_render_plan::{
        BeatInput, CaptionStyle, ClipFx, MotionInput, PlanInput, build_plan, motion_tag,
    };

    let dir = PathBuf::from(std::env::var_os("FERIMENTY_3D_AUDIO").unwrap())
        .canonicalize()
        .unwrap();
    let times: Vec<f32> =
        serde_json::from_slice(&std::fs::read(dir.join("times.json")).unwrap()).unwrap();
    let mut script: serde_json::Value =
        if std::env::var("FERIMENTY_TEST_DESIGN").as_deref() == Ok("replay") {
            serde_json::from_slice(&std::fs::read(dir.join("designed.json")).unwrap()).unwrap()
        } else if std::env::var("FERIMENTY_TEST_DESIGN").as_deref() == Ok("1") {
            use ferimenty_adapter_llm_ollama::{OllamaBackend, OllamaConfig};
            use ferimenty_ports::LlmBackend;
            let mut script: serde_json::Value = serde_json::from_str(include_str!(
                "../../../tools/ferimenty-3d/examples/island.json"
            ))
            .unwrap();
            let llm = OllamaBackend::new(OllamaConfig::fast()).unwrap();
            let response = ferimenty_app::generate_design_3d(
                &llm,
                &CancelToken::new(),
                &script,
                [
                    "Robot turquesa con dos antenas doradas",
                    "Dragón violeta con cuernos de marfil y alas verdes",
                ],
            )
            .await;
            llm.unload().await.unwrap();
            script["design"] = response.unwrap();
            std::fs::write(
                dir.join("designed.json"),
                serde_json::to_vec_pretty(&script).unwrap(),
            )
            .unwrap();
            script
        } else {
            serde_json::from_str(include_str!(
                "../../../tools/ferimenty-3d/examples/script.json"
            ))
            .unwrap()
        };
    assert_eq!(times.len(), script["beats"].as_array().unwrap().len());
    let cache = tempfile::tempdir().unwrap();
    let mut beats = vec![];
    let size = (1280, 720);
    let capture = capturer_3d();
    assert!(capture.auto_3d());
    for (i, count) in ferimenty_render_plan::snap_frames(&times, 30)
        .into_iter()
        .enumerate()
    {
        script["shot"] = serde_json::json!(i);
        let data = script.to_string();
        let tag = motion_tag(&format!("ferimenty-3d/3-director1:{data}"), size, 30);
        let frames_dir = cache.path().join(i.to_string());
        let result = capture
            .capture_frames(
                MotionRequest {
                    scene_3d: Some(data),
                    html: String::new(),
                    assets_dir: dir.clone(),
                    width: size.0,
                    height: size.1,
                    fps: 30,
                    frames: count,
                    out_dir: frames_dir.clone(),
                },
                &Quiet,
                &CancelToken::new(),
            )
            .await
            .unwrap();
        assert!(result.distinct_frames > 1);
        let dur = times[i];
        let wav = dir.join(format!("{i}.wav"));
        beats.push(BeatInput {
            tempo: 1.0,
            beat_id: format!("b{i}"),
            png: frames_dir.join("f00001.jpg"),
            png_sha256: result.first_sha256,
            wav_sha256: ferimenty_domain::logic::hash::sha256_hex(&std::fs::read(&wav).unwrap()),
            wav,
            audio_duration_s: dur,
            words: vec![],
            fx: ClipFx {
                movement: CameraMove::None,
                amount: 1,
                transition: TransitionKind::Cut,
                focus: (0.5, 0.5),
            },
            second: None,
            montage: None,
            motion: Some(MotionInput { frames_dir, tag }),
        });
    }
    let built = build_plan(PlanInput {
        aspect: Aspect::Horizontal,
        resolution: Some(FrameSize {
            ancho: size.0,
            alto: size.1,
        }),
        fps: 30,
        beats,
        incluir_subtitulos: false,
        brand_watermark: false,
        partes_video: 1,
        caption_style: CaptionStyle::default(),
        ass_path: dir.join("titles.ass"),
        fonts_dir: None,
        soundtrack: None,
    });
    let result = FfmpegAssembler::new(FfmpegConfig::default())
        .unwrap()
        .assemble(
            AssembleRequest {
                plan: built.plan,
                out_mp4: dir.join("renders/video.mp4"),
            },
            &Quiet,
            &CancelToken::new(),
        )
        .await
        .unwrap();

    assert!((result.duration_s - times.iter().sum::<f32>()).abs() < 0.08);
}
