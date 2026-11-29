#!/usr/bin/env python3
"""Medición de fidelidad escena-narración con el modelo real (docs/contratos/ESCENAS-FIDELIDAD.md §5).

Reutiliza el arnés de la ronda 4 (`bench/twil/ronda4/run_ronda4.py`): levanta `ferimenty serve` con el
perfil `dev-mac` detrás de un proxy de registro, crea un proyecto con memoria aprobada y las
narraciones elegidas de `narraciones.json`, y corre la etapa `imagenes` completa (una sola carga pesada).
Guarda por escena: spec, dirección, informe, intentos, tiempo del LLM, tokens y el PNG.

Uso: run_fidelidad.py --bin RUTA/ferimenty --out DIR --ids N01,N04,N07
La autoría usa dos etapas y el formato 9:16 por defecto. Se pueden indicar con --authoring y --aspect.
NO compilar mientras corre (Qwen en memoria). Requiere Ollama en :11434 con qwen3:4b-instruct-2507-q4_K_M.
Salida: DIR/resultados.jsonl, DIR/png/<id>.png, DIR/specs/<id>.json (para `cobertura.py --dir DIR/specs`).
"""
import argparse
import importlib.util
import json
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
R4 = os.path.join(HERE, "..", "twil", "ronda4", "run_ronda4.py")
spec = importlib.util.spec_from_file_location("ronda4", R4)
r4 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(r4)

CONCEPTOS = {
    "N01": "células de defensa listas para combatir",
    "N02": "el virus entra en una célula",
    "N03": "el interés compuesto hace crecer el dinero",
    "N04": "el doctor corre contra el reloj",
    "N05": "el sabio abre un libro antiguo",
    "N06": "9 de cada 10 doctores revisan la alarma",
    "N07": "enemigo gigante frente al doctor",
    "N08": "la lupa descubre una nube en el reloj",
    "N09": "tres pasos para reaccionar",
    "N10": "cuida tus defensas y comparte",
}
r4.MEMORY_SETTING = {"place": "Interior del cuerpo humano", "era": "Actual",
                     "backdrop": "Torrente sanguíneo rojizo con paredes de tejido"}
r4.CAST = [
    {"name": "Cuerpo", "symbol_id": "cuerpo", "anchor": "Célula turquesa, redonda y expresiva", "accessories": []},
    {"name": "Defensa", "symbol_id": "defensa", "anchor": "Célula blanca de defensa", "accessories": []},
    {"name": "Doctor", "symbol_id": "doctor", "anchor": "Bata naranja, espejo frontal y su lupa siempre a mano", "accessories": ["lupa"]},
    {"name": "Sabio", "symbol_id": "sabio", "anchor": "Gafas y un libro antiguo bajo el brazo", "accessories": []},
    {"name": "Enemigo", "symbol_id": "enemigo", "anchor": "Verde con espinas y mirada amenazante", "accessories": []},
]
r4.PERSONAJES = [{"nombre": c["symbol_id"], "descripcion": c["anchor"], "symbol_id": c["symbol_id"]} for c in r4.CAST]
r4.TONES = ["suspenso"]


SET = os.environ.get("FIDELIDAD_SET", "ajuste")  # ajuste | heldout (contrato v13)
NARR = os.path.join(HERE, "narraciones-heldout.json" if SET == "heldout" else "narraciones.json")


def beats(ids, narraciones):
    data = json.load(open(narraciones, encoding="utf-8"))
    if SET == "heldout":
        r4.MEMORY_SETTING = data["memoria"]["setting"]
        neutros = {"cuerpo": "Persona sencilla de piel turquesa, expresiva", "defensa": "Persona de blanco, amable y atenta",
                   "doctor": "Bata naranja y una lupa a mano", "sabio": "Gafas, pelo blanco y aire de maestro",
                   "enemigo": "Figura verde con espinas, amenazante"}
        for c in r4.CAST:
            c["anchor"] = neutros[c["symbol_id"]]
        if cast := data["memoria"].get("cast"):
            r4.CAST = cast
        r4.PERSONAJES = [{"nombre": c["symbol_id"], "descripcion": c["anchor"], "symbol_id": c["symbol_id"]} for c in r4.CAST]
    por_id = {n["id"].split("-")[0]: n for n in data["narraciones"]}
    out = []
    for i, key in enumerate(ids, 1):
        n = por_id[key]
        palabras = n["texto"].split()
        duration = round(len(palabras) / 2.7, 1)
        beat = r4.beat(i, n["tipo"], n["fase"], n["emocion"], n.get("concepto") or CONCEPTOS.get(key, n["id"]),
                       n["texto"], n["reparto"][:3], duration)
        if n.get("visual_split"):
            # Este arnés mide autoría visual. Simula los tiempos de un WAV ya alineado.
            step = duration / len(palabras)
            beat["visual_split"] = n["visual_split"]
            beat["audio"] = {"ruta": f"audio/{beat['id']}.wav", "duracion_real_seg": duration,
                             "sha256": "fixture", "input_hash": "fixture",
                             "palabras": [{"texto": word, "inicio_seg": i * step, "fin_seg": (i + 1) * step}
                                          for i, word in enumerate(palabras)]}
        out.append((key, "fidelidad", beat))
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--preset", default="simple-eficaz")
    ap.add_argument("--ids", default=None)
    ap.add_argument("--aspect", choices=("9:16", "16:9", "1:1", "4:5"), default="9:16")
    ap.add_argument("--authoring", choices=("single", "two_stage"), default="two_stage")
    ap.add_argument("--narraciones", default=NARR)
    ap.add_argument("--thinking-tokens", type=int, default=0,
                    help="Usa Qwen3 Thinking para las escenas con este presupuesto separado de deliberación")
    ap.add_argument("--prompt-imagen", help="Edita el prompt por HTTP en un único caso")
    a = ap.parse_args()
    if a.thinking_tokens < 0:
        ap.error("--thinking-tokens debe ser cero o positivo")
    r4.SCENE_THINKING_TOKENS = a.thinking_tokens
    if a.ids is None:
        a.ids = ",".join(f"H{i:02d}" for i in range(1, 13)) if SET == "heldout" else "N01,N04,N07"
    if a.prompt_imagen and "," in a.ids:
        ap.error("--prompt-imagen requiere un solo id")
    assert r4.ollama_ps().strip().count("\n") == 0, "Ollama debe estar sin modelos cargados"
    os.makedirs(os.path.join(a.out, "png"), exist_ok=True)
    os.makedirs(os.path.join(a.out, "specs"), exist_ok=True)
    style_path = os.path.join(HERE, "..", "..", "crates", "ferimenty-playbook", "assets", "styles", a.preset + ".json")
    with open(style_path, encoding="utf-8") as f:
        palette = list(json.load(f)["bgs"])[:3]
    r4.PROJECTS = {"F": {"preset": a.preset, "aspecto": a.aspect, "palette": palette,
                         "beats": beats(a.ids.split(","), a.narraciones)}}
    r4.start_proxy()
    work = tempfile.mkdtemp(prefix="fid-")
    rows, total = r4.run_one(a.bin, "F", a.authoring, work, a.out, image_prompt=a.prompt_imagen)
    with open(os.path.join(a.out, "resultados.jsonl"), "w") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
        f.write(json.dumps({"total": total}, ensure_ascii=False) + "\n")
    for (key, _, _), r in zip(r4.PROJECTS["F"]["beats"], rows):
        if r.get("spec"):
            json.dump(r["spec"], open(os.path.join(a.out, "specs", f"{key}.json"), "w"), ensure_ascii=False, indent=1)
        png_src = os.path.join(a.out, "png", f"{r['prueba']}_{a.authoring}.png")
        if os.path.exists(png_src):
            os.replace(png_src, os.path.join(a.out, "png", f"{key}.png"))
        if after := r.get("after"):
            json.dump(after["spec"], open(os.path.join(a.out, "specs", f"{key}-after.json"), "w"),
                      ensure_ascii=False, indent=1)
            after_png = os.path.join(a.out, "png", f"{r['prueba']}_{a.authoring}-after.png")
            if os.path.exists(after_png):
                os.replace(after_png, os.path.join(a.out, "png", f"{key}-after.png"))
        print(key, "intentos", r["intentos"], "llm_s", r["llm_s"], "tokens", r["eval_tokens"], "/", r["prompt_tokens"],
              "origen", r["origen"], "estado", r["estado"])
    json.dump(r4.CALLS, open(os.path.join(a.out, "llamadas_proxy.json"), "w"))
    print(json.dumps(total))


if __name__ == "__main__":
    main()
