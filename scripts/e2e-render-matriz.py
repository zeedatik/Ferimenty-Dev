#!/usr/bin/env python3
"""Verificación de render real por relación de aspecto: voz de macOS, Chromium y ffmpeg reales y LLM simulado,
para aislar lo que NO depende del modelo (docs/continuidad.md, 2026-12-09).

Por cada aspecto (9:16, 16:9, 1:1, 4:5) crea un proyecto, corre guion -> segmentar -> audio -> imágenes y
ensambla DOS veces (sin y con subtítulos). Mide: resolución, audio presente y sin recorte, duración audio/video,
bordes negros, y la caja real de los subtítulos (diferencia entre ambos videos) dentro de márgenes seguros.
Uso desde la raíz: FERIMENTY_PRUEBA_BIN=... python3 -u scripts/e2e-render-matriz.py [aspecto ...]
"""
import json
import os
import pathlib
import re
import ssl
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

root = pathlib.Path.cwd()
ASPECTS = {"9:16": (1080, 1920), "16:9": (1920, 1080), "1:1": (1080, 1080), "4:5": (1080, 1350)}
wanted = sys.argv[1:] or list(ASPECTS)
ENGINE = os.environ.get("FERIMENTY_PRUEBA_MOTOR", "static_png")  # o animated_html (video semi-animado)
PARTS = int(os.environ.get("FERIMENTY_PRUEBA_PARTES", "1"))
out = root / "pruebas" / "render" / "matriz"
out.mkdir(parents=True, exist_ok=True)
data = pathlib.Path(tempfile.mkdtemp(prefix="run-", dir=out))
env = dict(os.environ, FERIMENTY_VOICE_HOME=str(pathlib.Path.home() / "Library/Application Support/Ferimenty"))
binary = os.environ.get("FERIMENTY_PRUEBA_BIN", str(pathlib.Path.home() / ".cache/ferimenty-f02/ferimenty"))
profile = os.environ.get("FERIMENTY_PRUEBA_PERFIL", "scripts/perfiles/render-llm-simulado.toml")
results = []


def check(name, ok, detail=""):
    results.append((name, bool(ok), detail))
    print(("  ok   " if ok else "  FALLO"), name, detail, flush=True)


def run(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def probe(path):
    j = json.loads(run(["ffprobe", "-v", "error", "-print_format", "json", "-show_streams", "-show_format", str(path)]).stdout)
    v = next(s for s in j["streams"] if s["codec_type"] == "video")
    a = next((s for s in j["streams"] if s["codec_type"] == "audio"), None)
    return v, a, float(j["format"].get("duration", 0))


def raw_gray(video_a, video_b, t, width):
    """Diferencia absoluta entre dos videos en el instante t, en gris, reducida a `width` de ancho."""
    cmd = ["ffmpeg", "-v", "error", "-ss", f"{t:.2f}", "-i", str(video_a), "-ss", f"{t:.2f}", "-i", str(video_b),
           "-filter_complex", f"[0:v][1:v]blend=all_mode=difference,format=gray,scale={width}:-2:flags=area[o]",
           "-map", "[o]", "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "gray", "-"]
    r = subprocess.run(cmd, capture_output=True)
    return r.stdout


def bbox(buf, width):
    height = len(buf) // width
    xs, ys = [], []
    for i, p in enumerate(buf):
        if p > 40:
            xs.append(i % width)
            ys.append(i // width)
    if not xs:
        return None
    return min(xs) / width, min(ys) / height, (max(xs) + 1) / width, (max(ys) + 1) / height


with tempfile.TemporaryDirectory() as tmp:
    tmp = pathlib.Path(tmp)
    cert, key, config = tmp / "cert.pem", tmp / "key.pem", tmp / "openssl.cnf"
    config.write_text("[req]\nprompt=no\ndistinguished_name=dn\nx509_extensions=ext\n[dn]\nCN=localhost\n[ext]\nsubjectAltName=IP:127.0.0.1\n")
    subprocess.run(["/usr/bin/openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1", "-keyout", key, "-out", cert, "-config", config],
                   check=True, capture_output=True)
    context = ssl.create_default_context(cafile=str(cert))
    with (data / "server.log").open("w") as log:
        server = subprocess.Popen([binary, "serve", "--profile", profile, "--data-dir", data, "--bind", "127.0.0.1:0",
                                   "--tls-cert", cert, "--tls-key", key], env=env, stdout=log, stderr=log)
        try:
            base = None
            for _ in range(150):
                m = re.search(r"Ferimenty disponible en (https://\S+)", (data / "server.log").read_text())
                if m:
                    base = m[1]
                    break
                if server.poll() is not None:
                    raise RuntimeError((data / "server.log").read_text())
                time.sleep(.1)
            assert base, "sin puerto"

            def api(path, body=None, method=None):
                req = urllib.request.Request(base + "/api" + path, data=None if body is None else json.dumps(body).encode(),
                                             headers={"Content-Type": "application/json"}, method=method)
                try:
                    with urllib.request.urlopen(req, context=context, timeout=300) as r:
                        return json.load(r)
                except urllib.error.HTTPError as e:
                    raise RuntimeError(f"{method or req.get_method()} {path}: {e.code}: {e.read().decode()}") from e

            def stage(pid, name, body=None):
                ticket = api(f"/proyectos/{pid}/etapas/{name}", body or {})["job_id"]
                end = time.monotonic() + 1200
                while time.monotonic() < end:
                    job = api(f"/trabajos/{ticket}")
                    if job["status"] == "succeeded":
                        return job
                    if job["status"] in {"failed", "canceled", "interrupted"}:
                        raise RuntimeError(job)
                    time.sleep(1)
                raise RuntimeError(f"{name}: tiempo agotado")

            for aspect in wanted:
                w, h = ASPECTS[aspect]
                print(f"\n== {aspect} ({w}x{h})", flush=True)
                p = api("/proyectos", {"nombre": f"matriz-{aspect}", "prompt_inicial": "Cómo funciona un faro en una noche de tormenta, explicado con calma.", "duracion_objetivo_seg": 40})
                pid = p["id"]
                st = api(f"/proyectos/{pid}")["ajustes"]
                st["estilo"]["aspecto"] = aspect
                st.update(nodos_objetivo=5, densidad={"modo": "cantidad"}, incluir_subtitulos=False, render_engine=ENGINE, partes_video=PARTS)
                api(f"/proyectos/{pid}", {"ajustes": st}, method="PATCH")
                job = stage(pid, "guion")
                api(f"/proyectos/{pid}/guion/aprobar", {"version": job["result"]["best_version"]})
                for name in ("segmentar", "audio", "imagenes"):
                    stage(pid, name)
                proj = api(f"/proyectos/{pid}")
                beats = proj["beats"]
                pngs = [(data / "proyectos" / pid / b["escena"]["png"]["ruta"]) for b in beats]
                check(f"{aspect}: {len(beats)} escenas con PNG", all(x.is_file() for x in pngs))
                for x in pngs[:2]:
                    v, _, _ = probe(x)
                    check(f"{aspect}: PNG {x.name} mide {w}x{h}", (v["width"], v["height"]) == (w, h), f"{v['width']}x{v['height']}")
                audio_sum = sum(b.get("audio", {}).get("duracion_real_seg", 0) for b in beats)
                check(f"{aspect}: todas las escenas tienen audio", audio_sum > 1 and all(b.get("audio", {}).get("duracion_real_seg", 0) > 0 for b in beats), f"{audio_sum:.1f}s")
                videos = {}
                for subs in (False, True):
                    st = api(f"/proyectos/{pid}")["ajustes"]
                    st["incluir_subtitulos"] = subs
                    api(f"/proyectos/{pid}", {"ajustes": st}, method="PATCH")
                    stage(pid, "ensamblar")
                    found = sorted((data / "proyectos" / pid / "renders").glob("video_v*.mp4"), key=lambda q: q.stat().st_mtime)
                    version = re.match(r"video_v(\d+)", found[-1].name)[1]
                    group = sorted(q for q in found if re.match(rf"video_v{version}(?:\D|$)", q.name))
                    check(f"{aspect}: {PARTS} parte(s) de video generadas ({'con' if subs else 'sin'} subtítulos)", len(group) == PARTS, ", ".join(q.name for q in group))
                    videos[subs] = group
                    for i, q in enumerate(group):
                        pathlib.Path(out / f"{aspect.replace(':', 'x')}-{'con' if subs else 'sin'}-{ENGINE}-p{i + 1}.mp4").write_bytes(q.read_bytes())
                for label, group in (("sin subtítulos", videos[False]), ("con subtítulos", videos[True])):
                    total = 0.0
                    for video in group:
                        v, a, dur = probe(video)
                        total += dur
                        check(f"{aspect} {label}: {video.name} resolución {w}x{h}", (v["width"], v["height"]) == (w, h), f"{v['width']}x{v['height']}")
                        check(f"{aspect} {label}: {video.name} audio AAC presente", a is not None and a["codec_name"] == "aac", str(a and a["codec_name"]))
                        vol = run(["ffmpeg", "-v", "info", "-i", str(video), "-af", "volumedetect", "-vn", "-f", "null", "-"]).stderr
                        mean = re.search(r"mean_volume: (-?[\d.]+) dB", vol)
                        peak = re.search(r"max_volume: (-?[\d.]+) dB", vol)
                        check(f"{aspect} {label}: {video.name} audio audible y sin recorte", mean and peak and float(mean[1]) > -45 and float(peak[1]) < -0.05, f"media {mean and mean[1]} dB, pico {peak and peak[1]} dB")
                        crop = run(["ffmpeg", "-v", "info", "-ss", "1", "-i", str(video), "-vf", "cropdetect=24:2:0", "-frames:v", "20", "-f", "null", "-"]).stderr
                        crops = re.findall(r"crop=(\d+):(\d+):(\d+):(\d+)", crop)
                        full = crops and all(abs(int(c[0]) - w) <= 4 and abs(int(c[1]) - h) <= 4 for c in crops[-5:])
                        check(f"{aspect} {label}: {video.name} sin bordes negros", full, str(crops[-1:]))
                    check(f"{aspect} {label}: duración total ≈ suma de audios", abs(total - audio_sum) < 1.5 * PARTS, f"video {total:.2f}s, audios {audio_sum:.2f}s")
                # Subtítulos: la caja real, medida con la diferencia entre los dos videos (primera parte).
                v_off, v_on = videos[False][0], videos[True][0]
                _, _, dur = probe(v_on)
                width = 270
                boxes = []
                for k in range(1, 11):
                    t = dur * k / 11
                    box = bbox(raw_gray(v_off, v_on, t, width), width)
                    if box:
                        boxes.append(box)
                check(f"{aspect}: hay subtítulos visibles en la mayor parte del video", len(boxes) >= 6, f"{len(boxes)}/10 instantes")
                if boxes:
                    left = min(b[0] for b in boxes); right = max(b[2] for b in boxes)
                    top = min(b[1] for b in boxes); bottom = max(b[3] for b in boxes)
                    check(f"{aspect}: subtítulos dentro de los márgenes laterales (≥3 %)", left >= 0.03 and right <= 0.97, f"izq {left:.1%}, der {right:.1%}")
                    check(f"{aspect}: subtítulos dentro de la zona segura vertical", top >= 0.03 and bottom <= 0.95, f"arriba {top:.1%}, abajo {bottom:.1%}")
                    centers = [(b[0] + b[2]) / 2 for b in boxes]
                    check(f"{aspect}: subtítulos centrados", all(abs(c - 0.5) < 0.08 for c in centers), f"centros {min(centers):.2f}..{max(centers):.2f}")
                    heights = [b[3] - b[1] for b in boxes]
                    check(f"{aspect}: subtítulos de una o dos líneas (alto < 20 %)", max(heights) < 0.20, f"máx {max(heights):.1%}")
            (data / "resultados.json").write_text(json.dumps([{"prueba": n, "ok": o, "detalle": d} for n, o, d in results], ensure_ascii=False, indent=2))
            failed = [r for r in results if not r[1]]
            print(f"\nRESULTADO: {len(results) - len(failed)}/{len(results)} comprobaciones ok. Evidencia: {data}", flush=True)
            raise SystemExit(1 if failed else 0)
        finally:
            if server.poll() is None:
                server.terminate()
                try:
                    server.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    server.kill()
