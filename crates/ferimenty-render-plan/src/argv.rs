//! argv de ffmpeg/ffprobe (docs/14 §6.3). Funciones puras: devuelven los argumentos SIN el
//! binario. Nunca se pasa por shell.

use crate::fx::ClipFx;
use ferimenty_domain::{CameraMove, TransitionKind};
use std::path::Path;

fn p(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn s(x: &str) -> String {
    x.to_string()
}

/// Un clip por beat: imagen fija + audio.
pub struct ClipJob<'a> {
    pub png: &'a Path,
    pub wav: &'a Path,
    pub frames: u32,
    pub fps: u32,
    pub canvas: (u32, u32),
    pub fx: &'a ClipFx,
    pub out: &'a Path,
    pub second: Option<SecondClipJob<'a>>,
    /// Motor animado: directorio con `f%05d.jpg`; sustituye al PNG y a `second`.
    pub frames_dir: Option<&'a Path>,
}

pub struct SecondClipJob<'a> {
    pub png: &'a Path,
    pub cut_frame: u32,
    pub fx: ClipFx,
}

/// Cadena `-vf` de un clip: encuadre al lienzo, cámara (zoompan sobre master 2x) y transición.
fn clip_vf((w, h): (u32, u32), fps: u32, frames: u32, fx: &ClipFx) -> String {
    let frames = frames.max(1);
    let a = (usize::from(fx.amount.clamp(1, 3))) - 1;
    let (fx_, fy_) = fx.focus;
    let mut chain: Vec<String> = vec![];

    let zoom = |z: &str, x: &str, y: &str| -> String {
        format!(
            "scale={}:{}:force_original_aspect_ratio=decrease:flags=lanczos,pad={}:{}:(ow-iw)/2:(oh-ih)/2,setsar=1,\
zoompan=z='{z}':x='{x}':y='{y}':d=1:s={w}x{h}:fps={fps}",
            w * 2,
            h * 2,
            w * 2,
            h * 2
        )
    };
    let centre_x = "(iw-iw/zoom)/2";
    let centre_y = "(ih-ih/zoom)/2";
    let focus_x = format!("(iw-iw/zoom)*{fx_:.3}");
    let focus_y = format!("(ih-ih/zoom)*{fy_:.3}");
    let f = frames;

    match fx.movement {
        CameraMove::None => chain.push(format!(
            "scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1"
        )),
        CameraMove::PushIn => {
            let dz = [0.04, 0.07, 0.10][a];
            chain.push(zoom(&format!("1+{dz:.3}*on/{f}"), &focus_x, &focus_y));
        }
        CameraMove::PullOut => {
            let dz = [0.04, 0.07, 0.10][a];
            chain.push(zoom(&format!("{:.3}-{dz:.3}*on/{f}", 1.0 + dz), &focus_x, &focus_y));
        }
        CameraMove::PanLeft | CameraMove::PanRight => {
            let pan = [0.03, 0.04, 0.05][a];
            let sign = if fx.movement == CameraMove::PanLeft { "(0.5-on/" } else { "(on/" };
            let tail = if fx.movement == CameraMove::PanLeft { format!("{f})") } else { format!("{f}-0.5)") };
            chain.push(zoom("1.06", &format!("{centre_x}+iw*{pan:.3}*{sign}{tail}"), centre_y));
        }
        CameraMove::DriftUp | CameraMove::DriftDown => {
            let pan = [0.025, 0.035, 0.045][a];
            let (sign, tail) = if fx.movement == CameraMove::DriftUp {
                ("(0.5-on/", format!("{f})"))
            } else {
                ("(on/", format!("{f}-0.5)"))
            };
            chain.push(zoom("1.05", centre_x, &format!("{centre_y}+ih*{pan:.3}*{sign}{tail}")));
        }
        CameraMove::ShakeSoft => {
            let amp = 0.003 * (a + 1) as f32;
            chain.push(zoom(
                "1.04",
                &format!("{centre_x}+iw*{amp:.4}*sin(on*0.9)"),
                &format!("{centre_y}+ih*{amp:.4}*cos(on*1.3)"),
            ));
        }
    }

    let dur = f64::from(frames) / f64::from(fps);
    match fx.transition {
        TransitionKind::Cut => {}
        TransitionKind::Fade => {
            chain.push(format!("fade=t=in:st=0:d={:.3}", 0.15f64.min(dur / 2.0)))
        }
        TransitionKind::Dip => {
            chain.push(format!("fade=t=in:st=0:d={:.3}", 0.25f64.min(dur / 2.0)))
        }
        TransitionKind::Whip => chain.push(format!(
            "gblur=sigma=40:sigmaV=0:enable='lt(t,{:.3})'",
            0.12f64.min(dur / 2.0)
        )),
    }
    chain.push(s("format=yuv420p"));
    chain.join(",")
}

/// Clip de un beat: dura exactamente `frames/fps` (audio rellenado/recortado a esa duración).
pub fn clip_argv(job: &ClipJob) -> Vec<String> {
    let dur = f64::from(job.frames.max(1)) / f64::from(job.fps);
    let mut a: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error", "-nostdin"]
        .map(s)
        .to_vec();
    if let Some(dir) = job.frames_dir {
        a.extend(["-framerate"].map(s));
        a.push(job.fps.to_string());
        a.extend([
            s("-start_number"),
            s("1"),
            s("-i"),
            p(&dir.join("f%05d.jpg")),
        ]);
        a.extend([s("-i"), p(job.wav)]);
        a.extend([s("-vf"), clip_vf(job.canvas, job.fps, job.frames, job.fx)]);
    } else {
        a.extend(["-loop", "1", "-framerate"].map(s));
        a.push(job.fps.to_string());
        a.extend([s("-i"), p(job.png)]);
    }
    if job.frames_dir.is_some() {
        // ya construido arriba
    } else if let Some(shot) = &job.second
        && shot.cut_frame > 0
        && shot.cut_frame < job.frames
    {
        a.extend([
            s("-loop"),
            s("1"),
            s("-framerate"),
            job.fps.to_string(),
            s("-i"),
            p(shot.png),
        ]);
        a.extend([s("-i"), p(job.wav)]);
        let rest = job.frames - shot.cut_frame;
        let first_filter = clip_vf(job.canvas, job.fps, shot.cut_frame, job.fx);
        let second_filter = clip_vf(job.canvas, job.fps, rest, &shot.fx);
        let graph = format!(
            "[0:v]{first_filter},trim=end_frame={},setpts=PTS-STARTPTS[a];[1:v]{second_filter},trim=end_frame={rest},setpts=PTS-STARTPTS[b];[a][b]concat=n=2:v=1:a=0[v]",
            shot.cut_frame
        );
        a.extend([
            s("-filter_complex"),
            graph,
            s("-map"),
            s("[v]"),
            s("-map"),
            s("2:a:0"),
        ]);
    } else {
        a.extend([s("-i"), p(job.wav)]);
        a.extend([s("-vf"), clip_vf(job.canvas, job.fps, job.frames, job.fx)]);
    }
    a.extend(["-af", "aresample=48000,apad"].map(s));
    a.extend([s("-t"), format!("{dur:.6}"), s("-r"), job.fps.to_string()]);
    a.extend(["-c:v", "libx264"].map(s));
    if job.frames_dir.is_none() {
        a.extend([s("-tune"), s("stillimage")]);
    }
    a.extend(
        [
            "-preset",
            "veryfast",
            "-crf",
            "16",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "pcm_s16le",
            "-ar",
            "48000",
            "-ac",
            "1",
            "-f",
            "mov",
        ]
        .map(s),
    );
    a.push(p(job.out));
    a
}

/// Lista para el demuxer `concat` (`file '<ruta>'`, con comillas escapadas).
pub fn concat_list_text(clips: &[&Path]) -> String {
    clips
        .iter()
        // Un salto de línea en la ruta añadiría directivas a la lista (`file`, `ffconcat`...).
        .map(|c| {
            let path = p(c).replace(['\n', '\r'], "");
            format!("file '{}'\n", path.replace('\'', "'\\''"))
        })
        .collect()
}

/// Subtítulos a quemar. `ass` es el valor tal cual se pasará al filtro (preferible un nombre
/// relativo con `cwd` en su carpeta).
pub struct SubtitleFilter {
    pub ass: String,
    pub fonts_dir: Option<String>,
}

/// Escapa un valor para el filtro `subtitles` (dos niveles: opción y grafo de filtros).
fn escape_value(v: &str) -> String {
    let l1: String = v
        .chars()
        .flat_map(|c| match c {
            '\\' | '\'' | ':' => vec!['\\', c],
            c => vec![c],
        })
        .collect();
    l1.chars()
        .flat_map(|c| match c {
            '\\' | '\'' | ',' | ';' | '[' | ']' | '=' => vec!['\\', c],
            c => vec![c],
        })
        .collect()
}

pub fn subtitles_filter(sf: &SubtitleFilter) -> String {
    let mut f = format!("subtitles=filename={}", escape_value(&sf.ass));
    if let Some(d) = &sf.fonts_dir {
        f.push_str(&format!(":fontsdir={}", escape_value(d)));
    }
    f
}

/// Une los clips (lista `concat`) y, si hay subtítulos, los quema en UNA sola pasada final
/// (`-crf 18`, `+faststart`). Codifica la pista PCM continua una vez por archivo final.
pub fn assemble_argv(list: &Path, subs: Option<&SubtitleFilter>, out: &Path) -> Vec<String> {
    // Conserva los PTS para que FFmpeg no retrase el video por el preroll del AAC.
    let mut a: Vec<String> = [
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostdin",
        "-copyts",
        "-f",
        "concat",
        "-safe",
        "0",
    ]
    .map(s)
    .to_vec();
    a.extend([s("-i"), p(list)]);
    match subs {
        Some(sf) => {
            a.extend([s("-vf"), subtitles_filter(sf)]);
            a.extend(
                [
                    "-c:v", "libx264", "-preset", "medium", "-crf", "18", "-pix_fmt", "yuv420p",
                ]
                .map(s),
            );
        }
        None => a.extend(["-c:v", "copy"].map(s)),
    }
    a.extend(
        [
            "-af",
            "asetpts=N/SR/TB",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-movflags",
            "+faststart",
        ]
        .map(s),
    );
    a.push(p(out));
    a
}

/// WAV de silencio (mono, 24 kHz, PCM 16 bit).
pub fn silence_argv(out: &Path, seconds: f32) -> Vec<String> {
    let mut a: Vec<String> = [
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostdin",
        "-f",
        "lavfi",
        "-i",
        "anullsrc=r=24000:cl=mono",
    ]
    .map(s)
    .to_vec();
    a.extend([
        s("-t"),
        format!("{:.3}", seconds.max(0.0)),
        s("-c:a"),
        s("pcm_s16le"),
        p(out),
    ]);
    a
}

pub fn ffprobe_argv(media: &Path) -> Vec<String> {
    let mut a: Vec<String> = [
        "-v",
        "error",
        "-print_format",
        "json",
        "-show_streams",
        "-show_format",
    ]
    .map(s)
    .to_vec();
    a.push(p(media));
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn job<'a>(png: &'a Path, wav: &'a Path, out: &'a Path, fx: &'a ClipFx) -> ClipJob<'a> {
        ClipJob {
            png,
            wav,
            frames: 90,
            fps: 30,
            canvas: (1080, 1920),
            fx,
            out,
            second: None,
            frames_dir: None,
        }
    }

    fn line(a: &[String]) -> String {
        a.join(" ")
    }

    #[test]
    fn clip_from_frames_reads_the_sequence_and_drops_still_tuning() {
        let (png, wav, out) = (
            PathBuf::from("/p/a.png"),
            PathBuf::from("/p/a.wav"),
            PathBuf::from("/p/out.mp4"),
        );
        let fx = ClipFx {
            transition: TransitionKind::Fade,
            ..ClipFx::default()
        };
        let mut j = job(&png, &wav, &out, &fx);
        let dir = PathBuf::from("/p/frames");
        j.frames_dir = Some(&dir);
        let l = line(&clip_argv(&j));
        assert!(l.contains("-framerate 30 -start_number 1 -i /p/frames/f%05d.jpg -i /p/a.wav"));
        assert!(!l.contains("-loop") && !l.contains("stillimage") && !l.contains("zoompan"));
        assert!(l.contains("fade=t=in") && l.contains("-t 3.000000"));
    }

    #[test]
    fn snapshot_clip_no_camera() {
        let (png, wav, out) = (
            PathBuf::from("/w/s01.png"),
            PathBuf::from("/w/b01.wav"),
            PathBuf::from("/w/c1.mp4"),
        );
        let fx = ClipFx::default();
        assert_eq!(
            line(&clip_argv(&job(&png, &wav, &out, &fx))),
            "-y -hide_banner -loglevel error -nostdin -loop 1 -framerate 30 -i /w/s01.png -i /w/b01.wav \
-vf scale=1080:1920:force_original_aspect_ratio=decrease:flags=lanczos,pad=1080:1920:(ow-iw)/2:(oh-ih)/2,setsar=1,format=yuv420p \
-af aresample=48000,apad -t 3.000000 -r 30 -c:v libx264 -tune stillimage -preset veryfast -crf 16 -pix_fmt yuv420p \
-c:a pcm_s16le -ar 48000 -ac 1 -f mov /w/c1.mp4"
        );
    }

    #[test]
    fn snapshot_clip_push_in_with_fade_and_focus() {
        let (png, wav, out) = (
            PathBuf::from("a.png"),
            PathBuf::from("a.wav"),
            PathBuf::from("o.mp4"),
        );
        let fx = ClipFx {
            movement: ferimenty_domain::CameraMove::PushIn,
            amount: 2,
            transition: ferimenty_domain::TransitionKind::Fade,
            focus: (0.50, 0.55),
        };
        let a = clip_argv(&job(&png, &wav, &out, &fx));
        let vf = &a[a.iter().position(|x| x == "-vf").unwrap() + 1];
        assert_eq!(
            vf,
            "scale=2160:3840:force_original_aspect_ratio=decrease:flags=lanczos,pad=2160:3840:(ow-iw)/2:(oh-ih)/2,setsar=1,\
zoompan=z='1+0.070*on/90':x='(iw-iw/zoom)*0.500':y='(ih-ih/zoom)*0.550':d=1:s=1080x1920:fps=30,\
fade=t=in:st=0:d=0.150,format=yuv420p"
        );
    }

    #[test]
    fn every_camera_and_transition_builds() {
        use CameraMove::*;
        let (png, wav, out) = (
            PathBuf::from("a.png"),
            PathBuf::from("a.wav"),
            PathBuf::from("o.mp4"),
        );
        for m in [
            None, PushIn, PullOut, PanLeft, PanRight, DriftUp, DriftDown, ShakeSoft,
        ] {
            for t in [
                TransitionKind::Cut,
                TransitionKind::Fade,
                TransitionKind::Dip,
                TransitionKind::Whip,
            ] {
                let fx = ClipFx {
                    movement: m,
                    amount: 3,
                    transition: t,
                    focus: (0.3, 0.6),
                };
                let clip = job(&png, &wav, &out, &fx);
                let vf = clip_vf(clip.canvas, clip.fps, clip.frames, clip.fx);
                assert!(vf.ends_with("format=yuv420p"));
                assert_eq!(vf.contains("zoompan"), m != None, "{m:?}");
            }
        }
    }

    #[test]
    fn snapshot_assemble_with_and_without_subs() {
        let (list, out) = (
            PathBuf::from("/w/list.txt"),
            PathBuf::from("/r/video_v1.mp4"),
        );
        assert_eq!(
            line(&assemble_argv(&list, None, &out)),
            "-y -hide_banner -loglevel error -nostdin -copyts -f concat -safe 0 -i /w/list.txt -c:v copy -af asetpts=N/SR/TB -c:a aac -b:a 192k -movflags +faststart /r/video_v1.mp4"
        );
        let sf = SubtitleFilter {
            ass: "captions.ass".into(),
            fonts_dir: Some("/a b/fonts".into()),
        };
        assert_eq!(
            line(&assemble_argv(&list, Some(&sf), &out)),
            "-y -hide_banner -loglevel error -nostdin -copyts -f concat -safe 0 -i /w/list.txt \
-vf subtitles=filename=captions.ass:fontsdir=/a b/fonts -c:v libx264 -preset medium -crf 18 -pix_fmt yuv420p -af asetpts=N/SR/TB -c:a aac -b:a 192k \
-movflags +faststart /r/video_v1.mp4"
        );
    }

    #[test]
    fn filter_escaping_two_levels() {
        let sf = SubtitleFilter {
            ass: "C:\\x's,y.ass".into(),
            fonts_dir: None,
        };
        assert_eq!(
            subtitles_filter(&sf),
            "subtitles=filename=C\\\\:\\\\\\\\x\\\\\\'s\\,y.ass"
        );
    }

    /// ENT-3: rutas con metacaracteres de shell o del filtro viajan como UN argumento (sin shell)
    /// y, dentro del filtro `subtitles`, escapadas en los dos niveles.
    #[test]
    fn hostile_paths_stay_one_argument_and_escaped_in_filters() {
        let paths = [
            "/p/$(touch /tmp/x).mp4",
            "/p/; rm -rf /.mp4",
            "/p/a b `id`.png",
            "/p/it's \"q\".wav",
            "/p/a|b&c>d.mp4",
            "/p/file:///etc/passwd.png",
        ];
        for raw in paths {
            let (png, wav, out) = (
                PathBuf::from(format!("{raw}.png")),
                PathBuf::from(format!("{raw}.wav")),
                PathBuf::from(format!("{raw}.mp4")),
            );
            let fx = ClipFx::default();
            let argv = clip_argv(&job(&png, &wav, &out, &fx));
            for path in [&png, &wav, &out] {
                let one = path.display().to_string();
                assert_eq!(argv.iter().filter(|a| **a == one).count(), 1, "{one}");
            }
            assert!(
                argv.iter().all(|a| !a.starts_with('-') || a.len() < 24),
                "{raw}"
            );
            let sf = SubtitleFilter {
                ass: raw.into(),
                fonts_dir: Some(raw.into()),
            };
            let argv = assemble_argv(&png, Some(&sf), &out);
            let filter = &argv[argv.iter().position(|a| a == "-vf").unwrap() + 1];
            // Fuera de pares de escape no queda ningún separador del grafo de filtros.
            let mut chars = filter.chars();
            let mut unescaped = String::new();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    chars.next();
                } else {
                    unescaped.push(c);
                }
            }
            let option_part = unescaped.strip_prefix("subtitles=filename=").unwrap();
            assert!(
                !option_part.contains([',', ';', '[', ']', '\'']),
                "{raw}: {filter}"
            );
            assert_eq!(
                option_part.matches(":fontsdir=").count(),
                1,
                "{raw}: {filter}"
            );
        }
    }

    #[test]
    fn a_newline_in_a_path_cannot_add_concat_directives() {
        let evil = PathBuf::from("/x/a.mp4'\nfile '/etc/passwd");
        let text = concat_list_text(&[&evil]);
        assert_eq!(text.lines().count(), 1, "{text:?}");
        assert!(text.starts_with("file '") && text.ends_with("'\n"));
        let nl = PathBuf::from("/x/a\nb\rc.mp4");
        assert_eq!(concat_list_text(&[&nl]).lines().count(), 1);
    }

    #[test]
    fn concat_list_escapes_quotes() {
        let a = PathBuf::from("/x/it's.mp4");
        assert_eq!(concat_list_text(&[&a]), "file '/x/it'\\''s.mp4'\n");
    }

    #[test]
    fn snapshot_silence_and_probe() {
        assert_eq!(
            line(&silence_argv(Path::new("/o/s.wav"), 1.5)),
            "-y -hide_banner -loglevel error -nostdin -f lavfi -i anullsrc=r=24000:cl=mono -t 1.500 -c:a pcm_s16le /o/s.wav"
        );
        assert_eq!(
            line(&ffprobe_argv(Path::new("x.mp4"))),
            "-v error -print_format json -show_streams -show_format x.mp4"
        );
    }
}
