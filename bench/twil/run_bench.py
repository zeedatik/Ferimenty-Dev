#!/usr/bin/env python3
"""Bench TwIL-8B vs Qwen3-4B para los roles de Ferimenty. Solo biblioteca estándar.

Backends:
  ollama       -> /api/chat (Qwen)            --model qwen3:4b-instruct-2507-q4_K_M
  llamaserver  -> /v1/chat/completions (TwIL) --gguf RUTA  (el script lanza y mide llama-server)
Modos (--mode): qwen | twil-nothink | twil-think   (think: razonamiento acotado por --reasoning-budget)
Validador real: binario `twil-benchtool` (bench/twil/benchtool) que enlaza ferimenty-scene.
Salida: JSONL en --out (una línea por tarea) + resumen con summarize.py.
Uso: run_bench.py --mode twil-nothink --gguf .../TwIL-8B.i1-IQ4_XS.gguf --tool RUTA/twil-benchtool --out results/twil-nothink.jsonl [--only scenes,fixes,segs,scripts] [--limit N]
"""
import argparse, copy, json, os, re, subprocess, sys, threading, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
ASSETS = os.path.join(HERE, "..", "..", "crates", "ferimenty-playbook", "assets")
CASES = json.load(open(os.path.join(HERE, "cases.json")))
PRE, ASP0 = CASES["style"]["preset"], "9:16"
SYS = {n: open(os.path.join(ASSETS, "prompts", n + ".md")).read().strip() for n in
       ["autor_escena", "corrector", "segmentador", "escritor", "critico"]}
TEMPLATE_FOR = {"title": "title-infographic", "solo": "solo-reaction", "duo": "duo-dialogue", "prop": "prop-focus",
                "compare": "scale-compare", "thought": "thought-memory", "alert": "alert-scene", "quote": "quote-card",
                "cta": "cta-end", "stat": "title-infographic", "list": "title-infographic"}
TOOL = None


def sh(cmd, inp=None):
    return subprocess.run(cmd, input=inp, capture_output=True, text=True).stdout


def sysmem():
    mp = sh(["memory_pressure"])
    m = re.search(r"free percentage: (\d+)%", mp)
    sw = re.search(r"used = ([\d.]+)M", sh(["sysctl", "vm.swapusage"]))
    lv = sh(["sysctl", "-n", "kern.memorystatus_vm_pressure_level"]).strip()
    return {"free_pct": int(m.group(1)) if m else None, "swap_used_mb": float(sw.group(1)) if sw else None,
            "pressure_level": int(lv) if lv.isdigit() else None}  # 1 normal, 2 aviso, 4 crítica


def rss_mb(pid):
    out = sh(["ps", "-o", "rss=", "-p", str(pid)]).strip()
    return int(out) / 1024 if out else None


def ollama_rss_mb():
    tot = 0
    for l in sh(["ps", "-axo", "rss=,command="]).splitlines():
        if "ollama" in l and "grep" not in l: tot += int(l.split()[0])
    return tot / 1024


# ------------------------------------------------------------------ backends
class Backend:
    def __init__(self, args):
        self.a = args
        self.proc = None
        self.peak_rss = 0.0
        self.min_free = 100
        self.max_swap = 0.0
        self._stop = False
        self.max_level = 0
        self.crit_streak = 0

    def _sampler(self):
        while not self._stop:
            r = rss_mb(self.proc.pid) if self.proc else ollama_rss_mb()
            if r: self.peak_rss = max(self.peak_rss, r)
            s = sysmem()
            if s["free_pct"] is not None: self.min_free = min(self.min_free, s["free_pct"])
            if s["swap_used_mb"] is not None: self.max_swap = max(self.max_swap, s["swap_used_mb"])
            lv = s.get("pressure_level") or 0
            self.max_level = max(self.max_level, lv)
            self.crit_streak = self.crit_streak + 1 if lv >= 4 else 0
            time.sleep(3)

    def start(self):
        self.baseline = sysmem()
        if self.a.gguf:
            cmd = ["llama-server", "-m", self.a.gguf, "-c", str(self.a.ctx), "-np", "1", "-ngl", "all", "-fit", "off",
                   "-fa", "on", "-ctk", "q8_0", "-ctv", "q8_0", "-b", "512", "-ub", "256",
                   "--reasoning-budget", str(self.a.budget), "--host", "127.0.0.1", "--port", str(self.a.port)]
            self.cmd = " ".join(cmd)
            t0 = time.time()
            self.log = open(self.a.out + ".server.log", "w")
            self.proc = subprocess.Popen(cmd, stdout=self.log, stderr=self.log)
            while True:
                try:
                    urllib.request.urlopen(f"http://127.0.0.1:{self.a.port}/health", timeout=2).read(); break
                except Exception:
                    if self.proc.poll() is not None: raise SystemExit("llama-server murió al cargar")
                    if time.time() - t0 > 240: raise SystemExit("timeout de carga")
                    time.sleep(0.5)
            self.load_s = time.time() - t0
            self.after_load = {"rss_mb": rss_mb(self.proc.pid), **sysmem()}
        else:
            self.cmd, self.load_s, self.after_load = "ollama", None, None
        threading.Thread(target=self._sampler, daemon=True).start()

    def stop(self):
        self._stop = True
        if self.proc:
            self.proc.terminate(); self.proc.wait(timeout=30)
        else:
            try:
                req = urllib.request.Request("http://127.0.0.1:11434/api/generate", json.dumps({"model": self.a.model, "keep_alive": 0}).encode(), {"Content-Type": "application/json"})
                urllib.request.urlopen(req, timeout=30).read()
            except Exception: pass

    def chat(self, system, user, temp, max_tokens, thinking=False, seed=7):
        """Devuelve dict: content, reasoning, ttft, total, prompt_n, prompt_tps, gen_n, gen_tps, reasoning_tokens, finish."""
        t0 = time.time(); ttft = None; content = []; reasoning = []; nr = 0
        res = {}
        msgs = [{"role": "system", "content": system}, {"role": "user", "content": user}]
        if self.proc:
            body = {"messages": msgs, "temperature": temp, "max_tokens": max_tokens, "seed": seed, "stream": True,
                    "stream_options": {"include_usage": True}, "chat_template_kwargs": {"enable_thinking": thinking}}
            if self.a.top_p: body["top_p"] = self.a.top_p
            req = urllib.request.Request(f"http://127.0.0.1:{self.a.port}/v1/chat/completions", json.dumps(body).encode(), {"Content-Type": "application/json"})
            with urllib.request.urlopen(req, timeout=1800) as r:
                for line in r:
                    line = line.decode().strip()
                    if not line.startswith("data:") or line.endswith("[DONE]"): continue
                    j = json.loads(line[5:])
                    if j.get("timings"): res["tm"] = j["timings"]
                    for ch in j.get("choices", []):
                        d = ch.get("delta", {})
                        if d.get("reasoning_content"):
                            if ttft is None: ttft = time.time() - t0
                            reasoning.append(d["reasoning_content"]); nr += 1
                        if d.get("content"):
                            if ttft is None: ttft = time.time() - t0
                            content.append(d["content"])
                        if ch.get("finish_reason"): res["finish"] = ch["finish_reason"]
            tm = res.get("tm", {})
            out = {"prompt_n": tm.get("prompt_n"), "prompt_tps": tm.get("prompt_per_second"), "gen_n": tm.get("predicted_n"),
                   "gen_tps": tm.get("predicted_per_second")}
        else:
            body = {"model": self.a.model, "messages": msgs, "stream": True, "think": False,
                    "options": {"temperature": temp, "num_predict": max_tokens, "seed": seed, "num_ctx": self.a.ctx}}
            if self.a.top_p: body["options"]["top_p"] = self.a.top_p
            req = urllib.request.Request("http://127.0.0.1:11434/api/chat", json.dumps(body).encode(), {"Content-Type": "application/json"})
            last = {}
            with urllib.request.urlopen(req, timeout=1800) as r:
                for line in r:
                    j = json.loads(line)
                    c = j.get("message", {}).get("content")
                    if c:
                        if ttft is None: ttft = time.time() - t0
                        content.append(c)
                    if j.get("done"): last = j
            res["finish"] = last.get("done_reason")
            out = {"prompt_n": last.get("prompt_eval_count"),
                   "prompt_tps": last["prompt_eval_count"] / (last["prompt_eval_duration"] / 1e9) if last.get("prompt_eval_duration") else None,
                   "gen_n": last.get("eval_count"),
                   "gen_tps": last["eval_count"] / (last["eval_duration"] / 1e9) if last.get("eval_duration") else None,
                   "load_ms": (last.get("load_duration") or 0) / 1e6}
        out.update({"content": "".join(content), "reasoning": "".join(reasoning), "ttft": ttft, "total": time.time() - t0,
                    "reasoning_tokens": nr, "finish": res.get("finish")})
        return out


# ------------------------------------------------------------------ parsing / validation
def strip_think(t):
    t = re.sub(r"<think>.*?</think>", "", t, flags=re.S)
    return t.split("</think>")[-1] if "</think>" in t else t


def extract_json(t):
    t = strip_think(t).strip()
    t = re.sub(r"^```(?:json)?\s*|\s*```$", "", t)
    try:
        return json.loads(t)
    except Exception:
        pass
    i, j = t.find("{"), t.rfind("}")
    if i >= 0 and j > i:
        try: return json.loads(t[i:j + 1])
        except Exception: return None
    return None


def check(spec, beat_id, aspect):
    out = sh([TOOL, "check"], json.dumps({"spec": spec, "beat_id": beat_id, "preset": PRE, "aspect": aspect, "acento": None}))
    return json.loads(out)


_cat = {}
def catalog(aspect):
    if aspect not in _cat: _cat[aspect] = sh([TOOL, "catalog", PRE, aspect])
    return _cat[aspect]


def beat_block(b):  # copia de scenes.rs::beat_block
    return (f"beat_id: {b['beat_id']}\ntipo: {b['tipo']}\nfase: {b['fase']}\nemocion: {b['emocion']}\nconcepto: {b['concepto']}\n"
            f"texto_narracion: {b['texto_narracion']}\nest_duracion: {b['est_duracion']:.1f}\naspecto: {b['aspecto']}\n"
            f"personajes_presentes: {', '.join(b['personajes_presentes'])}\n")


def issues_json(errs):
    return json.dumps([{k: e.get(k) for k in ("code", "path", "message", "hint", "fix")} for e in errs], ensure_ascii=False, separators=(",", ":"))


def author_user(b, feedback):
    s = beat_block(b) + "\n" + catalog(b["aspecto"])
    if feedback:
        s += f"\nTU RESPUESTA ANTERIOR FUE INVÁLIDA. Hallazgos: {issues_json(feedback)}\nResponde de nuevo solo con la spec JSON corregida.\n"
    return s


def fixer_user(b, spec, errs):
    return (f"beat_id: {b['beat_id']}\ntipo: {b['tipo']}\naspecto: {b['aspecto']}\n\nSPEC ACTUAL:\n"
            f"{json.dumps(spec, ensure_ascii=False, separators=(',', ':'))}\n\nHALLAZGOS:\n{issues_json(errs)}\n\n{catalog(b['aspecto'])}")


def words(s): return len(re.findall(r"\w+", s, flags=re.U))


def call_meta(r):
    return {k: r[k] for k in ("ttft", "total", "prompt_n", "prompt_tps", "gen_n", "gen_tps", "reasoning_tokens", "finish")}


# ------------------------------------------------------------------ tareas
def run_scene(be, b, thinking, mx):
    attempts, feedback, last = [], [], None
    for n in (1, 2):
        if last is None:
            r = be.chat(SYS["autor_escena"], author_user(b, feedback), 0.3, mx, thinking)
            role = "autor"
        else:
            r = be.chat(SYS["corrector"], fixer_user(b, last, feedback), 0.3, mx, thinking)
            role = "corrector"
        spec = extract_json(r["content"])
        att = {"n": n, "role": role, **call_meta(r), "json_ok": isinstance(spec, dict), "truncated": r["finish"] == "length"}
        if isinstance(spec, dict):
            c = check(spec, b["beat_id"], b["aspecto"])
            att.update(raw_ok=c["raw_ok"], final_ok=c["final_ok"], autofixed=c.get("autofixed"), errors=[(e["code"], e["path"]) for e in c["errors"]])
            if c["final_ok"]:
                att["domain"] = domain(c["spec"], b)
                att["spec"] = c["spec"]
                attempts.append(att); break
            last, feedback = c["spec"], c["errors"]
        else:
            last = None
            feedback = [{"code": "schema", "path": "", "message": "la respuesta se cortó por el tope de tokens" if att["truncated"] else "no se encontró un objeto JSON", "hint": "responde solo con el objeto JSON de la spec", "fix": None}]
            att["errors"] = [("schema", "")]
        attempts.append(att)
    ok = [a for a in attempts if a.get("final_ok")]
    return {"task": "scene", "id": b["beat_id"], "tipo": b["tipo"], "aspect": b["aspecto"], "attempts": attempts,
            "json_ok_1": attempts[0]["json_ok"], "valid_1": bool(attempts[0].get("final_ok")), "valid_raw_1": bool(attempts[0].get("raw_ok")),
            "valid_le2": bool(ok), "total_s": sum(a["total"] for a in attempts),
            "spec": ok[0]["spec"] if ok else None, "text": None}


def domain(spec, b):
    tw = words(spec["title"]["text"]) if spec.get("title") else None
    return {"title_words": tw, "title_le7": tw is not None and tw <= 7, "title_le5": tw is not None and tw <= 5,
            "template_ok": spec["template"] == TEMPLATE_FOR[b["tipo"]], "phase_ok": spec["phase"] == b["fase"],
            "dur_ok": abs(spec["est_duration"] - b["est_duracion"]) < 0.11, "title_upper": spec["title"]["text"] == spec["title"]["text"].upper() if spec.get("title") else None,
            "title_copy_narr": spec["title"]["text"].lower().strip(".") in b["texto_narracion"].lower() if spec.get("title") else None}


def mutate(spec, path, val):
    ks = path.split(".")
    d = spec
    for k in ks[:-1]: d = d[k]
    if path.split(".")[0] == "DEL": return
    d[ks[-1]] = val


def build_fix_case(fx):
    raw = json.load(open(os.path.join(ASSETS, "examples", fx["base"])))
    spec = raw["spec"] if "spec" in raw else raw
    spec = copy.deepcopy(spec)
    for p, v in fx["mutations"] or []:
        if p == "DEL": spec.pop(v, None)
        else: mutate(spec, p, v)
    return spec


def run_fix(be, fx, thinking, mx):
    spec = build_fix_case(fx)
    bid = spec["beat_id"]; asp = spec.get("aspect", "9:16")
    b = {"beat_id": bid, "tipo": "duo", "aspecto": asp}
    c = check(spec, bid, asp)
    assert not c["final_ok"], f"el caso {fx['id']} no es inválido tras autofix"
    atts, cur, errs, init_errs = [], c["spec"], c["errors"], [(e["code"], e["path"]) for e in c["errors"]]
    ref = json.load(open(os.path.join(ASSETS, "examples", fx["base"]))); ref = ref.get("spec", ref)
    for n in (1, 2):
        r = be.chat(SYS["corrector"], fixer_user(b, cur, errs), 0.3, mx, thinking)
        s = extract_json(r["content"])
        att = {"n": n, **call_meta(r), "json_ok": isinstance(s, dict)}
        if isinstance(s, dict):
            cc = check(s, bid, asp)
            att.update(final_ok=cc["final_ok"], raw_ok=cc["raw_ok"], errors=[(e["code"], e["path"]) for e in cc["errors"]])
            if cc["final_ok"]:
                # cambios colaterales: claves de primer nivel distintas a las de la spec base válida
                att["collateral_keys"] = [k for k in ref if k in cc["spec"] and cc["spec"][k] != ref[k] and k not in ("scene_id",)]
                atts.append(att); break
            cur, errs = cc["spec"], cc["errors"]
        atts.append(att)
    ok = any(a.get("final_ok") for a in atts)
    return {"task": "fix", "id": fx["id"], "initial_errors": init_errs, "attempts": atts, "fixed_1": bool(atts[0].get("final_ok")),
            "fixed_le2": ok, "total_s": sum(a["total"] for a in atts), "collateral": next((a.get("collateral_keys") for a in atts if a.get("final_ok")), None)}


PH = ["gancho", "concepto", "mecanismo", "ejemplo", "peligro", "cierre"]
TIPOS = {"title", "solo", "duo", "prop", "compare", "thought", "alert", "stat", "quote", "list", "cta"}
EMO = {"neutral", "tension", "humor", "revelation", "calm"}


def validate_seg(v, target, script):
    errs = []
    nodos = v.get("nodos") if isinstance(v, dict) else None
    if not isinstance(nodos, list) or not nodos: return ["sin nodos"], {}
    if abs(len(nodos) - target) > 2: errs.append(f"{len(nodos)} nodos (objetivo {target}±2)")
    names = [str(c.get("nombre", "")).lower() for c in v.get("personajes", []) if isinstance(c, dict)]
    last_ph = -1
    for i, n in enumerate(nodos):
        if n.get("tipo") not in TIPOS: errs.append(f"nodo {i}: tipo inválido")
        if n.get("emocion") not in EMO: errs.append(f"nodo {i}: emocion inválida")
        if n.get("fase") not in PH: errs.append(f"nodo {i}: fase inválida"); continue
        p = PH.index(n["fase"])
        if p < last_ph: errs.append(f"nodo {i}: la fase retrocede")
        last_ph = max(last_ph, p)
        if "[" in n.get("texto_narracion", ""): errs.append(f"nodo {i}: anotación [..] en la narración")
        if words(n.get("concepto", "")) > 8: errs.append(f"nodo {i}: concepto > 8 palabras")
        if len([x for x in n.get("personajes_presentes", []) if x in names]) != len(n.get("personajes_presentes", [])): errs.append(f"nodo {i}: personaje no definido")
    if nodos[0].get("fase") != "gancho": errs.append("el primero no es gancho")
    if nodos[-1].get("tipo") != "cta": errs.append("el último no es cta")
    if len(names) > 4: errs.append(">4 personajes")
    src = re.sub(r"\[[^\]]*\]", "", script)
    sw = re.findall(r"\w+", src.lower()); nw = re.findall(r"\w+", " ".join(n.get("texto_narracion", "") for n in nodos).lower())
    cov = len(nw) / max(1, len(sw))
    if not (0.85 <= cov <= 1.15): errs.append(f"cobertura {cov:.2f} fuera de 0.85-1.15")
    tipos = [n.get("tipo") for n in nodos]
    metrics = {"n_nodos": len(nodos), "cobertura": round(cov, 2), "tipos_distintos": len(set(tipos)), "n_personajes": len(names)}
    return errs, metrics


def run_seg(be, sg, thinking, mx):
    chars = "cuerpo, defensa, doctor, enemigo, sabio"
    user = f"SIMBOLOS DE PERSONAJE DISPONIBLES: {chars}\nduracion_objetivo: {sg['duracion']}\nnodos_objetivo: {sg['nodos_objetivo']}\n\nGUION:\n{sg['guion']}"
    atts, prompt = [], user
    for n in (1, 2):
        r = be.chat(SYS["segmentador"], prompt, 0.3, mx, thinking)
        v = extract_json(r["content"])
        errs, met = validate_seg(v, sg["nodos_objetivo"], sg["guion"]) if v is not None else (["JSON inválido"], {})
        atts.append({"n": n, **call_meta(r), "json_ok": v is not None, "valid": not errs, "errors": errs[:6], "metrics": met, "truncated": r["finish"] == "length"})
        if not errs: break
        prompt = f"{user}\n\nTU RESPUESTA ANTERIOR FUE INVÁLIDA: {'; '.join(errs)}\nCorrígela y responde de nuevo respetando exactamente el formato pedido."
    return {"task": "seg", "id": sg["id"], "attempts": atts, "json_ok_1": atts[0]["json_ok"], "valid_1": atts[0]["valid"],
            "valid_le2": any(a["valid"] for a in atts), "total_s": sum(a["total"] for a in atts)}


BAD_SCRIPT = "Un niño rompe un jarrón. El robot dice que fue él. El niño se siente mal. Al final confiesa. Fin. Suscríbete."


def clean_script(t):
    return strip_think(t).strip()


def run_script(be, sc, thinking, mx_w, mx_c):
    wu = f"IDEA: {sc['idea']}\nduracion_objetivo: {sc['duracion']}\ntono: {sc['tono']}\nidioma: {sc['idioma']}\n"
    rw = be.chat(SYS["escritor"], wu, 0.8, mx_w, thinking)
    txt = clean_script(rw["content"])
    wc = words(txt)
    target = sc["duracion"] * 2.0
    flags = {"words": wc, "target_words": target, "len_ok": 0.7 * target <= wc <= 1.4 * target,
             "has_markdown": bool(re.search(r"^(#|\*\*|- |\d+\.)", txt, flags=re.M)),
             "has_meta": bool(re.search(r"(revisi[oó]n|cambi[eé]|feedback|versi[oó]n)", txt, flags=re.I)), "min20": wc >= 20,
             "truncated": rw["finish"] == "length"}
    def critic(text):
        cu = f"IDEA ORIGINAL: {sc['idea']}\nduracion_objetivo: {sc['duracion']}\n\nGUION A EVALUAR:\n{text}"
        r = be.chat(SYS["critico"], cu, 0.2, mx_c, thinking)
        j = extract_json(r["content"])
        ok = isinstance(j, dict) and isinstance(j.get("score"), (int, float)) and 0 <= j["score"] <= 10 and isinstance(j.get("comentarios"), str) and isinstance(j.get("aprobado"), bool)
        cons = ok and (j["aprobado"] == (j["score"] >= 7))
        return {**call_meta(r), "json_ok": isinstance(j, dict), "schema_ok": ok, "consistent": cons, "score": j.get("score") if isinstance(j, dict) else None,
                "comentarios": (j or {}).get("comentarios") if isinstance(j, dict) else None}
    c_own = critic(txt)
    c_bad = critic(BAD_SCRIPT) if sc["id"] == "guion1" else None
    return {"task": "script", "id": sc["id"], "writer": call_meta(rw), "flags": flags, "text": txt, "critic_own": c_own, "critic_bad": c_bad,
            "total_s": rw["total"] + c_own["total"] + (c_bad["total"] if c_bad else 0)}


def main():
    global TOOL
    ap = argparse.ArgumentParser()
    ap.add_argument("--mode", required=True, choices=["qwen", "twil-nothink", "twil-think"])
    ap.add_argument("--model", default="")
    ap.add_argument("--gguf", default="")
    ap.add_argument("--tool", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--only", default="scenes,fixes,segs,scripts")
    ap.add_argument("--limit", type=int, default=0)
    ap.add_argument("--ctx", type=int, default=4096)
    ap.add_argument("--budget", type=int, default=600, help="tope de razonamiento (llama-server --reasoning-budget)")
    ap.add_argument("--port", type=int, default=8771)
    ap.add_argument("--top-p", type=float, default=0)
    ap.add_argument("--ollama-pid", type=int, default=0)
    a = ap.parse_args()
    TOOL = a.tool
    thinking = a.mode == "twil-think"
    mx = 1300 if thinking else 700          # tope total (razonamiento + respuesta) por llamada de escena/corrección
    mxs = 1500 if thinking else 900
    mxw = 1100 if thinking else 500
    be = Backend(a); be.start()
    os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
    meta = {"mode": a.mode, "model": a.model or os.path.basename(a.gguf), "cmd": be.cmd, "ctx": a.ctx, "budget": a.budget if thinking else None,
            "baseline": be.baseline, "load_s": be.load_s, "after_load": be.after_load, "t": time.strftime("%F %T")}
    f = open(a.out, "w"); f.write(json.dumps({"meta": meta}, ensure_ascii=False) + "\n"); f.flush()
    only = a.only.split(",")
    try:
        # calentamiento (no cuenta): evita medir la carga perezosa
        be.chat("Responde OK.", "OK", 0.1, 4, False)
        jobs = []
        if "scenes" in only: jobs += [(lambda b=b: run_scene(be, b, thinking, mx)) for b in CASES["scenes"]]
        if "fixes" in only: jobs += [(lambda x=x: run_fix(be, x, thinking, mx)) for x in CASES["fixes"]]
        if "segs" in only: jobs += [(lambda s=s: run_seg(be, s, thinking, mxs)) for s in CASES["segs"]]
        if "scripts" in only: jobs += [(lambda s=s: run_script(be, s, thinking, mxw, 400 if not thinking else 900)) for s in CASES["scripts"]]
        if a.limit: jobs = jobs[: a.limit]
        for j in jobs:
            if be.crit_streak >= 3: raise SystemExit("presión de memoria crítica sostenida: se detiene la prueba")
            rec = j()
            rec["mem"] = {"rss_mb": rss_mb(be.proc.pid) if be.proc else ollama_rss_mb(), **sysmem()}
            f.write(json.dumps(rec, ensure_ascii=False) + "\n"); f.flush()
            print(rec["task"], rec["id"], "%.0fs" % rec["total_s"], flush=True)
    finally:
        f.write(json.dumps({"end": {"peak_rss_mb": be.peak_rss, "min_free_pct": be.min_free, "max_swap_mb": be.max_swap, "max_pressure_level": be.max_level}}) + "\n"); f.close()
        be.stop()


if __name__ == "__main__":
    main()
