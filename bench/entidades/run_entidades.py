#!/usr/bin/env python3
"""Prueba de viabilidad: ¿puede Qwen3-4B (Ollama nativo) dibujar entidades arbitrarias como SVG saneado?

Estrategia 1 (libre): una llamada, SVG con contrato cerrado, hasta 2 reintentos con retroalimentacion
  (error del saneador o render vacio).
Estrategia 2 (plantilla): el LLM solo elige plantilla y parametros (JSON) sobre esqueletos de codigo
  (plantillas.py); hasta 2 reintentos con el error de validacion.
14 entidades x 3 estilos (flat = plano vectorial, pixel = pixel art 8-bit, picto = pictograma/silueta).

Uso:
  python3 bench/entidades/run_entidades.py [--modelo qwen3:4b-instruct-2507-q4_K_M] [--salida DIR_PNG]
        [--estrategias libre,plantilla] [--estilos flat,pixel,picto] [--solo car,dog]
Los resultados se guardan por entidad en bench/entidades/resultados/<modelo>/ y se reanuda (salta lo hecho).
Requiere `ollama serve` y Brave/Chromium (FERIMENTY_CHROMIUM). No ejecutar con otro modelo grande cargado.
"""
import argparse
import json
import os
import re
import sys
import time
import urllib.request

AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, AQUI)
import plantillas as T  # noqa: E402
import render  # noqa: E402
import sanear  # noqa: E402

OLLAMA = os.environ.get("OLLAMA_HOST_URL", "http://127.0.0.1:11434")
MODELO = "qwen3:4b-instruct-2507-q4_K_M"
MAX_INTENTOS = 3  # 1 + 2 reintentos

# id, descripcion, ids semanticos
ENTIDADES = [
    ("car", "un carro (automóvil) rojo visto de lado, con ventanas, faros y dos ruedas visibles", "body, cabin, window, wheel-front, wheel-rear, headlight"),
    ("building", "un edificio de oficinas alto con filas de ventanas y una puerta", "body, windows, door, roof"),
    ("dog", "un perro marrón de pie visto de lado, con cuatro patas, cola, orejas y hocico", "body, head, ear, snout, leg-front, leg-back, tail"),
    ("cat", "un gato gris de pie visto de lado, con orejas puntiagudas, cola larga y bigotes", "body, head, ear, tail, leg-front, leg-back, whiskers"),
    ("tree", "un árbol frondoso con tronco marrón y copa verde", "trunk, crown"),
    ("house", "una casa pequeña con techo a dos aguas, puerta, ventana y chimenea", "wall, roof, door, window, chimney"),
    ("plane", "un avión comercial visto de lado, con alas, cola y ventanillas", "fuselage, wing, tail, windows, cockpit"),
    ("bicycle", "una bicicleta vista de lado, con dos ruedas, cuadro, manubrio y asiento", "wheel-front, wheel-rear, frame, handlebar, seat"),
    ("boat", "un barco de vela sobre el agua, con casco, mástil y vela", "hull, mast, sail, water"),
    ("train", "un tren con locomotora y dos vagones visto de lado, con ruedas", "loco-body, cab, chimney, wagon, wheels"),
    ("person-stand", "una persona adulta de pie, vista de frente, con cabeza, torso, dos brazos y dos piernas", "head, torso, arm-l, arm-r, leg-l, leg-r"),
    ("person-walk", "una persona adulta caminando hacia la derecha, vista de lado, con un brazo y una pierna adelantados", "head, torso, arm-l, arm-r, leg-l, leg-r"),
    ("table", "una mesa de madera con una silla al lado", "tabletop, table-leg, seat, backrest, chair-leg"),
    ("window", "una ventana de navegador web con barra de título, tres botones redondos y barra de direcciones", "window, titlebar, address, content"),
]
# lo que pide cada estilo: reglas de texto para el prompt, paleta
ESTILOS = {
    "flat": ("Ilustración plana vectorial: formas rellenas con contorno oscuro de 3 de grosor (stroke=\"#264653\" stroke-width=\"3\" stroke-linejoin=\"round\"), sin degradados ni sombras.",
             ["#264653", "#2a9d8f", "#e9c46a", "#f4a261", "#e76f51", "#f1faee", "#8ecae6", "#adb5bd", "#8d5a3b", "#52b788"]),
    "pixel": ("Pixel art de 8 bits: SOLO <rect> alineados a una rejilla de 32x32 celdas de 4 unidades (x, y, width y height múltiplos de 4), sin contornos (stroke=\"none\"), sin curvas.",
              ["#0b132b", "#1c2541", "#3a506b", "#5bc0be", "#f4d35e", "#ee6c4d", "#f8f9fa", "#7b2d26"]),
    "picto": ("Pictograma de silueta: una sola forma plana de color #1d3557 (fill=\"#1d3557\"), sin contornos ni degradados; los detalles interiores se dibujan con #f1faee.",
              ["#1d3557", "#f1faee"]),
}
# nombre del estilo en resultados: flat, pixel, picto


def ollama(messages, num_predict, fmt=None, modelo=MODELO):
    body = {"model": modelo, "messages": messages, "stream": False, "keep_alive": "10m",
            "options": {"temperature": 0.2, "seed": 7, "num_ctx": 4096, "num_predict": num_predict}}
    if fmt:
        body["format"] = fmt
    req = urllib.request.Request(OLLAMA + "/api/chat", json.dumps(body).encode(), {"Content-Type": "application/json"})
    t0 = time.time()
    with urllib.request.urlopen(req, timeout=900) as r:
        j = json.load(r)
    return {"text": j["message"]["content"], "tok_in": j.get("prompt_eval_count", 0), "tok_out": j.get("eval_count", 0),
            "seg": round(time.time() - t0, 1), "truncado": j.get("done_reason") == "length"}


def prompt_libre(desc, ids, estilo):
    regla, paleta = ESTILOS[estilo]
    return (f"Dibuja {desc}.\n\n"
            "Contrato del SVG (todo lo que no lo cumpla se rechaza):\n"
            "- Raíz exacta: <svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 128 128\"> sin width ni height.\n"
            "- Solo estos elementos: g, path, circle, ellipse, rect, line, polyline, polygon. Prohibido: text, image, defs, style, script, use, href, filter, gradientes, clipPath.\n"
            "- Como máximo 60 elementos; todo dentro de 0..128; la figura ocupa al menos la mitad del lienzo y su base apoya en y=104.\n"
            f"- Cada parte va en un <g id=\"...\"> con estos ids (minúsculas y guiones): {ids}.\n"
            f"- Estilo: {regla}\n"
            f"- Colores solo hexadecimales de esta paleta: {' '.join(paleta)}.\n"
            "Ejemplo de sintaxis (NO es el dibujo pedido): <g id=\"body\"><rect x=\"20\" y=\"60\" width=\"80\" height=\"30\" fill=\"#e76f51\"/></g>\n"
            "Responde únicamente con el documento SVG, sin explicación ni bloque de código.")


def extraer_svg(txt):
    txt = re.sub(r"<think>.*?</think>", "", txt, flags=re.S).strip()
    m = re.search(r"<svg\b.*</svg>", txt, flags=re.S)
    return m.group(0) if m else txt


def estrategia_libre(ent, estilo, modelo):
    eid, desc, ids = ent
    paleta = ESTILOS[estilo][1]
    msgs = [{"role": "system", "content": "Eres un ilustrador técnico. Respondes solo con un documento SVG válido y nada más."},
            {"role": "user", "content": prompt_libre(desc, ids, estilo)}]
    intentos, tok_in, tok_out, seg = [], 0, 0, 0.0
    svg = None
    for i in range(MAX_INTENTOS):
        r = ollama(msgs, 2600, modelo=modelo)
        tok_in += r["tok_in"]
        tok_out += r["tok_out"]
        seg += r["seg"]
        raw = extraer_svg(r["text"])
        ok, limpio, errs, info = sanear.sanitize(raw, paleta)
        motivo = None
        if ok:
            m = render.measure(limpio)
            motivo = render.empty_reason(m)
            info["bbox"] = [round(m[k], 1) for k in ("x", "y", "w", "h")]
            info["formas"] = m["n"]
        err = errs if not ok else ([motivo] if motivo else [])
        intentos.append({"ok": ok and not motivo, "errores": err, "truncado": r["truncado"], "tok_out": r["tok_out"], "seg": r["seg"], "info": {k: v for k, v in info.items() if k != "ids"}})
        if ok and not motivo:
            svg = limpio
            break
        msgs += [{"role": "assistant", "content": r["text"][:6000]},
                 {"role": "user", "content": "Tu SVG fue rechazado:\n- " + "\n- ".join(err) + "\nCorrígelo y responde solo con el SVG completo."}]
    return {"entidad": eid, "estilo": estilo, "estrategia": "libre", "ok": svg is not None, "primera": intentos[0]["ok"],
            "intentos": intentos, "tok_in": tok_in, "tok_out": tok_out, "seg": round(seg, 1), "svg": svg}


def prompt_plantilla(desc):
    return ("Elige UNA plantilla y sus parámetros para representar esta entidad:\n"
            f"«{desc}»\n\nPlantillas y parámetros permitidos:\n{T.catalog_text()}\n\n"
            "Responde solo un objeto JSON {\"template\": \"...\", \"params\": {...}} con valores de las listas; "
            "los parámetros que no apliquen se omiten. Para una persona caminando use pose=walk y para una de pie pose=stand.")


def estrategia_plantilla(ent, modelo):
    """El LLM se llama UNA vez por entidad (los parametros no dependen del estilo); se renderiza en 3 estilos."""
    eid, desc, _ = ent
    msgs = [{"role": "system", "content": "Eres un asistente que configura plantillas de ilustración. Respondes solo JSON válido."},
            {"role": "user", "content": prompt_plantilla(desc)}]
    intentos, tok_in, tok_out, seg = [], 0, 0, 0.0
    sel = None
    for i in range(MAX_INTENTOS):
        r = ollama(msgs, 500, fmt="json", modelo=modelo)
        tok_in += r["tok_in"]
        tok_out += r["tok_out"]
        seg += r["seg"]
        errs, full, name = [], None, None
        try:
            j = json.loads(r["text"])
            name = j.get("template")
            full, errs = T.validate(name, j.get("params", {}))
        except Exception as e:  # noqa: BLE001
            errs = [f"JSON invalido: {e}"]
        intentos.append({"ok": not errs, "errores": errs, "respuesta": r["text"][:400], "tok_out": r["tok_out"], "seg": r["seg"]})
        if not errs:
            sel = {"template": name, "params": full}
            break
        msgs += [{"role": "assistant", "content": r["text"][:1500]},
                 {"role": "user", "content": "Rechazado:\n- " + "\n- ".join(errs) + "\nCorrige y responde solo el JSON."}]
    return {"entidad": eid, "estrategia": "plantilla", "ok": sel is not None, "primera": intentos[0]["ok"], "intentos": intentos,
            "tok_in": tok_in, "tok_out": tok_out, "seg": round(seg, 1), "seleccion": sel}


def render_plantilla(sel, estilo):
    svg = T.build(sel["template"], sel["params"], estilo)
    ok, limpio, errs, info = sanear.sanitize(svg, ESTILOS[estilo][1])
    if not ok:
        return None, errs, info
    m = render.measure(limpio)
    return (limpio, [render.empty_reason(m)] if render.empty_reason(m) else [], dict(info, formas=m["n"]))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--modelo", default=MODELO)
    ap.add_argument("--salida", default=os.path.abspath(os.path.join(AQUI, "..", "..", "pruebas", "entidades")))
    ap.add_argument("--estrategias", default="libre,plantilla")
    ap.add_argument("--estilos", default="flat,pixel,picto")
    ap.add_argument("--solo", default="")
    a = ap.parse_args()
    tag = re.sub(r"[^a-z0-9.-]", "_", a.modelo.lower())
    rdir = os.path.join(AQUI, "resultados", tag)
    os.makedirs(rdir, exist_ok=True)
    os.makedirs(a.salida, exist_ok=True)
    ents = [e for e in ENTIDADES if not a.solo or e[0] in a.solo.split(",")]
    estilos = a.estilos.split(",")
    for estrategia in a.estrategias.split(","):
        for ent in ents:
            if estrategia == "libre":
                for est in estilos:
                    f = os.path.join(rdir, f"libre-{est}-{ent[0]}.json")
                    if os.path.exists(f):
                        continue
                    res = estrategia_libre(ent, est, a.modelo)
                    json.dump(res, open(f, "w"), ensure_ascii=False, indent=1)
                    print(f"libre {est:5} {ent[0]:13} ok={res['ok']} primera={res['primera']} intentos={len(res['intentos'])} {res['seg']}s {res['tok_out']}tok", flush=True)
            else:
                f = os.path.join(rdir, f"plantilla-{ent[0]}.json")
                if not os.path.exists(f):
                    res = estrategia_plantilla(ent, a.modelo)
                    res["render"] = {}
                    if res["ok"]:
                        for est in estilos:
                            svg, err, info = render_plantilla(res["seleccion"], est)
                            res["render"][est] = {"ok": svg is not None and not err, "errores": err, "svg": svg, "info": {k: v for k, v in info.items() if k != "ids"}}
                    json.dump(res, open(f, "w"), ensure_ascii=False, indent=1)
                    print(f"plantilla {ent[0]:13} ok={res['ok']} primera={res['primera']} intentos={len(res['intentos'])} {res['seg']}s {res['tok_out']}tok -> {res.get('seleccion')}", flush=True)
    # hojas de contacto y PNG por entidad
    sub = os.path.join(a.salida, tag)
    os.makedirs(sub, exist_ok=True)
    for estrategia in a.estrategias.split(","):
        for est in estilos:
            tiles = []
            for ent in ents:
                if estrategia == "libre":
                    r = json.load(open(os.path.join(rdir, f"libre-{est}-{ent[0]}.json")))
                    svg, estado = r["svg"], f"{'OK' if r['ok'] else 'FALLO'} {len(r['intentos'])} int, {r['seg']}s, {r['tok_out']}t"
                else:
                    r = json.load(open(os.path.join(rdir, f"plantilla-{ent[0]}.json")))
                    rr = r.get("render", {}).get(est)
                    svg = rr["svg"] if rr else None
                    estado = (f"{r['seleccion']['template']} " if r["ok"] else "FALLO ") + f"{len(r['intentos'])} int, {r['seg']}s, {r['tok_out']}t"
                    if rr and not rr["ok"]:
                        svg = None
                tiles.append((ent[0], svg, est, estado))
                if svg:
                    render.png(svg, os.path.join(sub, f"{estrategia}-{est}-{ent[0]}.png"), est)
            render.sheet(tiles, os.path.join(sub, f"hoja-{estrategia}-{est}.png"))
            print("hoja", os.path.join(sub, f"hoja-{estrategia}-{est}.png"))


if __name__ == "__main__":
    main()
