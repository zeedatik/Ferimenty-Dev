#!/usr/bin/env python3
"""Recorrido completo idea -> guion -> aprobación -> segmentación -> voz -> imágenes con casos nuevos.

Derivado de scripts/e2e-video-dialogue.py (rama de ideas). Lee los casos de
bench/fidelidad/fixtures/ideas-ineditas.json (o FERIMENTY_PRUEBA_IDEAS_FIXTURE). Ver
docs/contratos/FIDELIDAD-PROTOCOLO-DE-ITERACION.md. Ejecutar desde la raíz del repositorio con
FERIMENTY_PRUEBA_IDEAS=1, FERIMENTY_PRUEBA_BIN y FERIMENTY_PRUEBA_PERFIL; FERIMENTY_PRUEBA_CASO elige uno.
"""
"""Prueba local del guion y las dos voces. Ejecutar desde la raíz tras compilar ferimenty."""
import json
import os
import pathlib
import re
import sqlite3
import ssl
import subprocess
import tempfile
import time
import urllib.error
import urllib.request

root = pathlib.Path.cwd()
editorial = os.environ.get("FERIMENTY_PRUEBA_EDITORIAL") == "1"
visual = os.environ.get("FERIMENTY_PRUEBA_VISUAL") == "1"
ideas = os.environ.get("FERIMENTY_PRUEBA_IDEAS") == "1"
out = root / "pruebas" / ("ideas-a-imagen" if ideas else "visual-inedita" if visual else "formatos-editoriales" if editorial else "revision-video-v1")
out.mkdir(exist_ok=True, parents=True)
if os.environ.get("FERIMENTY_PRUEBA_ESPERAR") == "1":
    live_db = pathlib.Path.home() / "Library/Application Support/Ferimenty/ferimenty.db"
    if live_db.exists():
        for attempt in range(360):
            with sqlite3.connect(live_db.as_uri() + "?mode=ro", uri=True) as database:
                occupied = database.execute("SELECT 1 FROM jobs WHERE status IN ('running', 'queued') LIMIT 1").fetchone()
            if not occupied:
                break
            if attempt == 0:
                print("En espera de la generación que está abierta en la app.", flush=True)
            time.sleep(20)
        else:
            raise RuntimeError("La generación de la app sigue en curso después de dos horas.")
data = pathlib.Path(tempfile.mkdtemp(prefix="run-", dir=out))
env = dict(os.environ, FERIMENTY_VOICE_HOME=str(pathlib.Path.home() / "Library/Application Support/Ferimenty"))
with tempfile.TemporaryDirectory() as tmp:
    tmp = pathlib.Path(tmp)
    cert = tmp / "cert.pem"
    key = tmp / "key.pem"
    config = tmp / "openssl.cnf"
    config.write_text("[req]\nprompt=no\ndistinguished_name=dn\nx509_extensions=ext\n[dn]\nCN=localhost\n[ext]\nsubjectAltName=IP:127.0.0.1\n")
    subprocess.run(["/usr/bin/openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                    "-days", "1", "-keyout", key, "-out", cert, "-config", config],
                   check=True, capture_output=True)
    context = ssl.create_default_context(cafile=str(cert))
    with (data / "server.log").open("w") as log:
        binary = os.environ.get("FERIMENTY_PRUEBA_BIN", "releases/Mac/Ferimenty.app/Contents/Resources/ferimenty")
        profile = os.environ.get("FERIMENTY_PRUEBA_PERFIL", "dev-mac")
        server = subprocess.Popen([binary, "serve", "--profile", profile,
            "--data-dir", data, "--bind", "127.0.0.1:0", "--tls-cert", cert, "--tls-key", key],
            env=env, stdout=log, stderr=log)
        try:
            for _ in range(120):
                result = re.search(r"Ferimenty disponible en (https://\S+)", (data / "server.log").read_text())
                if result:
                    base = result[1]
                    break
                if server.poll() is not None:
                    raise RuntimeError((data / "server.log").read_text())
                time.sleep(.1)
            else:
                raise RuntimeError("Servidor sin puerto asignado")

            def api(path, body=None, method=None):
                request = urllib.request.Request(base + "/api" + path, data=None if body is None else json.dumps(body).encode(),
                    headers={"Content-Type": "application/json"}, method=method)
                try:
                    with urllib.request.urlopen(request, context=context, timeout=180) as response:
                        return json.load(response)
                except urllib.error.HTTPError as error:
                    raise RuntimeError(f"{method or request.get_method()} {path}: {error.code}: {error.read().decode()}") from error

            def stage(pid, name):
                ticket = api(f"/proyectos/{pid}/etapas/{name}", {})["job_id"]
                previous = None
                retried = False
                deadline = time.monotonic() + 2700
                while time.monotonic() < deadline:
                    job = api(f"/trabajos/{ticket}")
                    if job["message"] != previous:
                        print(name, job["message"], flush=True)
                        previous = job["message"]
                    if job["status"] == "succeeded":
                        return job
                    if job["status"] == "failed" and (job["error"] or {}).get("code") == "RESOURCE_BUSY":
                        if not retried:
                            print("Esperando el turno local de Ferimenty.", flush=True)
                            retried = True
                        time.sleep(4)
                        ticket = api(f"/proyectos/{pid}/etapas/{name}", {})["job_id"]
                        continue
                    if job["status"] in {"failed", "canceled", "interrupted"}:
                        raise RuntimeError(job)
                    time.sleep(1)
                raise RuntimeError(f"{name}: tiempo agotado")

            def create(label, prompt, nodes=8, effort="low"):
                p = api("/proyectos", {"nombre": label, "prompt_inicial": prompt, "duracion_objetivo_seg": 32})
                pid = p["id"]
                settings = api(f"/proyectos/{pid}")["ajustes"]
                settings.update(nodos_objetivo=nodes, densidad={"modo": "cantidad"}, max_iteraciones_guion=2,
                                esfuerzo=effort, profundidad_historia="low", umbral_aprobacion_guion=7)
                modo_voz = os.environ.get("FERIMENTY_PRUEBA_MODO_VOZ")
                if modo_voz == "ninguno":
                    settings.pop("modo_voz", None)  # como un proyecto anterior: sin formato de voz
                elif modo_voz:
                    settings["modo_voz"] = modo_voz
                api(f"/proyectos/{pid}", {"ajustes": settings}, method="PATCH")
                return pid

            def script(pid, label):
                job = stage(pid, "guion")
                p = api(f"/proyectos/{pid}")
                version = job["result"]["best_version"]
                saved = next(row for row in p["guion"]["versiones"] if row["version"] == version)
                (data / (label + ".json")).write_text(json.dumps(saved, ensure_ascii=False, indent=2))
                print(label, saved["texto"].splitlines()[0], flush=True)
                if os.environ.get("FERIMENTY_PRUEBA_HASTA") == "guion":
                    print(f"Evidencia: {data}", flush=True)
                    raise SystemExit(0)  # mediciones cortas del escritor: solo el guion de un caso
                return version

            if ideas:
                fixture_ideas = pathlib.Path(os.environ.get(
                    "FERIMENTY_PRUEBA_IDEAS_FIXTURE", root / "bench/fidelidad/fixtures/ideas-ineditas.json"))
                fixture = json.loads(fixture_ideas.read_text(encoding="utf-8"))
                cases = fixture["casos"]
                case_meta = fixture.get("meta", {})
                selected = os.environ.get("FERIMENTY_PRUEBA_CASO")
                effort = os.environ.get("FERIMENTY_PRUEBA_ESFUERZO", "low")
                if selected is not None and selected not in cases:
                    raise ValueError(f"Caso desconocido: {selected}")
                if effort not in ("low", "medium", "high"):
                    raise ValueError(f"Esfuerzo desconocido: {effort}")
                for label, prompt in cases.items():
                    if selected not in (None, label):
                        continue
                    pid = create(label, prompt, nodes=int(case_meta.get(label, {}).get("planos", 3)), effort=effort)
                    version = script(pid, f"{label}-{effort}-guion")
                    api(f"/proyectos/{pid}/guion/aprobar", {"version": version})
                    for name in ("segmentar", "audio", "imagenes"):
                        stage(pid, name)
                    project = api(f"/proyectos/{pid}")
                    (data / f"{label}-{effort}.json").write_text(json.dumps(project, ensure_ascii=False, indent=2))
                    assert project["beats"], pid
                    for beat in project["beats"]:
                        scene = beat["escena"]
                        assert (data / "proyectos" / pid / scene["png"]["ruta"]).is_file(), beat["id"]
                        spec = scene["spec"]
                        direction = scene.get("direction") or {}
                        warnings = (scene.get("informe") or {}).get("warnings", [])
                        print(beat["id"], scene["estado"],
                              (direction.get("visual_action") or {}).get("subject"),
                              [c["id"] for c in spec["cast"]],
                              [p["id"] for p in spec["props"]],
                              [w["code"] for w in warnings], flush=True)
                print(f"Evidencia: {data}", flush=True)
                raise SystemExit(0)

            if visual:
                selected = os.environ.get("FERIMENTY_PRUEBA_CASO")
                fixture = pathlib.Path(os.environ.get(
                    "FERIMENTY_PRUEBA_FIXTURE", root / "bench/fidelidad/fixtures/editorial-inedita.json"
                ))
                cases = json.loads(fixture.read_text())
                replays = {"sobre-reencuadre": ("sobre-en-invernadero", -1),
                           "canal-reencuadre": ("documental-canal", 0)}
                if selected in replays:
                    origin, index = replays[selected]
                    original = next(case for case in cases if case["id"] == origin)
                    cases = [dict(original, id=selected, scenes=[original["scenes"][index]])]
                saved_scene = None
                if selected in ("wifi-composicion", "sobre-composicion"):
                    path = pathlib.Path(os.environ["FERIMENTY_PRUEBA_SPEC"])
                    saved_scene = json.loads(path.read_text())["beats"][0]["escena"]["spec"]
                    origin = "wifi-mecanismo" if selected.startswith("wifi") else "sobre-en-invernadero"
                    original = next(case for case in cases if case["id"] == origin)
                    cases = [dict(original, id=selected, scenes=original["scenes"][-1:])]
                for case in cases:
                    label = case["id"]
                    if selected not in (None, "escenas", label):
                        continue
                    preset = os.environ.get("FERIMENTY_PRUEBA_PRESET", case["preset"])
                    initial = api("/proyectos", {"nombre": label, "prompt_inicial": case["idea"], "duracion_objetivo_seg": 30})
                    pid = initial["id"]
                    with sqlite3.connect(data / "ferimenty.db") as db:
                        row, = db.execute("SELECT doc FROM projects WHERE id=?", (pid,)).fetchone()
                        project = json.loads(row)
                        project["ajustes"]["estilo"]["preset"] = preset
                        project["personajes"] = [{"nombre": item["name"], "descripcion": item["anchor"], "symbol_id": item["symbol_id"]} for item in case["cast"]]
                        project["beats"] = [{"id": f"b{i:02}", "texto_narracion": scene["text"], "concepto": scene["concept"], "tipo": scene["type"], "emocion": "calm", "fase": "concepto", "personajes_presentes": scene["cast"], "duracion_estimada_seg": max(2, len(scene["text"].split()) / 2.7), "audio": None, "escena": None} for i, scene in enumerate(case["scenes"], 1)]
                        for beat, scene in zip(project["beats"], case["scenes"]):
                            if split := scene.get("visual_split"):
                                beat["visual_split"] = split
                        needs_audio = any(beat.get("visual_split") for beat in project["beats"])
                        project["estado"] = "SEGMENTADO" if needs_audio else "AUDIO_LISTO"
                        project["siguiente_beat"] = len(project["beats"]) + 1
                        project["guion"] = {"version_aprobada": 1, "aprobado_por_usuario": True, "versiones": [{"version": 1, "texto": "\n\n".join(s["text"] for s in case["scenes"]), "creado_en": project["creado_en"], "story_memory": {"setting": {"place": "", "era": "", "backdrop": ""}, "cast": case["cast"], "style": {"preset": preset, "palette": []}}}]}
                        db.execute("UPDATE projects SET doc=?, estado=? WHERE id=?", (json.dumps(project, ensure_ascii=False), project["estado"], pid))
                    print(label, pid, flush=True)
                    if saved_scene is None:
                        if needs_audio:
                            stage(pid, "audio")
                        stage(pid, "imagenes")
                    else:
                        capture = api(f"/proyectos/{pid}/escenas/b01/spec?nivel=completo", saved_scene, method="PUT")
                        assert capture["ok"] and capture["png"], capture
                    result = api(f"/proyectos/{pid}")
                    (data / (label + ".json")).write_text(json.dumps(result, ensure_ascii=False, indent=2))
                if selected in (None, "wifi"):
                    label = "wifi"
                    pid = create(label, "¿Cómo funciona el Wi-Fi en casa? Explica que el teléfono intercambia señales de radio con el router, cómo viajan esas señales y qué hace el router con los datos. Cierra con el ejemplo de abrir una foto desde otra habitación. Distingue la conexión Wi-Fi del acceso a internet.", nodes=3)
                    version = script(pid, label)
                    api(f"/proyectos/{pid}/guion/aprobar", {"version": version})
                    for name in ("segmentar", "audio", "imagenes", "ensamblar"):
                        stage(pid, name)
                    (data / "wifi-proyecto.json").write_text(json.dumps(api(f"/proyectos/{pid}"), ensure_ascii=False, indent=2))
                print(f"Evidencia: {data}", flush=True)
                raise SystemExit(0)

            if editorial:
                cases = [
                    ("documental", "Documental sobre Forest City. Usa estos hechos: se construyó sobre islas artificiales en Malasia cerca de Singapur. Se planeó como ciudad residencial y durante sus primeros años se ocuparon pocas viviendas. Explica el contraste entre la ambición y el resultado. Evita cifras y causas que no se han dado."),
                    ("explicativo", "¿Cómo funciona una brújula? Explica qué hace girar la aguja, cómo se orienta con el campo de la Tierra y cómo se usa para encontrar el norte. Termina con un ejemplo sencillo."),
                    ("historia", "Una historia sobre un reparador de paraguas que encuentra una carta escondida en un mango y tiene que decidir si entregarla antes de que salga el último tren."),
                ]
                for label, prompt in cases:
                    if os.environ.get("FERIMENTY_PRUEBA_CASO") not in (None, label):
                        continue
                    pid = create(label, prompt, nodes=4)
                    version = script(pid, label)
                    if label == "documental":
                        text = json.loads((data / "documental.json").read_text())["texto"]
                        assert not re.search(r"[0-9]", text), text
                    if label == "explicativo" and os.environ.get("FERIMENTY_PRUEBA_RENDER") == "1":
                        api(f"/proyectos/{pid}/guion/aprobar", {"version": version})
                        for name in ("segmentar", "audio", "imagenes", "ensamblar"):
                            stage(pid, name)
                        video = next((data / "proyectos" / pid / "renders").glob("video_v*.mp4"))
                        packets = subprocess.check_output(["ffprobe", "-v", "error", "-select_streams", "a", "-show_packets", "-show_entries", "packet=pts", "-of", "json", video])
                        points = [int(packet["pts"]) for packet in json.loads(packets)["packets"]]
                        assert len(points) > 2 and all(b-a == 1024 for a, b in zip(points, points[1:]))
                        print("MP4 explicativo con AAC continuo:", video, flush=True)
                print(f"Evidencia: {data}", flush=True)
                raise SystemExit(0)

            result = create("La compuerta", "Un intercambio de diálogo entre Inés, una técnica, y Darío, un cuidador. Al cerrarse una compuerta de agua, encuentran un perro al otro lado. Cada uno propone una decisión distinta y al final, juntos, salvan al perro. Inés y Darío hablan de forma directa con sus propias voces. Narración en español.")
            rev = script(result, "dialogo")
            api(f"/proyectos/{result}/guion/aprobar", {"version": rev})
            stage(result, "segmentar")
            sections = api(f"/proyectos/{result}")["beats"]
            voices = {}
            for beat in sections:
                if beat.get("voz"):
                    for speaker in beat["personajes_presentes"]:
                        voices.setdefault(speaker.casefold(), set()).add(beat["voz"]["builtin"])
            assert voices.get("inés") == {"qwen-es-f"}, voices
            assert voices.get("darío") == {"qwen-es-m"}, voices
            assert not any("[voz " in x["texto_narracion"].lower() for x in sections)
            (data / "turnos.json").write_text(json.dumps(sections, ensure_ascii=False, indent=2))
            print("Asignación:", voices, flush=True)
            stage(result, "audio")
            rendered = api(f"/proyectos/{result}")["beats"]
            assert all(x.get("audio", {}).get("duracion_real_seg", 0) > 0 for x in rendered)
            (data / "turnos-con-audio.json").write_text(json.dumps(rendered, ensure_ascii=False, indent=2))
            if os.environ.get("FERIMENTY_PRUEBA_RENDER") == "1":
                stage(result, "imagenes")
                stage(result, "ensamblar")
                video = next((data / "proyectos" / result / "renders").glob("video_v*.mp4"))
                subprocess.run(["ffmpeg", "-v", "error", "-i", video,
                                "-vf", "fps=1/4,scale=180:320,tile=4x2", "-frames:v", "1",
                                data / "dialogo-contacto.png"], check=True)
            generated_names = set()
            for label, prompt in [
                ("radio", "Un radio viejo en un mercado transmite la voz de su dueño anunciando que una tormenta se acerca. Sin nombres dados. El protagonista descubre que la voz viene de una grabación de hace cuarenta años y la usa para avisar a quienes están en el mercado."),
                ("reloj", "En un taller de relojes un visitante trae una pieza que se detiene cada vez que alguien miente. Una persona descubre que su hermana ocultó una carta. Al final se entienden y guardan la carta juntos. Sin nombres dados."),
                ("azotea", "La cuidadora de un edificio encuentra un nido sobre el depósito de agua. Alguien tiene que vaciarlo ese día. Busca una forma de retrasar el trabajo y avisa a los vecinos sin dar la ubicación del nido. Sin nombres dados."),
            ]:
                pid = create(label, prompt)
                version = script(pid, label)
                memory = api(f"/proyectos/{pid}/guion/memoria?version={version}")
                (data / (label + "-memoria.json")).write_text(json.dumps(memory, ensure_ascii=False, indent=2))
                protagonist = ((memory.get("memoria") or {}).get("protagonist") or {}).get("name")
                if protagonist:
                    generated_names.add(protagonist.casefold())
            print("Nombres generados:", sorted(generated_names), flush=True)
            assert len(generated_names) >= 2, generated_names
            print(f"Evidencia: {data}", flush=True)
        finally:
            if server.poll() is None:
                server.terminate()
                try:
                    server.wait(timeout=15)
                except subprocess.TimeoutExpired:
                    server.kill()
                    server.wait()
