#!/usr/bin/env python3
"""FI.1.2: tokens reales por rol a partir de la traza del LLM (`FERIMENTY_LLM_TRACE=<dir>`).

Lee `llm-trace.jsonl`, resume por rol los tokens de entrada (reales, de `prompt_eval_count`), de
salida y el uso del contexto, y los compara con el presupuesto de docs/contratos/ESCENAS-DOS-ETAPAS.md.
Con --metrics escribe un `MetricsReport` (bench/fidelidad/metrics-report.schema.json) con
`prompt_tokens` por plano.

Límites que el informe declara:
- Ollama informa un solo total de entrada. El reparto sistema/usuario es una ESTIMACIÓN proporcional a
  los caracteres; el total y la salida son reales.
- Con caché de prefijo Ollama puede contar solo los tokens nuevos: las llamadas con menos de la mitad
  de los tokens esperables por tamaño se marcan `posible_cache` y no entran en el máximo.

Uso: python3 -I bench/fidelidad/trace_tokens.py DIR_O_ARCHIVO [--metrics SALIDA.json --case-set X --run N]
"""
import argparse
import json
import statistics
import sys
from pathlib import Path

CHARS_PER_TOKEN = 3.5  # sólo para detectar caché; el presupuesto documentado usa 3
# Presupuesto de ESCENAS-DOS-ETAPAS.md: entrada del usuario + prompt de sistema, y salida máxima.
BUDGET = {
    "scene_director": {"tokens_in": 1100 + 1000, "tokens_out": 640},
    "scene_author": {"tokens_in": 1700 + 900, "tokens_out": 2048},
}


def load(path):
    path = Path(path)
    if path.is_dir():
        path = path / "llm-trace.jsonl"
    rows = []
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if line.strip():
            try:
                rows.append(json.loads(line))
            except json.JSONDecodeError as error:
                raise SystemExit(f"{path}:{number}: JSON inválido: {error}")
    return rows


def split_tokens(row):
    """(sistema, usuario) estimados a partir del total real de entrada."""
    request, response = row["request"], row["response"]
    total = response.get("tokens_in")
    chars = request["system_chars"] + request["user_chars"]
    if total is None or chars == 0:
        return None, None
    system = round(total * request["system_chars"] / chars)
    return system, total - system


def maybe_cached(row):
    response, request = row["response"], row["request"]
    total = response.get("tokens_in")
    expected = (request["system_chars"] + request["user_chars"]) / CHARS_PER_TOKEN
    return total is not None and total < 0.5 * expected


def summarize(rows):
    roles = {}
    for row in rows:
        roles.setdefault(row["role"], []).append(row)
    out = {}
    for role, items in sorted(roles.items()):
        ok = [r for r in items if "error" not in r["response"]]
        real = [r for r in ok if not maybe_cached(r)]
        tin = [r["response"]["tokens_in"] for r in real]
        tout = [r["response"]["tokens_out"] for r in ok]
        used = [r["response"]["context_used"] for r in ok]
        budget = BUDGET.get(role)
        out[role] = {
            "llamadas": len(items),
            "con_error": len(items) - len(ok),
            "posible_cache": len(ok) - len(real),
            "sin_plano": sum(r["scope"] is None for r in items),
            "tokens_in_media": round(statistics.mean(tin)) if tin else None,
            "tokens_in_max": max(tin) if tin else None,
            "tokens_out_media": round(statistics.mean(tout)) if tout else None,
            "tokens_out_max": max(tout) if tout else None,
            "contexto_max": round(max(used), 3) if used else None,
            "truncadas": sum(bool(r["response"].get("truncated")) for r in ok),
            "presupuesto": budget,
            "fuera_de_presupuesto": None if not budget else {
                "tokens_in": sum(t > budget["tokens_in"] for t in tin),
                "tokens_out": sum(t > budget["tokens_out"] for t in tout),
            },
        }
    return out


def metrics_report(rows, case_set, run):
    shots = {}
    for row in rows:
        beat = row["scope"]
        response = row["response"]
        if beat is None or "error" in response or maybe_cached(row):
            continue
        system, user = split_tokens(row)
        # Varias llamadas de un rol en un plano (reintentos): se queda con la de más entrada.
        previous = shots.setdefault(beat, {"prompt_tokens": {}})["prompt_tokens"].get(row["role"])
        if previous is None or system + user > previous[0] + previous[1]:
            shots[beat]["prompt_tokens"][row["role"]] = [system, user, response["tokens_out"]]
    models = sorted({r["model"] for r in rows})
    return {
        "metrics_version": 1,
        "run": {"case_set": case_set, "model": ",".join(models), "run": run},
        "shots": shots,
        "totals": {},
    }


def render(summary):
    lines = [f"{'rol':<18}{'n':>4}{'sin plano':>10}{'in med':>8}{'in max':>8}{'out med':>9}{'out max':>9}{'ctx max':>9}  presupuesto"]
    for role, s in summary.items():
        fuera = s["fuera_de_presupuesto"]
        note = "sin presupuesto documentado" if fuera is None else (
            f"in>{s['presupuesto']['tokens_in']}: {fuera['tokens_in']}  out>{s['presupuesto']['tokens_out']}: {fuera['tokens_out']}")
        if s["posible_cache"]:
            note += f"  [{s['posible_cache']} posible_cache]"
        if s["con_error"]:
            note += f"  [{s['con_error']} con error]"
        def fmt(v, spec=""):
            return "—" if v is None else format(v, spec)
        lines.append(f"{role:<18}{s['llamadas']:>4}{s['sin_plano']:>10}{fmt(s['tokens_in_media']):>8}{fmt(s['tokens_in_max']):>8}"
                     f"{fmt(s['tokens_out_media']):>9}{fmt(s['tokens_out_max']):>9}{fmt(s['contexto_max'], '.0%'):>9}  {note}")
    return "\n".join(lines)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("trace", type=Path)
    parser.add_argument("--metrics", type=Path, help="escribe un MetricsReport con prompt_tokens por plano")
    parser.add_argument("--case-set", default="sin-nombre")
    parser.add_argument("--run", type=int, default=1)
    args = parser.parse_args(argv)
    rows = load(args.trace)
    if not rows:
        raise SystemExit("la traza está vacía")
    print(render(summarize(rows)))
    if args.metrics:
        args.metrics.write_text(json.dumps(metrics_report(rows, args.case_set, args.run), ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    sys.exit(main())
