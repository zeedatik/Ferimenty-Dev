#!/usr/bin/env python3
"""Comprueba el lienzo nativo y las exportaciones de medios reales mediante HTTP."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import time
from urllib.error import HTTPError
import ssl
from urllib.request import Request, urlopen as _urlopen

CTX = None


def urlopen(req, timeout=5):
    return _urlopen(req, timeout=timeout, context=CTX)


ROOT = Path(__file__).resolve().parent.parent
FORMATS = [("9:16", 360, 640), ("16:9", 640, 360), ("1:1", 320, 320), ("4:5", 320, 400)]


def request(url, payload=None, expected=200):
    body = None if payload is None else json.dumps(payload).encode()
    req = Request(url, data=body, headers={"Content-Type": "application/json"})
    try:
        with urlopen(req, timeout=5) as response:
            assert response.status == expected, (url, response.status, expected)
            return json.load(response)
    except HTTPError as error:
        detail = json.load(error)
        assert error.code == expected, (url, error.code, detail)
        return detail


def wait_job(base, job_id):
    deadline = time.monotonic() + 420
    while time.monotonic() < deadline:
        job = request(f"{base}/api/trabajos/{job_id}")
        if job["status"] == "succeeded":
            return job["result"]
        assert job["status"] in ("queued", "running"), job
        time.sleep(0.25)
    raise AssertionError(f"El trabajo {job_id} no terminó")


def digest(path):
    return path.stat().st_mtime_ns, hashlib.sha256(path.read_bytes()).hexdigest()


def ffmpeg_tool(bin_dir, name):
    if bin_dir:
        return str(Path(bin_dir) / name)
    brew = Path("/opt/homebrew/opt/ffmpeg-full/bin") / name
    return str(brew) if brew.is_file() else shutil.which(name) or name


def inspect_video(ffprobe, path, size, duration):
    info = json.loads(subprocess.check_output([
        ffprobe, "-v", "error", "-show_streams", "-show_format", "-of", "json", str(path),
    ]))
    video = next(s for s in info["streams"] if s["codec_type"] == "video")
    audio = next(s for s in info["streams"] if s["codec_type"] == "audio")
    assert (video["width"], video["height"]) == size, (path, size, video)
    assert (video["codec_name"], audio["codec_name"]) == ("h264", "aac")
    assert abs(float(info["format"]["duration"]) - duration) <= 1 / 30, info["format"]


def luma(ffmpeg, video, seconds):
    return subprocess.check_output([
        ffmpeg, "-v", "error", "-ss", str(seconds), "-i", str(video),
        "-frames:v", "1", "-vf", "format=gray", "-f", "rawvideo", "-threads", "1", "-",
    ])


def export(base, project_url, subtitles):
    payload = {"formatos": [
        {"aspecto": aspect, "resolucion": {"ancho": width, "alto": height}}
        for aspect, width, height in FORMATS
    ]}
    if subtitles is not None:
        payload["incluir_subtitulos"] = subtitles
    start = time.monotonic()
    launch = request(project_url + "/exportaciones", payload, 202)
    result = wait_job(base, launch["job_id"])
    seconds = round(time.monotonic() - start, 2)
    return launch["job_id"], result, seconds


def smoke(base, data, ffmpeg, ffprobe, legacy_id, render_engine="static_png", check_pixels=True):
    health = request(base + "/api/salud")
    assert health["adapters"]["llm"].startswith("fake")
    assert health["adapters"]["capture"].startswith("capture-chromium")
    body = {
        "nombre": "Lienzo 4:5 y exportaciones",
        "prompt_inicial": "Una exploradora encuentra una brújula que señala recuerdos.",
        "duracion_objetivo_seg": 30,
    }
    old_id = request(base + "/api/proyectos", body, 201)["id"]
    old_settings = request(base + "/api/proyectos/" + old_id)["ajustes"]
    del old_settings["incluir_subtitulos"]
    legacy = request(base + "/api/proyectos", {**body, "ajustes": old_settings}, 201)["id"]
    assert request(base + "/api/proyectos/" + legacy)["ajustes"]["incluir_subtitulos"]

    exact_settings = {
        **old_settings,
        "nodos_objetivo": 8,
        "render_engine": render_engine,
        "estilo": {"preset": "simple-eficaz", "aspecto": "4:5", "resolucion": {"ancho": 320, "alto": 400}},
    }
    project = request(base + "/api/proyectos", {**body, "ajustes": exact_settings}, 201)
    project_url = base + "/api/proyectos/" + project["id"]
    launched = request(project_url + "/correr-automatico", {"force_approve": True}, 202)
    master = wait_job(base, launched["job_id"])
    before = request(project_url)
    assert before["estado"] == "ENSAMBLADO", before["estado"]
    assert before["ajustes"]["incluir_subtitulos"]
    directory = data / "proyectos" / project["id"]
    master_file = directory / master["video"]
    duration = sum(beat["audio"]["duracion_real_seg"] for beat in before["beats"])
    inspect_video(ffprobe, master_file, (320, 400), duration)
    ass = (directory / "work/video_v1.ass").read_text()
    assert "Dialogue:" in ass and "PlayResX: 320" in ass and "PlayResY: 400" in ass
    sources = {master_file: digest(master_file)}
    for beat in before["beats"]:
        png = directory / beat["escena"]["png"]["ruta"]
        with png.open("rb") as file:
            assert struct.unpack(">II", file.read(24)[16:24]) == (320, 400)
        for path in [png, directory / beat["audio"]["ruta"]]:
            sources[path] = digest(path)

    invalid = request(project_url + "/exportaciones", {
        "formatos": [{"aspecto": "1:1", "resolucion": {"ancho": 320, "alto": 400}}],
    }, 422)
    assert invalid["details"]["errors"][0]["code"] == "invalid_format", invalid

    with_id, with_subs, seconds_on = export(base, project_url, None)
    without_id, without_subs, seconds_off = export(base, project_url, False)
    assert with_subs["incluir_subtitulos"] and not without_subs["incluir_subtitulos"]
    assert len(with_subs["exportaciones"]) == len(without_subs["exportaciones"]) == 4
    renders = request(project_url + "/renders")
    assert len(renders) == 9
    assert request(project_url) == before
    assert all(digest(path) == value for path, value in sources.items())

    events = request(project_url + "/progreso?despues=0")["eventos"]
    export_events = [event for event in events if event["job_id"] in (with_id, without_id)]
    assert export_events and all(event.get("stage") == "assemble" for event in export_events)
    pixels = {}
    for (aspect, width, height), captioned, clean in zip(FORMATS, with_subs["exportaciones"], without_subs["exportaciones"]):
        assert captioned["aspecto"] == clean["aspecto"] == aspect
        assert captioned["nombre"] != clean["nombre"]
        files = [directory / "renders" / entry["nombre"] for entry in (captioned, clean)]
        for path in files:
            inspect_video(ffprobe, path, (width, height), duration)
        # El umbral de luminancia evita atribuir diferencias menores del códec a los glifos.
        pixels[aspect] = max(
            sum(on > 175 and off < 120 for on, off in zip(luma(ffmpeg, files[0], at), luma(ffmpeg, files[1], at)))
            for at in (0.3, 0.8, 1.3)
        )
        assert not check_pixels or pixels[aspect] > 20, pixels
        url = next(render["url"] for render in renders if render["nombre"] == captioned["nombre"])
        with urlopen(Request(base + url, headers={"Range": "bytes=0-15"}), timeout=5) as response:
            assert response.status == 206 and len(response.read()) == 16

    if legacy_id:
        legacy_url = base + "/api/proyectos/" + legacy_id
        legacy_project = request(legacy_url)
        assert legacy_project["ajustes"]["incluir_subtitulos"]
        assert "resolucion" not in legacy_project["ajustes"]["estilo"]
        legacy_directory = data / "proyectos" / legacy_id
        legacy_files = {path: digest(path) for subdir in ("png", "audio", "renders")
                        for path in (legacy_directory / subdir).glob("*") if path.is_file()}
        legacy_job = request(legacy_url + "/exportaciones", {
            "formatos": [{"aspecto": "1:1", "resolucion": {"ancho": 320, "alto": 320}}],
            "incluir_subtitulos": False,
        }, 202)
        wait_job(base, legacy_job["job_id"])
        assert request(legacy_url) == legacy_project
        assert all(digest(path) == recorded for path, recorded in legacy_files.items())

    print(json.dumps({
        "scenes": len(before["beats"]),
        "previous_binary_project_exported": bool(legacy_id),
        "native_canvas": [320, 400],
        "exports": [aspect for aspect, *_ in FORMATS],
        "assets_unchanged": len(sources),
        "subtitle_luma_pixel_differences": pixels,
        "seconds_with_subtitles": seconds_on,
        "seconds_without_subtitles": seconds_off,
    }, indent=2))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", default=ROOT / "target/debug/ferimenty", type=Path)
    parser.add_argument("--ffmpeg-dir", type=Path)
    parser.add_argument("--legacy-bin", type=Path, help="binario v4 para generar un proyecto persistido previo")
    parser.add_argument("--render-engine", choices=["static_png", "animated_html"],
                        default="static_png", help="motor de render del proyecto maestro (contrato v11)")
    parser.add_argument("--no-subtitle-pixels", action="store_true",
                        help="omite la comparación de luminancia de los glifos (falla con FFmpeg 9.1 también en static_png)")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="ferimenty-export-") as temporary:
        data = Path(temporary) / "data"
        legacy_id = None
        if args.legacy_bin:
            old = subprocess.check_output([
                str(args.legacy_bin.resolve()), "run", "--profile", "fake", "--data-dir", str(data),
                "--prompt", "Proyecto anterior al contrato de exportación.", "--seconds", "30",
                "--nodes", "8", "--force-approve",
            ], cwd=ROOT, stderr=subprocess.DEVNULL, text=True)
            legacy_id = next(line.removeprefix("proyecto: ") for line in old.splitlines() if line.startswith("proyecto: "))
        logfile = Path(temporary) / "serve.log"
        with logfile.open("w") as log:
            process = subprocess.Popen([
                str(args.bin.resolve()), "serve", "--profile", "media", "--data-dir", str(data),
                "--bind", "127.0.0.1:0", "--front-dir", str(ROOT / "front"),
            ], cwd=ROOT, stdout=log, stderr=log)
        try:
            for _ in range(200):
                url = next((line.removeprefix("Ferimenty disponible en ") for line in logfile.read_text().splitlines()
                            if line.startswith("Ferimenty disponible en ")), None)
                if url:
                    break
                assert process.poll() is None, logfile.read_text()
                time.sleep(0.1)
            assert url, logfile.read_text()
            global CTX
            CTX = ssl.create_default_context(cafile=str(data / "ferimenty-local.crt"))
            smoke(url, data, ffmpeg_tool(args.ffmpeg_dir, "ffmpeg"), ffmpeg_tool(args.ffmpeg_dir, "ffprobe"), legacy_id,
                  args.render_engine, not args.no_subtitle_pixels)
        finally:
            process.terminate()
            process.wait(timeout=5)


if __name__ == "__main__":
    main()
