#[path = "../../../crates/ferimenty-scene/src/compact_3d.rs"]
mod compact_3d;
mod design;
#[path = "../../../crates/ferimenty-scene/src/direction_3d.rs"]
#[allow(dead_code)]
mod direction_3d;
mod lighting;
mod mesh;
#[path = "../../../crates/ferimenty-scene/src/models_3d.rs"]
#[allow(dead_code)]
mod models_3d;
mod performance;
#[path = "../../../crates/ferimenty-scene/src/phones_3d.rs"]
mod phones_3d;
mod render;
mod scene;
mod script;
mod story;
mod surface;
use serde_json::json;
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn workers(count: usize, pixels: usize, aa: bool) -> usize {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let limit = std::env::var("FERIMENTY_3D_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(6);
    // Approximately 12 MP of simultaneous working surfaces, including supersampling.
    count
        .min(cores)
        .min(limit)
        .min(12_600_000 / (pixels * if aa { 4 } else { 1 }))
        .max(1)
}
fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["help"] || args == ["--help"] {
        println!(
            "ferimenty-3d check | direct | compact | plan | split DIR [BEAT ...] | (frames DIR | video OUT.mp4 | rgb24 - | sheet OUT.jpg) [WIDTH HEIGHT FPS FRAMES] | poster - WIDTH HEIGHT FPS 3 < scene.json\nDefaults 1280 720 30 90. Example: {}",
            include_str!("../examples/gift.json")
        );
        return Ok(());
    }
    let mut data = Vec::new();
    let limit = models_3d::MAX_EXPANDED_BYTES;
    std::io::stdin()
        .take(limit as u64 + 1)
        .read_to_end(&mut data)?;
    if data.len() > limit {
        return Err("JSON > 2 MiB".into());
    }
    if args.first().is_some_and(|v| v == "sheet") {
        let out = args.get(1).ok_or("sheet HOJA.jpg < peticion.json")?;
        println!("{}", sheet(&data, Path::new(out))?);
        return Ok(());
    }
    if args == ["direct"] {
        let mut doc: serde_json::Value = serde_json::from_slice(&data)?;
        if let Some(base) = doc.as_object_mut().and_then(|o| o.remove("previous")) {
            direction_3d::inherit(&mut doc, &base)?;
        }
        let seconds = doc["direct"]["seconds"].as_f64();
        models_3d::expand(&mut doc)?;
        direction_3d::compile(&mut doc)?;
        let out = doc.to_string();
        if out.len() > limit {
            return Err("Dirección expandida >2 MiB".into());
        }
        scene::parse(out.as_bytes())?;
        for warning in direction_3d::lint(&doc, seconds.unwrap_or(4.), 30.) {
            eprintln!("aviso: {warning}");
        }
        println!("{out}");
        return Ok(());
    }
    let scene = scene::parse(&data)?;
    if args.first().is_some_and(|v| v == "split") {
        let Some(dir) = args.get(1) else {
            return Err("split DIR [BEAT ...]".into());
        };
        let files = shot_files(&data, &args[2..])?;
        fs::create_dir(dir)?;
        for (name, body) in &files {
            fs::File::create_new(Path::new(dir).join(name))?.write_all(body)?;
        }
        println!("{}", json!({"ok":true,"shots":files.len()}));
        return Ok(());
    }
    if args == ["compact"] {
        let mut doc: serde_json::Value = serde_json::from_slice(&data)?;
        if doc["v"] != 3 || !doc["design"].is_object() {
            return Err("compact requiere v3 con design".into());
        }
        doc["design"]["cinema"] = compact_3d::plan(&doc, &doc["design"]);
        let out = doc.to_string();
        if out.len() > limit {
            return Err("JSON > 2 MiB".into());
        }
        scene::parse(out.as_bytes())?;
        println!("{out}");
        return Ok(());
    }
    if args == ["plan"] {
        let scene::Scene::Script(s) = scene else {
            return Err("plan requiere guion v3".into());
        };
        println!("{}", s.plan());
        return Ok(());
    }
    if args == ["check"] {
        let mut doc: serde_json::Value = serde_json::from_slice(&data)?;
        let mut report = json!({"ok":true,"solids":scene.pose(0.).len()});
        if doc["v"] != 3 && doc.get("objects").is_none() && doc.get("gift").is_none() {
            let seconds = doc["direct"]["seconds"].as_f64().unwrap_or(4.);
            models_3d::expand(&mut doc)?;
            direction_3d::compile(&mut doc)?;
            let warnings = direction_3d::lint(&doc, seconds, 30.);
            if !warnings.is_empty() {
                report["warnings"] = json!(warnings);
            }
        }
        println!("{report}");
        return Ok(());
    }
    let poster = args.first().is_some_and(|arg| arg == "poster");
    if !matches!(args.len(), 2 | 6)
        || !matches!(args[0].as_str(), "frames" | "video" | "rgb24" | "poster")
    {
        return Err("consulta --help".into());
    }
    let (w, h, fps, count): (usize, usize, usize, usize) = if args.len() == 6 {
        (
            args[2].parse()?,
            args[3].parse()?,
            args[4].parse()?,
            args[5].parse()?,
        )
    } else {
        (1280, 720, 30, 90)
    };
    if !(16..=3840).contains(&w)
        || !(16..=3840).contains(&h)
        || w * h > 8294400
        || w % 2 + h % 2 != 0
        || !(1..=60).contains(&fps)
        || !(1..=900).contains(&count)
        || count > 30 * fps
    {
        return Err("lienzo par 16..3840 hasta 4K, fps 1..60, 1..900 cuadros hasta 30 s".into());
    }
    let out = Path::new(&args[1]);
    if poster && count != 3 {
        return Err("poster requiere - WIDTH HEIGHT FPS 3".into());
    }
    let raw = poster || args[0] == "rgb24";
    if raw && args[1] != "-" {
        return Err("rgb24 requiere - para escribir a stdout".into());
    }
    let video = args[0] == "video";
    let mut child = if video {
        if out.extension().is_none_or(|e| e != "mp4") {
            return Err("usa extensión .mp4".into());
        }
        Some(
            Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-n",
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    "rgb24",
                    "-s",
                    &format!("{w}x{h}"),
                    "-r",
                    &fps.to_string(),
                    "-i",
                    "pipe:0",
                    "-an",
                    "-c:v",
                    "libx264",
                    "-threads",
                    "3",
                    "-preset",
                    "veryfast",
                    "-crf",
                    "17",
                    "-pix_fmt",
                    "yuv420p",
                    "-movflags",
                    "+faststart",
                    "-f",
                    "mp4",
                ])
                .arg(std::path::absolute(out)?)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()?,
        )
    } else {
        if !raw {
            fs::create_dir_all(out)?;
        }
        None
    };
    let aa = match std::env::var("FERIMENTY_3D_AA").as_deref() {
        Ok("2") => w * h <= 3840 * 2160 / 4,
        Ok("1") => false,
        _ => matches!(scene, scene::Scene::Script(_)) && w * h <= 960 * 540,
    };
    let timed_voice = match &scene {
        scene::Scene::Script(s) => s.timed_voice(),
        scene::Scene::Story(s) => s.timed_voice(),
        _ => false,
    };
    let frame = |i: usize| {
        let t = if timed_voice {
            i as f32 / count as f32
        } else {
            i as f32 / (count - 1).max(1) as f32
        };
        if aa {
            render::supersample(&scene, t, w, h)
        } else {
            render::render(&scene, t, w, h)
        }
    };
    let mut emit = |i: usize, rgb: Vec<u8>| -> Result<()> {
        if raw {
            std::io::stdout().lock().write_all(&rgb)?;
        } else if let Some(proc) = child.as_mut() {
            proc.stdin.as_mut().unwrap().write_all(&rgb)?
        } else {
            let file = fs::File::create_new(out.join(format!("f{:05}.jpg", i + 1)))?;
            let mut buf = std::io::BufWriter::new(file);
            jpeg_encoder::Encoder::new(&mut buf, 93).encode(
                &rgb,
                w as u16,
                h as u16,
                jpeg_encoder::ColorType::Rgb,
            )?;
            buf.flush()?;
        }
        Ok(())
    };
    // The editor always kept frame 1 of 3. Use the same clock (including timed
    // phonemes), camera and AA without dispatching the two discarded frames.
    if poster {
        emit(1, frame(1))?;
        std::io::stdout().flush()?;
        return Ok(());
    }
    // Fast cores can claim more work. Bound read-ahead and deliver in frame order.
    let lanes = workers(count, w * h, aa);
    let result = (|| -> Result<()> {
        if lanes == 1 {
            for i in 0..count {
                emit(i, frame(i))?;
            }
            return Ok(());
        }
        use std::sync::{Mutex, mpsc};
        type Job = (usize, mpsc::SyncSender<Vec<u8>>);
        let (send, receive) = mpsc::channel::<Job>();
        let receive = Mutex::new(receive);
        // The queue and job senders live inside this nested scope so dropping
        // the writer (including on a broken pipe) wakes all idle workers.
        std::thread::scope(|pool| -> Result<()> {
            let jobs = send;
            for _ in 0..lanes {
                pool.spawn(|| {
                    loop {
                        let job = receive.lock().unwrap().recv();
                        let Ok((i, reply)) = job else { break };
                        if reply.send(frame(i)).is_err() {
                            break;
                        }
                    }
                });
            }
            let mut pending = std::collections::VecDeque::new();
            let window = (lanes + 2).min(count);
            for next in 0..count + window {
                if next < count {
                    let (reply, result) = mpsc::sync_channel(1);
                    jobs.send((next, reply))?;
                    pending.push_back(result);
                }
                if next >= window {
                    emit(next - window, pending.pop_front().unwrap().recv()?)?;
                }
            }
            Ok(())
        })?;
        Ok(())
    })();
    if let Some(mut proc) = child
        && !proc.wait()?.success()
    {
        return Err("falló FFmpeg".into());
    }
    result?;
    if raw {
        std::io::stdout().flush()?;
        return Ok(());
    }
    println!(
        "{}",
        json!({"ok":true,"width":w,"height":h,"fps":fps,"frames":count})
    );
    Ok(())
}
/// Renders the review sheet of one model or set and reports its problems.
fn sheet(data: &[u8], out: &Path) -> Result<serde_json::Value> {
    use models_3d::{Library, review};
    let request: serde_json::Value = serde_json::from_slice(data)?;
    let library = Library::from_value(&request)?;
    let model = request["model"].as_str();
    let (panels, mut warnings, columns) = match (model, request["set"].as_str()) {
        (Some(name), None) => (
            review::model_sheet(name, &library)?,
            review::lint_model(name, &library)?,
            4,
        ),
        (None, Some(name)) => {
            let mut warnings = vec![];
            if library.sets.get(name).is_some_and(|s| s["floor"].is_null()) {
                warnings.push(
                    "piso liso: añade \"floor\":{\"pattern\":\"tiles|cobble|planks|grass\"}".into(),
                );
            }
            (review::set_sheet(name, &library)?, warnings, 2)
        }
        _ => {
            return Err(
                r#"Escribe {"models":{..},"model":"nombre"} o {"sets":{..},"set":"nombre"}"#.into(),
            );
        }
    };
    let width: usize = panels.iter().take(columns).map(|p| p.width).sum();
    let height: usize = panels.iter().step_by(columns).map(|p| p.height).sum();
    let mut canvas = vec![255u8; width * height * 3];
    for (i, panel) in panels.iter().enumerate() {
        let scene = scene::parse(&serde_json::to_vec(&panel.doc)?)?;
        let pixels = render::render(&scene, panel.time, panel.width, panel.height);
        if i == 0 {
            // The subject is what changes when it is hidden.
            let mut empty = panel.doc.clone();
            for track in empty["performance"].as_array_mut().into_iter().flatten() {
                track["visible"] = json!(false);
            }
            let scene = scene::parse(&serde_json::to_vec(&empty)?)?;
            let back = render::render(&scene, panel.time, panel.width, panel.height);
            let light =
                |p: &[u8]| 0.21 * f64::from(p[0]) + 0.72 * f64::from(p[1]) + 0.07 * f64::from(p[2]);
            let (mut count, mut faint) = (0, 0);
            for (a, b) in pixels
                .as_chunks::<3>()
                .0
                .iter()
                .zip(back.as_chunks::<3>().0)
            {
                let colour: u32 = a
                    .iter()
                    .zip(b)
                    .map(|(a, b)| u32::from(a.abs_diff(*b)))
                    .sum();
                if colour > 6 {
                    count += 1;
                    if (light(a) - light(b)).abs() < 20. && colour < 90 {
                        faint += 1;
                    }
                }
            }
            if count > 0 && faint * 5 > count * 2 {
                warnings.push(
                    "poco contraste: el sujeto se confunde con el fondo. Cambia su color o el del fondo"
                        .into(),
                );
            }
        }
        let x0: usize = panels[i - i % columns..i].iter().map(|p| p.width).sum();
        let y0 = (i / columns) * panel.height;
        for (y, row) in pixels.chunks_exact(panel.width * 3).enumerate() {
            let start = ((y0 + y) * width + x0) * 3;
            canvas[start..start + row.len()].copy_from_slice(row);
        }
    }
    let file = fs::File::create(out)?;
    let mut buffer = std::io::BufWriter::new(file);
    jpeg_encoder::Encoder::new(&mut buffer, 88).encode(
        &canvas,
        width as u16,
        height as u16,
        jpeg_encoder::ColorType::Rgb,
    )?;
    buffer.flush()?;
    let labels: Vec<_> = panels.iter().map(|p| p.label).collect();
    Ok(json!({"ok":true,"image":out,"panels":labels,"warnings":warnings}))
}
// Expand only after validation. Paths are determined by the host, never by the story.
fn shot_files(data: &[u8], names: &[String]) -> Result<Vec<(String, Vec<u8>)>> {
    let mut doc: serde_json::Value = serde_json::from_slice(data)?;
    let count = doc[if doc["v"] == 3 { "beats" } else { "shots" }]
        .as_array()
        .ok_or("split requiere v=2 o v=3")?
        .len();
    if !names.is_empty() && names.len() != count {
        return Err("indica un id por toma".into());
    }
    let mut used = std::collections::HashSet::new();
    let mut files = Vec::new();
    for i in 0..count {
        let id = names
            .get(i)
            .cloned()
            .unwrap_or_else(|| format!("b{:02}", i + 1));
        if !(1..=64).contains(&id.len())
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
            || !used.insert(id.to_ascii_lowercase())
        {
            return Err("id de beat inválido o repetido".into());
        }
        doc["shot"] = json!(i);
        let body = serde_json::to_vec(&doc)?;
        if body.len() > 65536 {
            return Err("toma > 64 KiB".into());
        }
        files.push((format!("{id}.json"), body));
    }
    Ok(files)
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{}", json!({"ok":false,"error":e.to_string()}));
        std::process::exit(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const GIFT: &[u8] = include_bytes!("../examples/gift.json");
    #[test]
    fn seek_and_motion() {
        for bytes in [GIFT, include_bytes!("../examples/orbit.json").as_slice()] {
            let s = scene::parse(bytes).unwrap();
            let frame = |t| render::render(&s, t, 320, 180);
            let mid = frame(0.5);
            assert_ne!(frame(0.), mid);
            assert_ne!(frame(1.), mid);
            assert_eq!(frame(0.5), mid);
        }
    }
    #[test]
    fn reject_code_and_limits() {
        let mut input: serde_json::Value = serde_json::from_slice(GIFT).unwrap();
        for (k, v) in [
            ("script", json!("run")),
            ("v", json!(2)),
            ("orbit", json!(361)),
            ("background", json!("bad")),
            (
                "objects",
                json!(vec![
                    json!({"shape":"box","color":"#000000","at":[0,0,0],"size":[1,1,1]});
                    49
                ]),
            ),
        ] {
            let mut bad = input.clone();
            bad[k] = v;
            assert!(scene::parse(bad.to_string().as_bytes()).is_err())
        }
        input["objects"] = json!([{"shape":"ball","color":"#ffaa00","at":[0,0,0],"size":[1,0,1]}]);
        assert!(scene::parse(input.to_string().as_bytes()).is_err());
    }
    #[test]
    fn gift_always_held() {
        let s = scene::parse(GIFT).unwrap();
        for i in 0..=100 {
            let pose = s.pose(i as f32 / 100.);
            let gift = pose
                .iter()
                .find(|o| matches!(o.shape, scene::Shape::Box))
                .unwrap();
            let hands = pose
                .iter()
                .filter(|o| {
                    o.size == glam::Vec3::splat(0.15) && o.center.distance(gift.center) < 0.33
                })
                .count();
            assert!(hands >= 1);
            if i == 50 {
                assert_eq!(hands, 2)
            }
        }
    }
}

#[cfg(test)]
mod stories {
    use super::*;
    const GARDEN: &[u8] = include_bytes!("../examples/garden.json");
    #[test]
    fn split_preserves_pose_and_camera() {
        let s = scene::parse(GARDEN).unwrap();
        let files = shot_files(GARDEN, &[]).unwrap();
        let doc: serde_json::Value = serde_json::from_slice(GARDEN).unwrap();
        let weights: Vec<f32> = doc["shots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["weight"].as_f64().unwrap() as f32)
            .collect();
        let mut offset = 0.;
        let mut previous: Option<Vec<scene::Solid>> = None;
        for (i, (_, data)) in files.iter().enumerate() {
            let clip = scene::parse(data).unwrap();
            let t = (offset + weights[i] * 0.5) / weights.iter().sum::<f32>();
            let full = render::render(&s, t, 160, 90);
            let one = render::render(&clip, 0.5, 160, 90);
            assert!(
                full.iter()
                    .zip(one)
                    .filter(|(a, b)| a.abs_diff(*b) > 2)
                    .count()
                    < 10
            );
            if let Some(last) = previous {
                for (a, b) in last.iter().zip(clip.pose(0.)) {
                    assert!(a.center.distance(b.center) < 0.0001);
                    assert!(a.size.distance(b.size) < 0.0001);
                    assert_eq!(a.color, b.color);
                }
            }
            previous = Some(clip.pose(1.));
            offset += weights[i];
        }
    }
    #[test]
    fn invalid_references_and_paths() {
        let mut v: serde_json::Value = serde_json::from_slice(GARDEN).unwrap();
        v["shots"] = json!([{}]);
        for id in ["..", "a/b", "/tmp", ""] {
            assert!(shot_files(v.to_string().as_bytes(), &[id.into()]).is_err())
        }
        for a in [
            json!({"id":"missing"}),
            json!({"id":"pip","scale":0}),
            json!({"id":"pip","script":"x"}),
        ] {
            v["shots"][0]["changes"] = json!([a]);
            assert!(scene::parse(v.to_string().as_bytes()).is_err());
        }
        v["shots"] = json!([{}]);
        v["nodes"][0]["parent"] = json!("pip");
        assert!(scene::parse(v.to_string().as_bytes()).is_err());
    }
}

#[cfg(test)]
mod catalog_tests {
    #[test]
    fn each_model_draws_and_allows_recoloring() {
        let mut doc: serde_json::Value =
            serde_json::from_str(include_str!("../examples/classic.json")).unwrap();
        let catalog = crate::models_3d::catalog();
        for name in crate::models_3d::names() {
            let base = &catalog[name.as_str()];
            doc["performance"][0]["model"] = name.clone().into();
            doc["performance"][0]["color"] = "#DDAADD".into();
            let scene = crate::scene::parse(&serde_json::to_vec(&doc).unwrap()).unwrap();
            let pixels = crate::render::render(&scene, 0.5, 96, 144);
            if base["kind"] == "block" {
                let mut explicit = doc.clone();
                crate::models_3d::expand(&mut explicit).unwrap();
                let plain = crate::scene::parse(&serde_json::to_vec(&explicit).unwrap()).unwrap();
                assert_eq!(pixels, crate::render::render(&plain, 0.5, 96, 144));
            }
        }
    }
}
