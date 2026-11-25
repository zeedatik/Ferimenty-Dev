#!/usr/bin/env python3
"""Resume corridas de `run_fidelidad.py`: cobertura de elementos requeridos, intentos, tiempo y tokens.

Uso: python3 -I bench/fidelidad/resumen.py [--catalogo v1] DIR [DIR ...]
Cada DIR contiene resultados.jsonl y specs/N0X.json. La cobertura usa la misma regla que cobertura.py
(`--catalogo v1` mide con el catálogo anterior a v10, para la línea base).
"""
import json
import os
import sys

AQUI = os.path.dirname(os.path.abspath(__file__))
sys.argv, args = [sys.argv[0]] + [a for a in sys.argv[1:] if a != "--catalogo" and a not in ("v1", "actual")], sys.argv[1:]
if "--catalogo" in args and args[args.index("--catalogo") + 1] == "v1":
    sys.argv += ["--catalogo", "v1"]
import importlib.util  # noqa: E402

spec = importlib.util.spec_from_file_location("cobertura", os.path.join(AQUI, "cobertura.py"))
cob = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cob)


def main():
    dirs = [a for a in sys.argv[1:] if not a.startswith("--") and a != "v1"]
    data = json.load(open(cob.NARRACIONES, encoding="utf-8"))
    por_id = {n["id"].split("-")[0]: n for n in data["narraciones"]}
    print(f"{'corrida':<20}{'escena':<8}{'cumpl.':>7}{'total':>6}{'intentos':>9}{'llm_s':>7}{'gen':>6}{'prompt':>8}  estado")
    for d in dirs:
        filas = [json.loads(l) for l in open(os.path.join(d, "resultados.jsonl"), encoding="utf-8")]
        total = next((f["total"] for f in filas if "total" in f), {})
        tc = tn = 0
        llm = gen = 0.0
        for f in filas:
            if "test" not in f:
                continue
            clave = f["prueba"]
            r = cob.evaluar(por_id[clave], f["spec"]) if f.get("spec") else {"cumplido": [], "ausente": [], "no_representable": []}
            c, n = len(r["cumplido"]), sum(len(v) for v in r.values())
            tc, tn, llm, gen = tc + c, tn + n, llm + f["llm_s"], gen + f["eval_tokens"]
            print(f"{os.path.basename(d):<20}{clave:<8}{c:>7}{n:>6}{f['intentos']:>9}{f['llm_s']:>7}{f['eval_tokens']:>6}{f['prompt_tokens']:>8}  {f['estado']}/{f['origen']}")
        norepr = sum(len(cob.evaluar(por_id[f["prueba"]], f["spec"])["no_representable"]) for f in filas if "test" in f and f.get("spec"))
        primero = sum(1 for f in filas if "test" in f and f.get("valida_1er_intento"))
        nesc = sum(1 for f in filas if "test" in f)
        gaps = sum(1 for f in filas if "test" in f for w in ((f.get("informe") or {}).get("warnings") or []) if w.get("code") == "catalog_gap")
        print(f"{os.path.basename(d):<20}{'TOTAL':<8}{tc:>7}{tn:>6}{'':>9}{llm:>7.1f}{int(gen):>6}{'':>8}  pared {total.get('wall_s')} s")
        print(f"  cobertura {tc}/{tn} = {100*tc/max(tn,1):.0f} %; sobre lo representable {tc}/{tn-norepr}; no representables {norepr}; "
              f"primer intento valido {primero}/{nesc}; catalog_gap {gaps}; llm_s por escena {llm/max(nesc,1):.1f}; tokens generados por escena {gen/max(nesc,1):.0f}\n")


if __name__ == "__main__":
    main()
