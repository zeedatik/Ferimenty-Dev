#!/usr/bin/env python3
"""Resume los JSONL de run_bench.py en una tabla Markdown. Uso: summarize.py results/qwen.jsonl results/twil-nothink.jsonl ..."""
import json, statistics as st, sys


def load(p):
    meta = end = None; recs = []
    for l in open(p):
        j = json.loads(l)
        if "meta" in j: meta = j["meta"]
        elif "end" in j: end = j["end"]
        else: recs.append(j)
    return meta, recs, end


def pct(xs):
    xs = list(xs); return f"{sum(xs)}/{len(xs)}" if xs else "-"


def med(xs):
    xs = [x for x in xs if x is not None]; return round(st.median(xs), 1) if xs else None


for p in sys.argv[1:]:
    meta, recs, end = load(p)
    sc = [r for r in recs if r["task"] == "scene"]; fx = [r for r in recs if r["task"] == "fix"]
    sg = [r for r in recs if r["task"] == "seg"]; sp = [r for r in recs if r["task"] == "script"]
    calls = []
    for r in recs:
        if "attempts" in r: calls += r["attempts"]
        if r["task"] == "script":
            calls += [r["writer"], r["critic_own"]] + ([r["critic_bad"]] if r.get("critic_bad") else [])
    print(f"## {meta['mode']} ({meta['model']})  inicio={meta['t']}  baseline={meta['baseline']}  carga_s={meta.get('load_s')}")
    print(f"- escenas n={len(sc)}: JSON 1er intento {pct(r['json_ok_1'] for r in sc)}; spec válida 1er intento (con autofix, como el pipeline) {pct(r['valid_1'] for r in sc)}; sin autofix {pct(r['valid_raw_1'] for r in sc)}; válida en ≤2 intentos {pct(r['valid_le2'] for r in sc)}")
    dm = [a["domain"] for r in sc for a in r["attempts"] if a.get("domain") and a is [x for x in r["attempts"] if x.get("final_ok")][0]]
    if dm: print(f"  dominio (n={len(dm)} specs válidas): título≤7 {pct(d['title_le7'] for d in dm)}, título≤5 {pct(d['title_le5'] for d in dm)}, plantilla correcta {pct(d['template_ok'] for d in dm)}, fase correcta {pct(d['phase_ok'] for d in dm)}, est_duration copiada {pct(d['dur_ok'] for d in dm)}, título copia la narración {pct(d['title_copy_narr'] for d in dm)}")
    print(f"- correcciones n={len(fx)}: corregida en 1er intento {pct(r['fixed_1'] for r in fx)}; en ≤2 {pct(r['fixed_le2'] for r in fx)}; cambios colaterales {[r['collateral'] for r in fx]}")
    print(f"- segmentación n={len(sg)}: JSON {pct(r['json_ok_1'] for r in sg)}; válida 1er intento {pct(r['valid_1'] for r in sg)}; ≤2 {pct(r['valid_le2'] for r in sg)}; {[ (r['attempts'][0]['metrics'], r['attempts'][0]['errors'][:2]) for r in sg]}")
    if sp:
        print(f"- guiones n={len(sp)}: {[(r['id'], r['flags']['words'], r['flags']['len_ok'], r['flags']['has_markdown'], r['flags']['has_meta']) for r in sp]}; crítico JSON/esquema/consistente {pct(r['critic_own']['schema_ok'] for r in sp)}/{pct(r['critic_own']['consistent'] for r in sp)}; scores propios {[r['critic_own']['score'] for r in sp]}; guion malo -> {[r['critic_bad']['score'] for r in sp if r.get('critic_bad')]}")
    print(f"- llamadas n={len(calls)}: gen tok/s mediana {med(c['gen_tps'] for c in calls)}; prompt tok/s mediana {med(c['prompt_tps'] for c in calls)}; TTFT mediana {med(c['ttft'] for c in calls)} s; razonamiento tokens mediana {med(c['reasoning_tokens'] for c in calls)} (máx {max([c['reasoning_tokens'] or 0 for c in calls] or [0])}); truncadas {sum(1 for c in calls if c['finish']=='length')}")
    ts = {t: [r["total_s"] for r in recs if r["task"] == t] for t in ("scene", "fix", "seg", "script")}
    print("- tiempo total por tarea (mediana s): " + ", ".join(f"{k} {med(v)} (n={len(v)})" for k, v in ts.items() if v))
    print(f"- memoria: {end}\n")
