#!/usr/bin/env python3
"""Ronda 3: Qwen3-4B + prompt detallado v2; 3 pruebas x todos los estilos. Reutiliza ronda2/run_ronda2.py.
Uso: run_ronda3.py --tool RUTA/twil-benchtool --out DIR"""
import argparse, json, os, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "ronda2")); sys.path.insert(0, os.path.join(HERE, ".."))
import run_bench as rb, run_ronda2 as r2
D = json.load(open(os.path.join(HERE, "pruebas.json")))
ap = argparse.ArgumentParser(); ap.add_argument("--tool", required=True); ap.add_argument("--out", required=True); ap.add_argument("--ctx", type=int, default=6144)
a = ap.parse_args(); rb.TOOL = a.tool
sysp = open(os.path.join(HERE, "autor_escena_detallado_v2.md")).read().strip()
class A: pass
ba = A(); ba.gguf = ""; ba.ctx = a.ctx; ba.budget = 0; ba.port = 0; ba.out = os.path.join(a.out, "ronda3.jsonl"); ba.model = "qwen3:4b-instruct-2507-q4_K_M"; ba.top_p = 0
os.makedirs(a.out, exist_ok=True)
be = rb.Backend(ba); be.start()
f = open(ba.out, "w"); f.write(json.dumps({"meta": {"model": ba.model, "ctx": a.ctx, "baseline": be.baseline, "t": time.strftime("%F %T")}}) + "\n")
try:
    be.chat("Responde OK.", "OK", 0.1, 4, False)
    for t in D["pruebas"]:
        for st in D["estilos"]:
            p = {"id": f"{t['id']}_{st}", "estilo": st, "beat": t["beat"]}
            rec = r2.run_one(be, p, "Q", sysp, 700); rec["prueba"] = t["id"]; rec["nivel"] = t["nivel"]
            f.write(json.dumps(rec, ensure_ascii=False) + "\n"); f.flush()
            print(p["id"], "ok" if rec["valid_final"] else "FALLBACK", rec["n_attempts"], "%.0fs" % rec["total_s"], flush=True)
finally:
    f.write(json.dumps({"end": {"peak_rss_mb": be.peak_rss, "min_free_pct": be.min_free, "max_swap_mb": be.max_swap, "max_pressure_level": be.max_level}}) + "\n"); f.close(); be.stop()
