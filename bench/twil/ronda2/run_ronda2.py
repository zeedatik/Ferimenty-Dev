#!/usr/bin/env python3
"""Ronda 2: 7 pruebas x 4 condiciones (A Qwen+actual, B Qwen+detallado, C TwIL+actual, D TwIL+detallado).
Reutiliza run_bench.py (backend, parseo, herramientas) sin modificarlo. Un solo modelo en memoria por invocación.
Uso: run_ronda2.py --family qwen|twil --tool RUTA/twil-benchtool --out DIR [--gguf RUTA] [--conds A,B] [--only p1,p2]
"""
import argparse, json, os, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
import run_bench as rb

PRUEBAS = json.load(open(os.path.join(HERE, "pruebas.json")))["pruebas"]
SYS_ACTUAL = rb.SYS["autor_escena"]
SYS_DET = ""
MAX_ATT = 3  # 1 autor + hasta 2 reintentos del bucle de corrección
_cat = {}


def catalog(preset, aspect):
    k = (preset, aspect)
    if k not in _cat: _cat[k] = rb.sh([rb.TOOL, "catalog", preset, aspect])
    return _cat[k]


def check(spec, bid, aspect, preset):
    return json.loads(rb.sh([rb.TOOL, "check"], json.dumps({"spec": spec, "beat_id": bid, "preset": preset, "aspect": aspect, "acento": None})))


def author_user(p, feedback):
    b = p["beat"]
    s = rb.beat_block(b) + "\n" + catalog(p["estilo"], b["aspecto"])
    if feedback:
        s += f"\nTU RESPUESTA ANTERIOR FUE INVÁLIDA. Hallazgos: {rb.issues_json(feedback)}\nResponde de nuevo solo con la spec JSON corregida.\n"
    return s


def fixer_user(p, spec, errs):
    b = p["beat"]
    return (f"beat_id: {b['beat_id']}\ntipo: {b['tipo']}\naspecto: {b['aspecto']}\n\nSPEC ACTUAL:\n"
            f"{json.dumps(spec, ensure_ascii=False, separators=(',', ':'))}\n\nHALLAZGOS:\n{rb.issues_json(errs)}\n\n{catalog(p['estilo'], b['aspecto'])}")


def fallback(p):
    b = p["beat"]
    beat = {"id": b["beat_id"], "texto_narracion": b["texto_narracion"], "concepto": b["concepto"], "tipo": b["tipo"], "emocion": b["emocion"],
            "fase": b["fase"], "personajes_presentes": b["personajes_presentes"], "duracion_estimada_seg": b["est_duracion"], "audio": None, "escena": None}
    return json.loads(rb.sh([rb.TOOL, "fallback"], json.dumps({"beat": beat, "preset": p["estilo"], "aspect": b["aspecto"]})))["spec"]


def run_one(be, p, cond, sys_author, mx):
    b = p["beat"]; asp = b["aspecto"]; pre = p["estilo"]
    atts, feedback, last = [], [], None
    for n in range(1, MAX_ATT + 1):
        if last is None:
            r = be.chat(sys_author, author_user(p, feedback), 0.3, mx, False); role = "autor"
        else:
            r = be.chat(rb.SYS["corrector"], fixer_user(p, last, feedback), 0.3, mx, False); role = "corrector"
        spec = rb.extract_json(r["content"])
        att = {"n": n, "role": role, **rb.call_meta(r), "json_ok": isinstance(spec, dict), "truncated": r["finish"] == "length"}
        if isinstance(spec, dict):
            c = check(spec, b["beat_id"], asp, pre)
            att.update(raw_ok=c["raw_ok"], final_ok=c["final_ok"], autofixed=c.get("autofixed"), autofix_log=c.get("autofix_log"),
                       errors=[(e["code"], e["path"], e["message"][:120]) for e in c["errors"]])
            if c["final_ok"]:
                att["spec"] = c["spec"]; atts.append(att); break
            last, feedback = c["spec"], c["errors"]
        else:
            last = None
            feedback = [{"code": "schema", "path": "", "message": "la respuesta se cortó por el tope de tokens" if att["truncated"] else "no se encontró un objeto JSON", "hint": "responde solo con el objeto JSON de la spec", "fix": None}]
            att["errors"] = [("schema", "", "sin JSON")]
        atts.append(att)
    ok = next((a for a in atts if a.get("final_ok")), None)
    rec = {"cond": cond, "test": p["id"], "estilo": pre, "aspect": asp, "attempts": atts, "valid_1": bool(atts[0].get("final_ok")),
           "valid_raw_1": bool(atts[0].get("raw_ok")), "valid_final": ok is not None, "n_attempts": len(atts),
           "total_s": sum(a["total"] for a in atts), "fallback": ok is None,
           "spec": ok["spec"] if ok else fallback(p)}
    if ok: rec["autofix_log"] = ok.get("autofix_log")
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--family", required=True, choices=["qwen", "twil"])
    ap.add_argument("--tool", required=True); ap.add_argument("--out", required=True)
    ap.add_argument("--gguf", default=""); ap.add_argument("--model", default="qwen3:4b-instruct-2507-q4_K_M")
    ap.add_argument("--conds", default=""); ap.add_argument("--only", default="")
    ap.add_argument("--ctx", type=int, default=6144); ap.add_argument("--port", type=int, default=8771)
    ap.add_argument("--budget", type=int, default=600); ap.add_argument("--top-p", type=float, default=0)
    ap.add_argument("--detail", default=os.path.join(HERE, "autor_escena_detallado.md")); ap.add_argument("--tag", default="")
    a = ap.parse_args(); rb.TOOL = a.tool
    global SYS_DET
    SYS_DET = open(a.detail).read().strip()
    conds = (a.conds or ("A,B" if a.family == "qwen" else "C,D")).split(",")
    tests = [p for p in PRUEBAS if not a.only or p["id"] in a.only.split(",")]
    os.makedirs(a.out, exist_ok=True)
    a.out_prefix = os.path.join(a.out, f"ronda2-{a.tag + '-' if a.tag else ''}{a.family}")
    a.gguf = a.gguf if a.family == "twil" else ""
    a.out_file = a.out_prefix + ".jsonl"
    class A: pass
    ba = A(); ba.gguf, ba.ctx, ba.budget, ba.port, ba.out, ba.model, ba.top_p = a.gguf, a.ctx, a.budget, a.port, a.out_file, a.model, a.top_p
    be = rb.Backend(ba); be.start()
    f = open(a.out_file, "w")
    f.write(json.dumps({"meta": {"family": a.family, "model": a.model if a.family == "qwen" else os.path.basename(a.gguf), "cmd": be.cmd, "ctx": a.ctx,
        "baseline": be.baseline, "load_s": be.load_s, "after_load": be.after_load, "t": time.strftime("%F %T"),
        "prompt_actual_chars": len(SYS_ACTUAL), "prompt_detallado_chars": len(SYS_DET)}}, ensure_ascii=False) + "\n"); f.flush()
    try:
        be.chat("Responde OK.", "OK", 0.1, 4, False)
        for cond in conds:
            sysp = SYS_ACTUAL if cond in ("A", "C") else SYS_DET
            for p in tests:
                if be.crit_streak >= 3: raise SystemExit("presión crítica sostenida: se detiene")
                rec = run_one(be, p, cond, sysp, 700)
                rec["mem"] = {"rss_mb": rb.rss_mb(be.proc.pid) if be.proc else rb.ollama_rss_mb(), **rb.sysmem()}
                f.write(json.dumps(rec, ensure_ascii=False) + "\n"); f.flush()
                print(cond, p["id"], "ok" if rec["valid_final"] else "FALLBACK", rec["n_attempts"], "%.0fs" % rec["total_s"], flush=True)
    finally:
        f.write(json.dumps({"end": {"peak_rss_mb": be.peak_rss, "min_free_pct": be.min_free, "max_swap_mb": be.max_swap, "max_pressure_level": be.max_level}}) + "\n"); f.close()
        be.stop()


if __name__ == "__main__":
    main()
