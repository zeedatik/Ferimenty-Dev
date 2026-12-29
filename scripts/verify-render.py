#!/usr/bin/env python3
"""Verifica el MP4 y los artefactos de `ferimenty run` (docs/14 §4.2)."""

import argparse
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import wave
from fractions import Fraction
from pathlib import Path


def ffmpeg_with_subtitles(explicit):
    candidates = [explicit] if explicit else [
        shutil.which("ffmpeg"), "/opt/homebrew/opt/ffmpeg-full/bin/ffmpeg",
    ]
    for candidate in candidates:
        if candidate is None or not Path(candidate).is_file():
            continue
        filters = subprocess.check_output([candidate, "-hide_banner", "-filters"], text=True)
        if re.search(r"^\s*\S+\s+subtitles\s+", filters, re.MULTILINE):
            return Path(candidate).resolve()
    raise ValueError("se requiere ffmpeg con el filtro subtitles (libass)")


def project_and_job(data_dir, project_id):
    db = (data_dir / "ferimenty.db").as_uri() + "?mode=ro"
    try:
        conn = sqlite3.connect(db, uri=True)
        conn.execute("select 1 from sqlite_master limit 1")
    except sqlite3.OperationalError:
        # Una base WAL sin -shm (el servidor ya cerró) no abre con mode=ro: se lee como inmutable.
        conn = sqlite3.connect(db + "&immutable=1", uri=True)
    with conn:
        if project_id:
            rows = conn.execute("select doc from projects where id = ?", (project_id,)).fetchall()
        else:
            rows = conn.execute("select doc from projects limit 2").fetchall()
        if len(rows) != 1:
            raise ValueError("se requiere un proyecto único; indica su ID con --project")
        project = json.loads(rows[0][0])
        row = conn.execute(
            "select doc from jobs where project_id = ? order by creado_us desc limit 1",
            (project["id"],),
        ).fetchone()
        if row is None:
            raise ValueError("el proyecto no tiene un trabajo registrado")
        return project, json.loads(row[0])


def wav_duration(path):
    with wave.open(str(path)) as wav:
        return Fraction(wav.getnframes(), wav.getframerate())


def video_pace(project, wav_total=None):
    """Aceleración del video respecto al audio grabado: la base del dominio por `ritmo_video`.
    Un proyecto anterior, sin `ritmo_video`, va a la velocidad grabada. En 3D, la duración objetivo
    solo puede acelerarlo un poco más (mismo criterio que `fit_pace` en `assemble.rs`)."""
    source = Path(__file__).resolve().parent.parent / "crates/ferimenty-domain/src/logic/timeline.rs"
    text = source.read_text()

    def constant(name):
        found = re.search(name + r": f\d+ = ([\d.]+)", text)
        if found is None:
            raise ValueError(f"no se encontró {name} en el dominio")
        return float(found.group(1))

    base, top = constant("BASE_VIDEO_PACE"), constant("MAX_USER_SPEED")
    shown = project["ajustes"].get("ritmo_video")
    pace = base * min(shown, top) if shown else 1.0
    target = project.get("duracion_objetivo_seg")
    if project["ajustes"].get("animacion") == "3d" and wav_total and target:
        exact = wav_total / target
        if pace < exact <= min(pace * 1.08, base * top):
            return exact
    return pace


def cached_clips(root, beats):
    """Un clip en caché por beat. Dos beats con el mismo PNG y audio pueden tener movimientos
    distintos (motor animado): se reparten en orden entre los clips con ese prefijo."""
    taken = {}
    clips = []
    for beat in beats:
        png_hash = beat["escena"]["png"]["sha256"][:16]
        wav_hash = beat["audio"]["sha256"][:16]
        key = (png_hash, wav_hash)
        matches = sorted((root / "renders" / ".clips").glob(f"{png_hash}-{wav_hash}-*.mov"))
        count = sum(
            (b["escena"]["png"]["sha256"][:16], b["audio"]["sha256"][:16]) == key for b in beats)
        index = taken.get(key, 0)
        taken[key] = index + 1
        if not matches or (len(matches) != 1 and len(matches) != count):
            raise ValueError(
                f"se esperaba un clip en caché para {beat['id']}, hay {len(matches)}")
        clips.append(matches[0] if len(matches) == 1 else matches[index])
    return clips


def ass_seconds(clock):
    hours, minutes, seconds = clock.split(":")
    return 3600 * int(hours) + 60 * int(minutes) + float(seconds)


def gray_frame(ffmpeg, movie, seconds):
    return subprocess.check_output([
        ffmpeg, "-hide_banner", "-loglevel", "error", "-nostdin", "-ss", f"{seconds:.8f}",
        "-i", movie, "-an", "-frames:v", "1", "-vf", "format=gray", "-f", "rawvideo", "-",
    ])


def small_gray_frame(ffmpeg, movie, seconds):
    return subprocess.check_output([
        ffmpeg, "-hide_banner", "-loglevel", "error", "-nostdin", "-ss", f"{seconds:.8f}",
        "-i", movie, "-an", "-frames:v", "1", "-vf", "scale=108:192,format=gray",
        "-f", "rawvideo", "-",
    ])


def motion_samples(ffmpeg, movie, beats, root, pace):
    """Diferencia media de gris entre un fotograma temprano y otro de cada escena en el MP4 final
    (0 a 255). Los inicios salen de las duraciones de audio acumuladas, ajustadas al fotograma."""
    samples = []
    start = 0.0
    for beat in beats:
        length = float(wav_duration(root / beat["audio"]["ruta"])) / pace
        first, last = start + 0.05, start + max(0.2, min(1.2, length - 0.1))
        a = small_gray_frame(ffmpeg, movie, first)
        b = small_gray_frame(ffmpeg, movie, last)
        if len(a) != len(b) or not a:
            raise ValueError(f"fotogramas incompletos en {beat['id']}")
        samples.append({"beat": beat["id"],
                        "mean_abs_diff": sum(abs(x - y) for x, y in zip(a, b)) / len(a)})
        start += length
    return samples


def subtitle_mask(ffmpeg, work, seconds, width, height):
    return subprocess.check_output([
        ffmpeg, "-hide_banner", "-loglevel", "error", "-nostdin",
        "-f", "lavfi", "-i", f"color=black:s={width}x{height}:r=30",
        "-vf", f"setpts=PTS+{seconds:.8f}/TB,subtitles=captions.ass,format=gray",
        "-frames:v", "1", "-f", "rawvideo", "-",
    ], cwd=work)


def subtitle_samples(ffmpeg, movie, ass, clips, width, height):
    dialogues = [line.split(",", 9) for line in ass.read_text().splitlines()
                 if line.startswith("Dialogue:")]
    if len(dialogues) < 3:
        return []

    with tempfile.TemporaryDirectory(prefix="ferimenty-subtitles-") as temporary:
        work = Path(temporary)
        concat = work / "concat.txt"
        clean_movie = work / "without-subtitles.mp4"
        shutil.copyfile(ass, work / "captions.ass")
        paths = [str(clip).replace("'", "'\\''") for clip in clips]
        concat.write_text("".join(f"file '{path}'\n" for path in paths))
        subprocess.run([
            ffmpeg, "-hide_banner", "-loglevel", "error", "-nostdin", "-copyts", "-f", "concat",
            "-safe", "0", "-i", concat, "-c", "copy", clean_movie,
        ], check=True)

        # Renderiza el ASS sobre negro para localizar las letras que deben cambiar.
        samples = []
        for index in (len(dialogues) // 6, len(dialogues) // 2, 5 * len(dialogues) // 6):
            _, start, end, *_ = dialogues[index]
            seconds = (ass_seconds(start) + ass_seconds(end)) / 2
            burned = gray_frame(ffmpeg, movie, seconds)
            clean = gray_frame(ffmpeg, clean_movie, seconds)
            mask = subtitle_mask(ffmpeg, work, seconds, width, height)
            if len(burned) != len(clean) or len(mask) != len(clean) or len(clean) != width * height:
                raise ValueError(f"no hay un fotograma completo en {seconds:.3f} s")
            glyph_pixels = [i for i, pixel in enumerate(mask) if pixel >= 64]
            changed = sum(abs(burned[i] - clean[i]) >= 45 for i in glyph_pixels)
            samples.append({"timestamp_s": seconds, "expected_glyph_pixels": len(glyph_pixels),
                            "changed_glyph_pixels": changed})
    return samples


def real_metrics(project):
    script = project["guion"]
    approved = next((version for version in script["versiones"]
                     if version["version"] == script["version_aprobada"]), {})
    feedback = approved.get("feedback") or {}
    scenes = [beat["escena"] for beat in project["beats"]]
    valid = [scene for scene in scenes if scene["origen"] == "llm" and
             scene["estado"] in {"capturada", "con_advertencias"}]
    generated = sum(scene["origen"] == "llm" or scene["estado"] == "respaldo" for scene in scenes)
    return {
        "script_score": feedback.get("score"),
        "script_approval_threshold": project["ajustes"]["umbral_aprobacion_guion"],
        "valid_scenes_at_most_two_attempts": sum(scene["intentos"] <= 2 for scene in valid),
        "valid_scene_rate": sum(scene["intentos"] <= 2 for scene in valid) / len(scenes),
        "scene_first_try_rate": (sum(scene["intentos"] <= 1 for scene in valid) / generated
                                 if generated else None),
        "fallback_scenes": sum(scene["estado"] == "respaldo" for scene in scenes),
    }


def verify(args):
    ffmpeg = ffmpeg_with_subtitles(args.ffmpeg)
    ffprobe = ffmpeg.with_name("ffprobe.exe" if os.name == "nt" else "ffprobe")
    if not ffprobe.is_file():
        ffprobe = shutil.which("ffprobe")
    if not ffprobe:
        raise ValueError("no se encontró ffprobe")
    data_dir = args.data_dir.resolve()
    project, job = project_and_job(data_dir, args.project)
    if project["estado"] != "ENSAMBLADO" or job["status"] != "succeeded":
        raise ValueError(f"sin ensamblado completo ({project['estado']}, {job['status']})")

    beats = project["beats"]
    root = data_dir / "proyectos" / project["id"]
    movie = root / job["result"]["video"]
    ass = root / "work" / f"{movie.stem}.ass"
    probe = json.loads(subprocess.check_output([
        ffprobe, "-v", "error", "-show_streams", "-show_format", "-of", "json", movie,
    ]))
    video = next(stream for stream in probe["streams"] if stream["codec_type"] == "video")
    audio = next(stream for stream in probe["streams"] if stream["codec_type"] == "audio")
    width, height = video["width"], video["height"]
    fps = Fraction(video["r_frame_rate"])
    duration = float(probe["format"]["duration"])
    wav_total = float(sum(wav_duration(root / beat["audio"]["ruta"]) for beat in beats))
    pace = video_pace(project, wav_total)
    expected = wav_total / pace
    frame_duration = float(1 / fps)

    black = subprocess.run([
        ffmpeg, "-hide_banner", "-nostdin", "-i", movie, "-an", "-vf", "blackdetect=d=0",
        "-f", "null", "-",
    ], capture_output=True, text=True, check=True).stderr
    black_intervals = re.findall(r"black_start:\S+ black_end:\S+ black_duration:\S+", black)
    samples = subtitle_samples(ffmpeg, movie, ass, cached_clips(root, beats), width, height)
    checks = {
        "codec_resolution": (video["codec_name"], audio["codec_name"], width, height, fps)
        == ("h264", "aac", 1080, 1920, 30),
        "duration_within_one_frame": all(abs(value - expected) <= frame_duration + 0.000001
                                         for value in [duration, float(video["duration"]),
                                                       float(audio["duration"])]),
        "scene_count": len(beats) >= args.min_scenes and
        all((root / beat["escena"]["png"]["ruta"]).is_file() for beat in beats),
        "no_black_frames": not black_intervals,
        "burned_subtitles": len(samples) == 3 and
        not any(stream["codec_type"] == "subtitle" for stream in probe["streams"]) and
        all(sample["changed_glyph_pixels"] >= 500 and
            sample["changed_glyph_pixels"] >= sample["expected_glyph_pixels"] / 5
            for sample in samples),
    }
    engine = project["ajustes"].get("render_engine", "static_png")
    motion = motion_samples(ffmpeg, movie, beats, root, pace)
    if engine == "animated_html":
        # Movimiento real dentro del propio clip: entrada de elementos, énfasis y cámara.
        checks["animated_motion"] = (
            sum(sample["mean_abs_diff"] >= 0.5 for sample in motion) >= 0.9 * len(motion)
        )
    report = {
        "render_engine": engine, "motion_samples": motion,
        "movie": str(movie), "scenes": len(beats), "duration_s": duration,
        "video_duration_s": float(video["duration"]), "audio_duration_s": float(audio["duration"]),
        "source_wav_total_s": wav_total, "video_pace": pace, "frame_s": frame_duration,
        "black_intervals": black_intervals, "subtitle_samples": samples, "checks": checks,
    }
    if args.real:
        metrics = real_metrics(project)
        report["real"] = metrics
        checks["valid_scene_rate_minimum"] = metrics["valid_scene_rate"] >= 0.9
        checks["scene_first_try_rate_reported"] = metrics["scene_first_try_rate"] is not None
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return all(checks.values())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("data_dir", type=Path)
    parser.add_argument("--project", help="ID del proyecto si el directorio contiene varios")
    parser.add_argument("--ffmpeg", help="ejecutable ffmpeg con libass")
    parser.add_argument("--min-scenes", type=int, default=15)
    parser.add_argument("--real", action="store_true", help="verifica la calidad de escenas del LLM")
    try:
        return 0 if verify(parser.parse_args()) else 1
    except (OSError, ValueError, KeyError, StopIteration, sqlite3.Error, wave.Error,
            subprocess.SubprocessError) as error:
        print(f"verify-render: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
