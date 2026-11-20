#!/usr/bin/env python3
"""Hojas comparativas single | two_stage. Usar solo con Ollama sin modelos cargados (abre Brave headless)."""
import html as H, json, os, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))
BRAVE = "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser"
rows = [json.loads(l) for l in open(os.path.join(HERE, "resultados", "ronda4.jsonl")) if '"test"' in l]
by = {r["test"]: r for r in rows}
css = "body{margin:0;background:#16181d;font-family:Helvetica,Arial,sans-serif;color:#fff}.g{display:grid;gap:12px;padding:12px}.l{font-size:20px;font-weight:700;padding:2px 0 6px}.t{font-size:15px;color:#bbb;padding-bottom:6px;max-width:%dpx}img{display:block;border-radius:6px}.fb{color:#ff6b6b}"
def sheet(tests, out, w):
    cols = []
    for t in tests:
        for m in ("single", "two_stage"):
            r = by.get(f"{t}_{m}")
            if not r: continue
            tag = f"{t} · {r['estilo']} · {m} · {r['intentos']} int · {r['llm_s']} s" + (" · RESPALDO" if r["fallback"] else "")
            title = (r.get("spec") or {}).get("title", {}).get("text", "")
            img = f'<img style="width:{w}px" src="file://{os.path.join(HERE, r["png"])}">' if r.get("png") else "(sin PNG)"
            cols.append(f'<div style="width:{w}px"><div class="l{" fb" if r["fallback"] else ""}">{H.escape(tag)}</div><div class="t">«{H.escape(title)}»</div>{img}</div>')
    n = len(cols); W = n * (w + 12) + 12
    hgt = int(w * 1.78) + 130 if by[f"{tests[0]}_single"]["aspecto"] == "9:16" else int(w * 0.5625) + 130
    doc = f'<!doctype html><meta charset="utf-8"><style>{css % w}.g{{grid-template-columns:repeat({n},{w}px)}}</style><div class="g">{"".join(cols)}</div>'
    hp = out + ".html"; open(hp, "w").write(doc)
    subprocess.run([BRAVE, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--no-first-run", "--disable-extensions", "--virtual-time-budget=3000",
                    f"--window-size={W},{hgt}", f"--screenshot={out}", "file://" + hp], capture_output=True, timeout=120)
    os.remove(hp)
sheet(["t1", "t3", "n6"], os.path.join(HERE, "hojas", "proyecto_A_simple-eficaz.png"), 300)
sheet(["t2", "n4", "n5"], os.path.join(HERE, "hojas", "proyecto_B_comic-warm.png"), 460)
print("hojas listas")
