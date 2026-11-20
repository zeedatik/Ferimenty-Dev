#!/usr/bin/env python3
"""Resume los JSONL de la ronda 5 en tablas Markdown (media y por item). Uso: resumen.py ARCHIVO..."""
import json, statistics, sys

def load(paths):
    rows = []
    for p in paths:
        for line in open(p, encoding="utf-8"):
            if line.strip():
                rows.append(json.loads(line))
    return rows

def mean(xs):
    xs = [x for x in xs if x is not None]
    return statistics.mean(xs) if xs else float("nan")

def fmt(x, nd=1):
    return "-" if x != x else f"{x:.{nd}f}"

rows = load(sys.argv[1:])
print("| Idea | Esfuerzo | Estado | Tiempo (s) | Rondas | Puntaje | Palabras (banda) | En banda | Protagonista | Gancho | Memoria compl. | Memoria consist. | Extractor (intentos) | tok/s |")
print("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|")
for r in rows:
    f = r.get("final") or {}
    m = f.get("memory") or {}
    band = f.get("band") or [0, 0, 0]
    prot = (f.get("protagonist") or {}).get("name", "-")
    print(f"| {r['id']} | {r['effort']} | {r['status']} | {r['secs_total']:.0f} | {r['rounds']} | {fmt(f.get('score'))} | {f.get('words','-')} ({band[0]}-{band[1]}) | {'si' if f.get('in_band') else 'no'} | {prot} {'ok' if f.get('protagonist_ok') else 'FALTA'} | {'ok' if f.get('hook_ok') else 'no'} | {fmt(m.get('completeness', float('nan')), 2)} | {fmt(m.get('consistency', float('nan')), 2)} | {r['extractor_calls']} | {fmt(r['tok_s'])} |")
print()
for effort in sorted({r["effort"] for r in rows}):
    sel = [r for r in rows if r["effort"] == effort]
    fin = [r.get("final") or {} for r in sel]
    mem = [f.get("memory") for f in fin if f.get("memory")]
    print(f"**{effort}** (n={len(sel)}): tiempo medio {fmt(mean([r['secs_total'] for r in sel]),0)} s "
          f"(escritor {fmt(mean([r['secs']['writer'] for r in sel]),0)}, crítico {fmt(mean([r['secs']['critic'] for r in sel]),0)}, extractor {fmt(mean([r['secs']['extractor'] for r in sel]),0)}); "
          f"puntaje {fmt(mean([f.get('score') for f in fin]))}; "
          f"en banda {sum(1 for f in fin if f.get('in_band'))}/{len(fin)}; dentro de banda dura {sum(1 for f in fin if f.get('in_hard_band'))}/{len(fin)}; "
          f"protagonista {sum(1 for f in fin if f.get('protagonist_ok'))}/{len(fin)}; gancho {sum(1 for f in fin if f.get('hook_ok'))}/{len(fin)}; "
          f"memoria presente {len(mem)}/{len(fin)}; completitud {fmt(mean([m['completeness'] for m in mem]),2)}; consistencia {fmt(mean([m['consistency'] for m in mem]),2)}; "
          f"rondas medias {fmt(mean([r['rounds'] for r in sel]))}; tok/s {fmt(mean([r['tok_s'] for r in sel]))}")
    print()
