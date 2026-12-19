#!/usr/bin/env python3
"""Ronda 4: autoría de escenas `single` frente a `two_stage` con Qwen3-4B instruct real.

Levanta `ferimenty serve` (perfil dev-mac con un proxy de registro entre Ferimenty y Ollama),
crea dos proyectos de una misma historia (dos estilos), les inyecta la memoria aprobada del guion
(como la dejaría el guionista), y ejecuta la etapa `scenes` completa en cada modo (una sola carga
pesada por ejecución). Registra intentos, validez al primer intento, tiempo por escena y tokens/s.

Uso: run_ronda4.py --bin RUTA/ferimenty --out DIR_BENCH [--only a:single]
NO compilar mientras corre (Qwen en memoria). Requiere Ollama en :11434 con el modelo instruct.
"""
import ssl
import urllib.parse
import argparse, http.client, json, os, re, shutil, sqlite3, subprocess, sys, tempfile, threading, time, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
OLLAMA = ("127.0.0.1", 11434)
PROXY_PORT = 11435
CALLS = []  # registro del proxy
SCENE_THINKING_TOKENS = 0
COUNTERS = ("eval_count", "eval_duration", "prompt_eval_count", "prompt_eval_duration",
            "load_duration", "total_duration")


def ollama_json(path, payload):
    conn = http.client.HTTPConnection(*OLLAMA, timeout=900)
    try:
        conn.request("POST", path, json.dumps(payload).encode(), {"Content-Type": "application/json"})
        response = conn.getresponse()
        return response.status, json.loads(response.read())
    finally:
        conn.close()


def reasoned_scene(request, budget):
    """Acota la deliberación y conserva el presupuesto original para el JSON de la escena."""
    first = {**request, "stream": False, "think": True,
             "options": {**request["options"], "num_predict": budget}}
    first.pop("format", None)
    status, thought = ollama_json("/api/chat", first)
    if status != 200:
        return status, thought, 0, thought, 1
    partial = (thought.get("message") or {}).get("thinking", "")
    messages = "".join(f"<|im_start|>{m['role']}\n{m['content']}<|im_end|>\n"
                       for m in request["messages"])
    raw = (f"{messages}<|im_start|>assistant\n<think>\n{partial}\n"
           "He agotado el tiempo de razonamiento. Ahora entrego el JSON final.\n</think>\n\n")
    visible = {k: v for k, v in request.items() if k not in ("messages", "think")}
    visible.update(prompt=raw, raw=True, stream=False)
    status, answer = ollama_json("/api/generate", visible)
    if status == 200:
        answer["message"] = {"role": "assistant", "content": answer.pop("response", "")}
    measured = {key: thought[key] + answer[key]
                for key in COUNTERS if type(thought.get(key)) is int and type(answer.get(key)) is int}
    return status, answer, len(partial), measured, 2

# ---------------------------------------------------------------- historia de ejemplo
MEMORY_SETTING = {"place": "Hospital del pueblo", "era": "Actual", "backdrop": "Pasillo azul con un ventanal y una alarma en la pared"}
CAST = [
    {"name": "Sabio", "symbol_id": "sabio", "anchor": "Gafas y un libro antiguo bajo el brazo", "accessories": []},
    {"name": "Doctor", "symbol_id": "doctor", "anchor": "Bata naranja, espejo frontal y su lupa siempre a mano", "accessories": ["lupa"]},
    {"name": "Enemigo", "symbol_id": "enemigo", "anchor": "Verde con espinas y mirada amenazante", "accessories": []},
]
TONES = ["suspenso", "misterio"]
PERSONAJES = [
    {"nombre": "sabio", "descripcion": "Gafas y un libro antiguo bajo el brazo", "symbol_id": "sabio"},
    {"nombre": "doctor", "descripcion": "Bata naranja, espejo frontal y su lupa", "symbol_id": "doctor"},
    {"nombre": "enemigo", "descripcion": "Verde con espinas y mirada amenazante", "symbol_id": "enemigo"},
]
# (clave, origen, dificultad, beat)
def beat(i, tipo, fase, emocion, concepto, texto, personajes, dur):
    return {"id": f"b{i:02d}", "texto_narracion": texto, "concepto": concepto, "tipo": tipo, "emocion": emocion,
            "fase": fase, "personajes_presentes": personajes, "duracion_estimada_seg": dur, "audio": None, "escena": None}

PROJECTS = {
    "A": {"preset": "simple-eficaz", "aspecto": "9:16", "palette": ["blanco", "teal", "granate"], "beats": [
        ("t1", "ronda3 fácil", beat(1, "solo", "gancho", "calm", "el sabio abre un libro antiguo",
            "El sabio abre un libro antiguo y sonríe: hoy toca aprender algo nuevo.", ["sabio"], 4.8)),
        ("t3", "ronda3 difícil", beat(2, "stat", "peligro", "tension", "3 de cada 10 ignoran la alarma",
            "El sabio revela que 3 de cada 10 personas ignoran la alarma, mientras el doctor, pequeño frente a una nube enorme, mira el reloj preocupado.", ["sabio", "doctor"], 8.0)),
        ("n6", "nueva muy difícil", beat(3, "stat", "cierre", "revelation", "9 de cada 10 doctores revisan la alarma",
            "9 de cada 10 doctores revisan la alarma cada día; el sabio anota el dato en su libro mientras el reloj marca las ocho.", ["sabio", "doctor"], 7.0)),
    ]},
    "B": {"preset": "comic-warm", "aspecto": "16:9", "palette": ["sepia", "ocre", "cafe"], "beats": [
        ("t2", "ronda3 media", beat(1, "compare", "mecanismo", "tension", "enemigo enorme, doctor pequeño, campana",
            "El enemigo, enorme, vigila la campana de alarma mientras el doctor, pequeño, intenta calmarlo.", ["enemigo", "doctor"], 5.9)),
        ("n4", "nueva media", beat(2, "prop", "ejemplo", "revelation", "la lupa descubre una nube en el reloj",
            "La lupa del doctor revela una nube diminuta pegada al reloj de la pared.", ["doctor"], 4.5)),
        ("n5", "nueva difícil", beat(3, "duo", "peligro", "tension", "enemigo gigante frente al doctor",
            "Cuando suena la campana, el sabio se tapa los oídos y el enemigo, gigante, se ríe del doctor, que apenas le llega al tobillo.", ["enemigo", "doctor"], 7.5)),
    ]},
}

# ---------------------------------------------------------------- proxy de registro
class Proxy(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def handle(self):
        try:
            super().handle()
        except (BrokenPipeError, ConnectionResetError):
            # Ferimenty cancela el stream al alcanzar el presupuesto de razonamiento.
            self.close_connection = True

    def _forward(self):
        n = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(n) if n else b""
        rec = {"path": self.path, "t0": time.time()}
        ollama_call = self.path in ("/api/chat", "/api/generate") and bool(body)
        j = json.loads(body) if ollama_call else {}
        generating = self.path == "/api/chat" or bool(j.get("prompt"))
        if ollama_call:
            rec.update(kind="generation" if generating else "control", upstream_calls=1)
        if ollama_call and generating:
            rec.update(model=j.get("model"), think=bool(SCENE_THINKING_TOKENS or j.get("think")))
            if self.path == "/api/chat":
                messages = {message["role"]: message["content"] for message in j.get("messages", [])}
                system, usr = messages.get("system", ""), messages.get("user", "")
            else:
                raw = j["prompt"]
                system = raw.partition("<|im_start|>system\n")[2].partition("<|im_end|>")[0]
                usr = raw.partition("<|im_start|>user\n")[2].partition("<|im_end|>")[0]
            sys_txt = system[:60]
            m = re.search(r"beat_id: (b\d+)", usr)
            h = re.search(r"HALLAZGOS[^\n]*\n?[^\n]*", usr)
            rec["hallazgos"] = h.group(0)[:700] if h else None
            rec.update(beat=m.group(1) if m else None, system=sys_txt, options=j.get("options"), user_chars=len(usr),
                       system_chars=len(system))
            rec["role"] = ("director" if "director de escena" in sys_txt or sys_txt.startswith("PIENSA COMO DIRECTOR") else
                           "dibujante" if "ilustrador vectorial" in sys_txt else
                           "autor2" if "autor de escenas" in sys_txt else
                           "autor1" if sys_txt.startswith("Diriges") else
                           "corrector" if sys_txt.startswith("Corriges") else "otro")
            if SCENE_THINKING_TOKENS and self.path == "/api/chat":
                status, answer, thought_chars, measured, count = reasoned_scene(j, SCENE_THINKING_TOKENS)
                rec.update({k: measured.get(k) for k in COUNTERS})
                rec.update(content=(answer.get("message") or {}).get("content", "")[:6000],
                           thought_chars=thought_chars, upstream_calls=count,
                           done_reason=answer.get("done_reason"), t1=time.time())
                CALLS.append(rec)
                data = (json.dumps(answer) + "\n").encode()
                self.send_response(status)
                self.send_header("Content-Type", "application/x-ndjson")
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
                return
        conn = http.client.HTTPConnection(*OLLAMA, timeout=900)
        conn.request(self.command, self.path, body=body, headers={k: v for k, v in self.headers.items() if k.lower() not in ("host", "content-length")} | {"Content-Length": str(len(body))})
        r = conn.getresponse()
        self.send_response(r.status)
        streaming = ollama_call and generating and j.get("stream", True)
        for k, v in r.getheaders():
            if k.lower() not in ("transfer-encoding", "content-length", "connection"): self.send_header(k, v)
        last = None
        if ollama_call:
            CALLS.append(rec)
        if streaming:
            self.send_header("Transfer-Encoding", "chunked"); self.end_headers()
            buf = b""
            text = []
            thought_chars = 0
            while True:
                chunk = r.read1(65536) if hasattr(r, "read1") else r.read(4096)
                if not chunk: break
                self.wfile.write(f"{len(chunk):x}\r\n".encode() + chunk + b"\r\n"); self.wfile.flush()
                buf += chunk
            for line in buf.splitlines():
                try:
                    j = json.loads(line)
                    message = j.get("message") or {}
                    text.append(message.get("content", j.get("response", "")))
                    thought_chars += len(message.get("thinking", j.get("thinking", "")))
                    if j.get("done"): last = j
                except Exception: pass
            rec["content"] = "".join(text)[:6000]
            rec["thought_chars"] = thought_chars
            if last:
                rec.update({k: last.get(k) for k in (*COUNTERS, "done_reason")})
            self.wfile.write(b"0\r\n\r\n"); self.wfile.flush()
        else:
            data = r.read()
            if generating and r.status == 200:
                answer = json.loads(data)
                rec.update({k: answer.get(k) for k in (*COUNTERS, "done_reason")})
            self.send_header("Content-Length", str(len(data))); self.end_headers(); self.wfile.write(data)
        rec["t1"] = time.time()
    do_GET = do_POST = do_DELETE = do_HEAD = _forward

def start_proxy():
    srv = ThreadingHTTPServer(("127.0.0.1", PROXY_PORT), Proxy)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv

# ---------------------------------------------------------------- ferimenty
LOCAL_TLS = {}


def call(method, url, body=None):
    req = urllib.request.Request(url, method=method, data=None if body is None else json.dumps(body).encode(), headers={"Content-Type": "application/json"})
    context = LOCAL_TLS.get(urllib.parse.urlsplit(url).netloc)
    with urllib.request.urlopen(req, timeout=60, context=context) as r:
        t = r.read(); return json.loads(t) if t else None

def serve(bin_, profile, data_dir, front):
    path = os.path.join(data_dir, "..", "server.log")
    skip = os.path.getsize(path) if os.path.exists(path) else 0
    log = open(path, "ab")
    p = subprocess.Popen([bin_, "serve", "--profile", profile, "--data-dir", data_dir, "--bind", "127.0.0.1:0", "--front-dir", front], stdout=log, stderr=log)
    for _ in range(300):
        txt = open(path, errors="ignore").read()[skip:]
        m = re.findall(r"Ferimenty disponible en (\S+)", txt)
        if m:
            base = m[-1]
            if base.startswith("https://"):
                cert = os.path.join(data_dir, "ferimenty-local.crt")
                LOCAL_TLS[urllib.parse.urlsplit(base).netloc] = ssl.create_default_context(cafile=cert)
            return p, base
        time.sleep(0.1)
    p.kill(); raise SystemExit("el servidor no arrancó")

def settings(prj, mode):
    return {"estilo": {"preset": prj["preset"], "aspecto": prj["aspecto"], "acento": None},
            "nodos_objetivo": 8, "umbral_aprobacion_guion": 8.0, "max_iteraciones_guion": 5, "modo_guion": "fast",
            "scene_authoring": mode, "tonos_guion": TONES, "restricciones_guion_catalogo": [], "restricciones_guion": "",
            "incluir_subtitulos": True, "partes_video": 1, "voz": {"builtin": "Monica"}, "idioma": "es", "modo_imagen": "spec"}

def inject(db, pid, prj):
    con = sqlite3.connect(db)
    (doc,) = con.execute("SELECT doc FROM projects WHERE id=?", (pid,)).fetchone()
    d = json.loads(doc)
    memory = {"setting": MEMORY_SETTING, "cast": CAST, "style": {"preset": prj["preset"], "palette": prj["palette"]}}
    d["guion"] = {"versiones": [{"version": 1, "texto": " ".join(b["texto_narracion"] for _, _, b in prj["beats"]),
                                 "feedback": {"score": 9.0, "comentarios": "ok", "aprobado": True}, "story_memory": memory,
                                 "creado_en": "2026-11-19T10:00:00Z"}], "aprobado_por_usuario": True, "version_aprobada": 1}
    d["personajes"] = PERSONAJES
    d["beats"] = [b for _, _, b in prj["beats"]]
    d["siguiente_beat"] = len(d["beats"]) + 1
    d["estado"] = "AUDIO_LISTO"
    con.execute("UPDATE projects SET doc=?, estado=? WHERE id=?", (json.dumps(d, ensure_ascii=False), "AUDIO_LISTO", pid))
    con.commit(); con.close()

def profile_with_proxy(profile, port):
    section = re.search(r"^\[llm\][^\S\n]*\n((?:(?!^[ \t]*\[)[^\n]*\n?)*)", profile, re.MULTILINE)
    if not section:
        raise ValueError("el perfil no contiene [llm]")
    config, count = re.subn(
        r'^([ \t]*base_url[ \t]*=[ \t]*)"[^"\n]+"',
        rf'\g<1>"http://127.0.0.1:{port}"',
        section.group(1), flags=re.MULTILINE,
    )
    if count != 1:
        raise ValueError("el perfil debe declarar una sola base_url en [llm]")
    return profile[:section.start(1)] + config + profile[section.end(1):]


def call_metrics(calls):
    def total(key):
        values = [call.get(key) for call in calls]
        return sum(values) if values and all(type(v) is int for v in values) else None

    seconds = total("total_duration")
    if seconds is not None:
        seconds -= sum(call.get("load_duration") or 0 for call in calls)
    evd = total("eval_duration")
    ev = total("eval_count")
    return {
        "call_count": sum(call.get("upstream_calls", 1) for call in calls),
        "llm_s": round(seconds / 1e9, 1) if seconds is not None else None,
        "eval_tokens": ev,
        "prompt_tokens": total("prompt_eval_count"),
        "gen_tok_s": ev / (evd / 1e9) if ev is not None and evd else None,
    }


def run_one(bin_, key, mode, work, out, image_prompt=None):
    prj = PROJECTS[key]
    data = os.path.join(work, f"{key}_{mode}", "data"); os.makedirs(data)
    profile = os.path.join(work, f"{key}_{mode}", "profile.toml")
    with open(os.path.join(REPO, "deploy/profiles/dev-mac.toml"), encoding="utf-8") as source:
        prof = profile_with_proxy(source.read(), PROXY_PORT)
    if SCENE_THINKING_TOKENS:
        prof = prof.replace('scene_model = "qwen3:4b-instruct-2507-q4_K_M"',
                            'scene_model = "qwen3:4b-thinking-2507-q4_K_M"')
    open(profile, "w").write(prof)
    front = os.path.join(REPO, "front")
    p, base = serve(bin_, profile, data, front)
    created = call("POST", base + "/api/proyectos", {"nombre": f"R4 {key} {mode}", "prompt_inicial": "El doctor, el sabio y la alarma",
                   "duracion_objetivo_seg": 45, "ajustes": settings(prj, mode)})
    pid = created["id"]
    p.terminate(); p.wait()
    inject(os.path.join(data, "ferimenty.db"), pid, prj)
    p, base = serve(bin_, profile, data, front)
    start_idx = len(CALLS)
    t0 = time.time()
    if image_prompt is None:
        job = call("POST", f"{base}/api/proyectos/{pid}/etapas/imagenes", {})["job_id"]
    else:
        _, _, beat = prj["beats"][0]
        beat_id = beat["id"]
        direction = {
            "action": beat["concepto"],
            "focal_point": beat["concepto"],
            "composition": "Objeto de perfil al centro",
            "title": beat["concepto"].upper(),
            "visual_action": {"prompt": image_prompt},
        }
        job = call("PUT", f"{base}/api/proyectos/{pid}/escenas/{beat_id}/prompt",
                   {"direction": direction})["job_id"]
    while True:
        j = call("GET", f"{base}/api/trabajos/{job}")
        if j["status"] in ("succeeded", "failed", "canceled", "interrupted"): break
        time.sleep(1)
    wall = time.time() - t0
    proj = call("GET", f"{base}/api/proyectos/{pid}")
    call("GET", f"{base}/api/proyectos/{pid}/estado")
    briefs = {}
    for _, _, b in prj["beats"]:
        try: briefs[b["id"]] = call("GET", f"{base}/api/proyectos/{pid}/escenas/{b['id']}/brief")
        except Exception as e: briefs[b["id"]] = {"error": str(e)}
    p.terminate(); p.wait()
    calls = CALLS[start_idx:]
    rows = []
    for test, nivel, b in prj["beats"]:
        final_beat = next(x for x in proj["beats"] if x["id"] == b["id"])
        esc = final_beat.get("escena")
        mine = [c for c in calls if c.get("beat") == b["id"] and c.get("kind") == "generation"]
        row = {"test": f"{test}_{mode}", "prueba": test, "nivel": nivel, "proyecto": key, "estilo": prj["preset"], "aspecto": prj["aspecto"],
               "modo": mode, "beat": b["id"], "tipo": b["tipo"], "job_status": j["status"],
               "estado": esc and esc["estado"], "origen": esc and esc["origen"], "intentos": esc and esc["intentos"],
               "valida_1er_intento": bool(esc and esc["origen"] == "llm" and esc["intentos"] == 1 and esc["estado"] != "respaldo"),
               "fallback": bool(esc and esc["estado"] == "respaldo"),
               "llamadas": [c["role"] for c in mine], **call_metrics(mine), "respuestas": [c.get("content") for c in mine], "hallazgos": [c.get("hallazgos") for c in mine], "spec": esc and esc["spec"], "direction": esc and esc.get("direction"),
               "informe": esc and esc.get("informe"), "brief_hash": briefs[b["id"]].get("brief", {}).get("hash") if isinstance(briefs[b["id"]], dict) else None,
               "direction_stale": briefs[b["id"]].get("direction_stale") if isinstance(briefs[b["id"]], dict) else None}
        png_ref = (esc or {}).get("png") or {}
        png = os.path.join(data, "proyectos", pid, png_ref.get("ruta", f"png/s{b['id'][1:]}.png"))
        if os.path.exists(png): shutil.copy(png, os.path.join(out, "png", f"{test}_{mode}.png")); row["png"] = f"png/{test}_{mode}.png"
        if after := (final_beat.get("visual_split") or {}).get("scene_after"):
            row["after"] = after
            if after.get("png"):
                source = os.path.join(data, "proyectos", pid, after["png"]["ruta"])
                if os.path.exists(source):
                    shutil.copyfile(source, os.path.join(out, "png", f"{test}_{mode}-after.png"))
        rows.append(row)
    loads = [round((c.get("load_duration") or 0) / 1e9, 1) for c in calls if c["path"] == "/api/chat" and (c.get("load_duration") or 0) > 1e8]
    generation = [c for c in calls if c.get("kind") == "generation"]
    totals = call_metrics(generation)
    total = {"modo": mode, "proyecto": key, "wall_s": round(wall, 1), "cargas": loads,
             **totals, "llamadas": totals["call_count"],
             "unattributed_calls": sum(c.get("beat") not in briefs for c in generation),
             "descargas": sum(c.get("kind") == "control" for c in calls)}
    return rows, total

def main():
    ap = argparse.ArgumentParser(); ap.add_argument("--bin", required=True); ap.add_argument("--out", default=HERE)
    ap.add_argument("--only", default=""); a = ap.parse_args()
    ps = ollama_ps()
    assert ps.strip().count("\n") == 0, "Ollama debe estar sin modelos cargados:\n" + ps
    start_proxy()
    work = tempfile.mkdtemp(prefix="r4-")
    order = [("A", "single"), ("A", "two_stage"), ("B", "two_stage"), ("B", "single")]
    if a.only: order = [tuple(a.only.split(":"))]
    res = os.path.join(a.out, "resultados")
    with open(os.path.join(res, "ronda4.jsonl"), "a") as f:
        for key, mode in order:
            print(f"== {key} {mode}", flush=True)
            rows, total = run_one(a.bin, key, mode, work, a.out)
            for r in rows: f.write(json.dumps(r, ensure_ascii=False) + "\n")
            f.write(json.dumps({"total": total}, ensure_ascii=False) + "\n"); f.flush()
            print(json.dumps(total), [(r["test"], r["intentos"], r["llm_s"], r["valida_1er_intento"]) for r in rows], flush=True)
            print("ollama ps tras la ejecución:", ollama_ps().strip().count("\n") == 0 and "vacío" or "CARGADO", flush=True)
    json.dump(CALLS, open(os.path.join(res, "llamadas_proxy.json"), "w"))
    print("listo; datos temporales:", work)

def ollama_ps():
    return subprocess.run(["ollama", "ps"], capture_output=True, text=True).stdout

if __name__ == "__main__":
    main()
