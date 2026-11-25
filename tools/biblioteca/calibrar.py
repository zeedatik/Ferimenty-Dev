#!/usr/bin/env python3
"""Calibra la recuperación de símbolos: léxica frente a embedding (contrato v13).

Mide, sobre una lista de consultas de AJUSTE (sustantivos de las 10 narraciones de ajuste y vocabulario
general; NUNCA las narraciones held-out), cuántas se resuelven con un símbolo aceptable, con cuántos
falsos positivos y con qué umbral de coseno. Las consultas negativas son conceptos abstractos que no
deben dibujarse con un icono cualquiera.

Uso (Ollama activo con `nomic-embed-text`, sin compilaciones en marcha):
  python3 -I tools/biblioteca/calibrar.py
La recuperación léxica de aquí replica `Library::search` (palabras clave sin tildes ni plurales); si
cambia la de Rust hay que cambiarla aquí y volver a medir. Salida: tabla por umbral.
"""
import json
import math
import os
import re
import struct
import unicodedata
import urllib.request

AQUI = os.path.dirname(os.path.abspath(__file__))
LIB = os.path.join(AQUI, "..", "..", "crates", "ferimenty-playbook", "assets", "library")
FILLER = {"de", "del", "la", "el", "los", "las", "un", "una", "unos", "unas", "al", "en", "con", "y", "o", "a", "por", "para", "que", "se", "su", "sus", "mi", "tu"}

# consulta -> símbolos aceptables (ids sin `ic-`); [] = no debe resolverse (negativa)
SONDAS = {
    "pelota de fútbol": ["ball-football", "play-football"], "futbolista": ["play-football", "ball-football"],
    "cohete espacial": ["rocket"], "gatito": ["cat"], "lluvia fuerte": ["cloud-rain", "cloud-storm", "droplets"],
    "tormenta": ["cloud-storm"], "comprar": ["shopping-cart", "shopping-bag", "basket"], "microbio": ["virus", "bug"],
    "medicina": ["pill", "pills", "vaccine", "medicine-syrup"], "universidad": ["school", "chalkboard-teacher"],
    "profesor": ["chalkboard-teacher"], "ordenador": ["device-laptop", "device-desktop"], "móvil": ["device-mobile", "phone"],
    "reunión": ["users-group", "users", "friends"], "conducir": ["steering-wheel", "car"], "dormir": ["bed", "moon-stars", "moon"],
    "cansancio": ["bed", "moon", "moon-stars", "mood-sick", "mood-sad-dizzy"], "felicidad": ["mood-happy", "mood-smile", "mood-smile-beam", "mood-crazy-happy"],
    "enfado": ["mood-angry", "mood-annoyed"], "tristeza": ["mood-sad", "mood-cry"], "miedo": ["mood-nervous", "ghost", "mood-surprised"],
    "amor": ["heart", "hearts"], "dinero": ["coin", "coins", "cash", "moneybag", "cash-banknote"], "ahorro": ["pig-money", "coin", "coins", "moneybag"],
    "banco": ["building-bank"], "casa": ["home"], "ciudad": ["buildings", "building-skyscraper"], "tren": ["train"],
    "avión": ["plane"], "barco": ["ship", "sailboat"], "bicicleta": ["bike"], "mochila": ["backpack"], "maleta": ["luggage"],
    "mapa": ["map", "world-map"], "brújula": ["compass"], "reloj": ["clock", "alarm", "stopwatch"], "calendario": ["calendar"],
    "libro": ["book", "books"], "cuaderno": ["notebook"], "lápiz": ["pencil"], "tijeras": ["scissors"], "llave": ["key"],
    "candado": ["lock"], "contraseña": ["password", "lock", "key"], "nube": ["cloud"], "sol": ["sun"], "luna": ["moon"],
    "árbol": ["tree", "trees"], "flor": ["flower"], "semilla": ["seedling"], "montaña": ["mountain"], "volcán": ["volcano"],
    "pan": ["bread", "baguette"], "pizza": ["pizza"], "café": ["coffee", "cup", "mug"], "manzana": ["apple"], "huevo": ["egg"],
    "cerebro": ["brain"], "corazón": ["heart", "heartbeat"], "ojo": ["eye"], "oreja": ["ear"], "pulmones": ["lungs"],
    "microscopio": ["microscope"], "átomo": ["atom"], "adn": ["dna"], "vacuna": ["vaccine", "vaccine-bottle"],
    "trofeo": ["trophy"], "medalla": ["medal"], "estadio": ["building-stadium"], "gol": ["ball-football", "soccer-field"],
    "bombilla": ["bulb"], "idea": ["bulb"], "regalo": ["gift"], "fiesta": ["balloon", "confetti"], "música": ["music"],
    "cámara": ["camera"], "micrófono": ["microphone"], "teléfono": ["phone", "device-mobile"], "carta": ["mail", "mail-opened"],
    "escudo": ["shield"], "espada": ["sword", "swords"], "bomba": ["bomb"], "fuego": ["flame", "campfire"], "agua": ["droplet", "droplets", "glass-full"],
    "gráfica": ["chart-line", "chart-bar"], "crecimiento": ["trending-up", "seedling", "growth", "chart-line"], "caída": ["trending-down"],
    "pregunta": ["help", "question-mark"], "peligro": ["alert-triangle", "skull", "biohazard", "urgent"], "silencio": ["mood-silence"],
    "abrazo": ["heart-handshake", "hearts"], "amistad": ["friends", "heart-handshake"], "respirar": ["lungs", "wind", "yoga"],
    "meditar": ["yoga", "om", "mood-neutral"], "ejercicio": ["exercise", "barbell", "dumbbell", "run"], "correr": ["run", "run-sprint"],
    # negativas: no deben resolverse con un icono cualquiera
    "capitalismo": [], "democracia": [], "metafísica": [], "inflación galopante": [], "ironía": [], "burocracia": [],
    "nostalgia": [], "paradoja": [], "sostenibilidad": [], "gobernanza": [],
}


def fold(w):
    return "".join(c for c in unicodedata.normalize("NFD", w.lower()) if unicodedata.category(c) != "Mn").replace("ñ", "n")


def stem(w):
    if w.endswith("es") and len(w) - 2 >= 4:
        return w[:-2]
    return w[:-1] if w.endswith("s") else w


def toks(text):
    # igual que `norm_tokens`: `fold` de Rust conserva la ñ como n, sin descomponer acentos raros
    ws = [fold(w) for w in re.split(r"[^\w]+", text.lower()) if w]
    return [stem(w) for w in ws if w not in FILLER]


def embed(textos):
    out = []
    for i in range(0, len(textos), 32):
        req = urllib.request.Request("http://127.0.0.1:11434/api/embed", method="POST",
                                     data=json.dumps({"model": "nomic-embed-text", "input": textos[i:i + 32]}).encode(),
                                     headers={"Content-Type": "application/json"})
        out += json.load(urllib.request.urlopen(req, timeout=300))["embeddings"]
    return out


def main():
    lib = json.load(open(os.path.join(LIB, "iconos.json"), encoding="utf-8"))
    iconos = lib["icons"]
    dim = lib["embedding"]["dim"]
    raw = open(os.path.join(LIB, "embeddings.bin"), "rb").read()
    mat = [struct.unpack(f"{dim}b", raw[i * dim:(i + 1) * dim]) for i in range(len(iconos))]
    terminos = [[(toks(t), 1.0) for t in i["es"]] + [(toks(t), 0.7) for t in i["alias"]] for i in iconos]

    def lexico(q):
        qt = toks(q)
        mejor = []
        for idx, ts in enumerate(terminos):
            b = 0.0
            for t, w in ts:
                if not t:
                    continue
                if t == qt:
                    s = 1.0
                elif any(qt[k:k + len(t)] == t for k in range(len(qt) - len(t) + 1)):
                    s = 0.85
                elif any(t[k:k + len(qt)] == qt for k in range(len(t) - len(qt) + 1)):
                    s = 0.75
                else:
                    c = sum(1 for x in qt if x in t)
                    s = 0.8 * c / max(len(qt), len(t)) if c else 0.0
                b = max(b, s * w)
            mejor.append((b, iconos[idx]["id"]))
        return sorted(mejor, key=lambda x: (-x[0], x[1]))

    consultas = list(SONDAS)
    vecs = embed(["search_query: " + q for q in consultas])

    def coseno(q_i):
        v = vecs[q_i]
        n = math.sqrt(sum(x * x for x in v)) or 1
        res = []
        for idx, row in enumerate(mat):
            res.append((sum(a / 127 * b for a, b in zip(row, v)) / n, iconos[idx]["id"]))
        return sorted(res, key=lambda x: (-x[0], x[1]))

    pos = [q for q in consultas if SONDAS[q]]
    neg = [q for q in consultas if not SONDAS[q]]
    print(f"{len(pos)} consultas positivas, {len(neg)} negativas, {len(iconos)} símbolos")
    lex = {q: lexico(q) for q in consultas}
    emb = {q: coseno(i) for i, q in enumerate(consultas)}
    ok_lex = sum(1 for q in pos if lex[q][0][0] >= 0.70 and lex[q][0][1] in SONDAS[q])
    mal_lex = sum(1 for q in pos if lex[q][0][0] >= 0.70 and lex[q][0][1] not in SONDAS[q])
    fp_lex = sum(1 for q in neg if lex[q][0][0] >= 0.70)
    print(f"léxico (>= 0,70): {ok_lex}/{len(pos)} aciertos, {mal_lex} equivocados, {fp_lex}/{len(neg)} falsos positivos en negativas")
    print(f"{'umbral':>7}{'margen':>8}{'acierta':>9}{'yerra':>7}{'sin res.':>9}{'fp neg.':>9}  (léxico primero; embedding solo si el léxico no llega a 0,70)")
    for umbral in (0.55, 0.60, 0.62, 0.64, 0.66, 0.68, 0.70, 0.72):
        for margen in (0.0, 0.015, 0.03):
            a = y = s = 0
            for q in pos:
                if lex[q][0][0] >= 0.70:
                    best = lex[q][0][1]
                else:
                    (c1, i1), (c2, _) = emb[q][0], emb[q][1]
                    best = i1 if c1 >= umbral and c1 - c2 >= margen else None
                if best is None:
                    s += 1
                elif best in SONDAS[q]:
                    a += 1
                else:
                    y += 1
            fp = 0
            for q in neg:
                if lex[q][0][0] >= 0.70:
                    fp += 1
                    continue
                (c1, _), (c2, _) = emb[q][0], emb[q][1]
                fp += int(c1 >= umbral and c1 - c2 >= margen)
            print(f"{umbral:>7.2f}{margen:>8.3f}{a:>9}{y:>7}{s:>9}{fp:>9}")
    print("\nMejores coseno de las negativas:", ", ".join(f"{q}={emb[q][0][0]:.2f}→{emb[q][0][1]}" for q in neg))
    print("Peores aciertos léxicos fallidos (sin resolver o erróneos):")
    for q in pos:
        if not (lex[q][0][0] >= 0.70 and lex[q][0][1] in SONDAS[q]):
            print(f"  {q}: léxico {lex[q][0][0]:.2f}→{lex[q][0][1]}; embedding {emb[q][0][0]:.2f}→{emb[q][0][1]} ({emb[q][1][0]:.2f}→{emb[q][1][1]})")


if __name__ == "__main__":
    main()
