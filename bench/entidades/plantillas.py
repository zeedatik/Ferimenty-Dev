"""Plantillas parametricas (estrategia 2): esqueletos definidos por CODIGO; el LLM solo elige
plantilla, partes y colores. Una plantilla devuelve partes {g, k, a, c, d}:
  g=id semantico del grupo, k=tipo (rect, circ, ell, poly, cap, ring), a=geometria, c=color hex,
  d=True si es detalle (en pictograma se pinta con el color de fondo).
Tres renderizadores de estilo (plano, pixel, pictograma) convierten las mismas partes en SVG;
el pixel art rasteriza a una rejilla de 32x32 celdas de 4 unidades.
"""
import math

COLORS = {"red": "#e63946", "blue": "#3a86ff", "green": "#52b788", "yellow": "#ffd166",
          "orange": "#f4a261", "purple": "#8e6bbf", "pink": "#f28fad", "brown": "#8d5a3b",
          "black": "#2b2d42", "white": "#f8f9fa", "gray": "#adb5bd", "beige": "#e9d8a6",
          "teal": "#2a9d8f", "navy": "#264653", "blond": "#e9c46a"}
SKIN = {"light": "#f6d3b8", "tan": "#d9a066", "brown": "#a96a3f", "dark": "#6b4226"}
INK, GLASS, LIGHT, HUB, WOOD, WATER, WHITE = "#2b2d42", "#bde0fe", "#ffd166", "#adb5bd", "#b5835a", "#8ecae6", "#f8f9fa"
COLOR_NAMES = sorted(COLORS)

P = lambda g, k, a, c, d=False: {"g": g, "k": k, "a": a, "c": c, "d": d}  # noqa: E731


def col(name, default):
    return COLORS.get(name, default)


# ---------------------------------------------------------------- plantillas
def car(p):
    body, acc = col(p["color"], COLORS["red"]), col(p["accent"], COLORS["navy"])
    kind = p["kind"]
    parts = []
    if kind == "van":
        parts += [P("body", "rect", (12, 40, 98, 48), body),
                  P("window", "rect", (78, 46, 26, 20), GLASS, True), P("window", "rect", (22, 46, 44, 20), GLASS, True)]
    elif kind == "pickup":
        parts += [P("body", "rect", (12, 62, 100, 26), body), P("cabin", "poly", [(14, 62), (22, 42), (58, 42), (66, 62)], acc),
                  P("window", "poly", [(24, 60), (28, 47), (54, 47), (58, 60)], GLASS, True)]
    else:
        parts += [P("body", "rect", (12, 64, 104, 24), body),
                  P("cabin", "poly", [(30, 64), (42, 42), (84, 42), (98, 64)], body),
                  P("window", "poly", [(36, 62), (45, 47), (62, 47), (62, 62)], GLASS, True),
                  P("window", "poly", [(67, 62), (67, 47), (82, 47), (92, 62)], GLASS, True)]
    parts += [P("stripe", "rect", (12, 76, 104, 5), acc, True),
              P("headlight", "rect", (108, 68, 8, 7), LIGHT, True),
              P("wheel-rear", "circ", (34, 90, 12), INK), P("wheel-rear", "circ", (34, 90, 5), HUB, True),
              P("wheel-front", "circ", (94, 90, 12), INK), P("wheel-front", "circ", (94, 90, 5), HUB, True)]
    return parts


def building(p):
    body, acc = col(p["color"], COLORS["gray"]), col(p["accent"], COLORS["red"])
    n = p["floors"]
    top = 104 - 12 * n
    parts = [P("body", "rect", (34, top, 60, 104 - top), body)]
    if p["roof"] == "antenna":
        parts += [P("antenna", "rect", (63, top - 14, 3, 14), INK), P("antenna", "circ", (64, top - 15, 3), acc)]
    else:
        parts += [P("roof", "rect", (30, top - 5, 68, 6), acc)]
    lit = {"none": 0, "some": 1, "all": 2}[p["windows"]]
    for r in range(n - 1):
        for c in range(3):
            on = lit == 2 or (lit == 1 and (r + c) % 2 == 0)
            parts.append(P("windows", "rect", (41 + c * 17, top + 4 + 12 * r, 11, 7), LIGHT if on else GLASS, True))
    parts.append(P("door", "rect", (56, 90, 16, 14), INK, True))
    return parts


def house(p):
    wall, roof = col(p["wall"], COLORS["beige"]), col(p["roof"], COLORS["red"])
    two = p["floors"] == 2
    top = 40 if two else 62
    parts = []
    if p["chimney"]:
        parts.append(P("chimney", "rect", (84, top - 28, 10, 30), COLORS["brown"]))
    parts += [P("wall", "rect", (28, top, 72, 104 - top), wall),
              P("roof", "poly", [(18, top + 2), (64, top - 34), (110, top + 2)], roof),
              P("door", "rect", (56, 80, 16, 24), COLORS["brown"], True),
              P("window", "rect", (35, 74, 14, 14), GLASS, True), P("window", "rect", (79, 74, 14, 14), GLASS, True)]
    if two:
        parts += [P("window", "rect", (35, 48, 14, 14), GLASS, True), P("window", "rect", (79, 48, 14, 14), GLASS, True)]
    return parts


def tree(p):
    leaf, kind = col(p["leaf"], COLORS["green"]), p["kind"]
    if kind == "pine":
        return [P("trunk", "rect", (58, 82, 12, 22), WOOD),
                P("crown", "poly", [(64, 8), (40, 44), (88, 44)], leaf), P("crown", "poly", [(64, 26), (34, 62), (94, 62)], leaf),
                P("crown", "poly", [(64, 44), (28, 84), (100, 84)], leaf)]
    if kind == "palm":
        return [P("trunk", "cap", (62, 104, 70, 50, 5), WOOD),
                P("crown", "poly", [(70, 50), (26, 40), (36, 58)], leaf), P("crown", "poly", [(70, 50), (114, 40), (104, 58)], leaf),
                P("crown", "poly", [(70, 50), (48, 20), (66, 38)], leaf), P("crown", "poly", [(70, 50), (92, 20), (76, 38)], leaf)]
    return [P("trunk", "rect", (58, 62, 13, 42), WOOD),
            P("crown", "circ", (46, 56, 20), leaf), P("crown", "circ", (82, 56, 20), leaf), P("crown", "circ", (64, 38, 26), leaf)]


def animal(p):
    coat, collar = col(p["coat"], COLORS["brown"]), col(p["collar"], COLORS["blue"])
    dark = INK
    dog = p["species"] == "dog"
    parts = []
    if dog:
        parts += [P("tail", "cap", (34, 62, 18, 42, 4), coat)]
    else:
        parts += [P("tail", "cap", (34, 66, 20, 52, 3.5), coat), P("tail", "cap", (20, 52, 26, 34, 3.5), coat)]
    ry = 16 if dog else 13
    parts += [P("body", "ell", (62, 68, 30, ry), coat)]
    for i, x in enumerate((38, 49, 74, 85)):
        parts.append(P("leg-back" if i < 2 else "leg-front", "rect", (x, 74, 8 if dog else 6, 28), coat))
    parts += [P("head", "circ", (98, 50, 13 if dog else 12), coat)]
    if p["pattern"] == "spots":
        parts += [P("spots", "circ", (52, 62, 6), dark, True), P("spots", "circ", (70, 72, 5), dark, True)]
    if dog:
        parts += [P("snout", "ell", (112, 55, 11, 7), coat), P("nose", "circ", (121, 53, 3), dark, True),
                  P("ear", "ell", (89, 48, 6, 13), dark)]
    else:
        parts += [P("ear", "poly", [(88, 44), (90, 24), (102, 38)], coat), P("ear", "poly", [(98, 38), (106, 24), (110, 42)], coat),
                  P("nose", "circ", (108, 54, 2.5), COLORS["pink"], True),
                  P("whiskers", "cap", (108, 56, 124, 52, 0.8), dark, True), P("whiskers", "cap", (108, 58, 124, 60, 0.8), dark, True)]
    parts += [P("eye", "circ", (101, 46, 2.2), dark, True),
              P("collar", "rect", (88, 56, 7, 14), collar, True)]
    return parts


def airplane(p):
    body, acc = col(p["color"], COLORS["white"]), col(p["accent"], COLORS["blue"])
    parts = [P("tail", "poly", [(18, 58), (10, 28), (30, 28), (44, 56)], acc),
             P("wing", "poly", [(54, 64), (80, 64), (56, 96), (42, 96)], acc),
             P("fuselage", "ell", (64, 62, 52, 11), body)]
    if p["kind"] == "jet":
        parts.append(P("engine", "ell", (64, 78, 10, 5), INK))
    else:
        parts += [P("propeller", "rect", (115, 50, 4, 24), INK), P("engine", "circ", (112, 62, 4), INK)]
    parts.append(P("cockpit", "poly", [(94, 56), (108, 56), (112, 61), (94, 61)], GLASS, True))
    for i in range(6):
        parts.append(P("windows", "circ", (30 + i * 9, 60, 2.4), GLASS, True))
    return parts


def bicycle(p):
    fr = col(p["frame"], COLORS["red"])
    parts = [P("wheel-rear", "ring", (34, 82, 19, 4), INK), P("wheel-front", "ring", (94, 82, 19, 4), INK)]
    for a in [(34, 82, 52, 54), (52, 54, 84, 54), (34, 82, 60, 82), (60, 82, 52, 54), (60, 82, 84, 54), (84, 54, 94, 82)]:
        parts.append(P("frame", "cap", a + (2.2,), fr))
    parts += [P("handlebar", "cap", (84, 54, 86, 42, 2), INK), P("handlebar", "cap", (86, 42, 96, 42, 2), INK),
              P("seat", "rect", (44, 48, 16, 5), INK), P("crank", "circ", (60, 82, 4), INK)]
    if p["basket"]:
        parts.append(P("basket", "rect", (94, 40, 16, 12), COLORS["orange"], True))
    return parts


def boat(p):
    hull, sail = col(p["hull"], COLORS["red"]), col(p["sail"], COLORS["white"])
    parts = [P("hull", "poly", [(16, 80), (112, 80), (96, 100), (32, 100)], hull)]
    if p["kind"] == "sailboat":
        parts = [P("mast", "rect", (62, 14, 4, 66), INK), P("sail", "poly", [(68, 16), (68, 76), (104, 76)], sail),
                 P("jib", "poly", [(60, 26), (60, 76), (30, 76)], sail)] + parts
    else:
        parts += [P("cabin", "rect", (42, 56, 46, 24), WHITE), P("funnel", "rect", (58, 38, 16, 18), sail),
                  P("portholes", "circ", (52, 66, 4), GLASS, True), P("portholes", "circ", (65, 66, 4), GLASS, True),
                  P("portholes", "circ", (78, 66, 4), GLASS, True)]
        parts = parts[:1] + parts[1:]
    parts.append(P("water", "rect", (0, 92, 128, 16), WATER, True))
    return parts


def train(p):
    body, acc = col(p["color"], COLORS["yellow"]), col(p["accent"], COLORS["red"])
    n = p["wagons"]
    parts = [P("rail", "rect", (0, 100, 128, 3), INK)]
    xs = [54, 92][:n]
    for x in xs:
        parts.append(P("wagon", "rect", (x, 52, 34 if n == 2 else 40, 36), body))
        for k in range(2):
            parts.append(P("wagon", "rect", (x + 5 + k * 15, 58, 10, 10), GLASS, True))
    parts += [P("loco-body", "rect", (26, 56, 30, 32), body), P("cab", "rect", (4, 44, 24, 44), body),
              P("roof", "rect", (2, 40, 28, 6), acc), P("window", "rect", (10, 52, 12, 14), GLASS, True),
              P("chimney", "rect", (40, 40, 9, 16), INK), P("buffer", "poly", [(56, 88), (62, 100), (56, 100)], acc, True)]
    for x in (14, 34, 48):
        parts += [P("wheels", "circ", (x, 94, 7), INK), P("wheels", "circ", (x, 94, 2.5), HUB, True)]
    for x in ([64, 82, 102, 120] if n == 2 else [66, 84] if n == 1 else []):
        parts += [P("wheels", "circ", (x, 94, 7), INK), P("wheels", "circ", (x, 94, 2.5), HUB, True)]
    return parts


def person(p):
    s = {"child": 0.72, "adult": 1.0, "elder": 0.94}[p["age"]]
    skin, hair = SKIN[p["skin"]], col(p["hair"], COLORS["black"])
    top, bottom, acc = col(p["top"], COLORS["blue"]), col(p["bottom"], COLORS["navy"]), col(p["accent"], COLORS["red"])
    w = {"slim": 14, "average": 18, "broad": 23}[p["build"]] * (0.9 if p["age"] == "child" else 1)
    leg, torso, ua, fa, ul = 36 * s, 30 * s, 16 * s, 15 * s, 18 * s
    hr = 11 * s * (1.25 if p["age"] == "child" else 1)
    stoop = 4 if p["age"] == "elder" else 0
    hip = (64, 106 - leg)
    sh = (64 + stoop, hip[1] - torso)
    hd = (64 + stoop * 1.6, sh[1] - hr - 3)
    pose = p["pose"]
    walk = pose == "walk"
    # (hombro_dx, ang_brazo_sup, ang_antebrazo) / (cadera_dx, ang_muslo, ang_pierna)
    if walk:
        arms = {"l": (0, 28, 45), "r": (0, -26, -8)}
        legs = {"l": (0, 26, 10), "r": (0, -22, -36)}
    elif pose == "wave":
        arms = {"l": (-w / 2 - 2, -14, -10), "r": (w / 2 + 2, 150, 175)}
        legs = {"l": (-6, -5, -5), "r": (6, 5, 5)}
    else:
        arms = {"l": (-w / 2 - 2, -12, -8), "r": (w / 2 + 2, 12, 8)}
        legs = {"l": (-6, -5, -3), "r": (6, 5, 3)}

    def fk(o, a1, a2, l1, l2):
        r1, r2 = math.radians(a1), math.radians(a2)
        j = (o[0] + math.sin(r1) * l1, o[1] + math.cos(r1) * l1)
        e = (j[0] + math.sin(r2) * l2, j[1] + math.cos(r2) * l2)
        return j, e

    parts = []
    # brazo trasero (r) y piernas antes del torso
    def limb_arm(side, front):
        dx, a1, a2 = arms[side]
        j, e = fk((sh[0] + dx, sh[1] + 2), a1, a2, ua, fa)
        o = (sh[0] + dx, sh[1] + 2)
        return [P("arm-" + side, "cap", (o[0], o[1], j[0], j[1], 3.6 * s + 0.6), top),
                P("arm-" + side, "cap", (j[0], j[1], e[0], e[1], 3.0 * s + 0.4), skin),
                P("arm-" + side, "circ", (e[0], e[1], 3.4 * s + 0.4), skin)]

    def limb_leg(side):
        dx, a1, a2 = legs[side]
        o = (hip[0] + dx, hip[1])
        j, e = fk(o, a1, a2, ul, ul)
        fx = 5 if walk else (-2 if side == "l" else 2)
        return [P("leg-" + side, "cap", (o[0], o[1], j[0], j[1], 4.6 * s + 0.4), bottom),
                P("leg-" + side, "cap", (j[0], j[1], e[0], e[1], 4.0 * s + 0.4), bottom),
                P("leg-" + side, "rect", (e[0] - 4.5 + (fx if walk else fx), e[1] - 1.5, 9 * s + 2, 4.5), INK)]

    parts += limb_arm("r", False)
    if p["accessory"] == "backpack":
        parts.append(P("backpack", "rect", (sh[0] - w / 2 - 8, sh[1] + 2, 11, torso * 0.8), acc))
    parts += limb_leg("r") + limb_leg("l")
    parts.append(P("torso", "cap", (sh[0], sh[1] + 2, hip[0], hip[1] - 2, w / 2), top))
    parts.append(P("torso", "rect", (hip[0] - w / 2, hip[1] - 6, w, 8), bottom))
    parts.append(P("neck", "rect", (hd[0] - 3, sh[1] - 4, 6, 7), skin))
    hs = p["hair_style"]
    if hs in ("long",):
        parts.append(P("hair", "rect", (hd[0] - hr * 1.05, hd[1] - hr * 0.3, hr * 2.1, hr * 2.4), hair))
    if hs == "bun":
        parts.append(P("hair", "circ", (hd[0], hd[1] - hr - 4 * s, hr * 0.5), hair))
    parts.append(P("head", "circ", (hd[0], hd[1], hr), skin))
    if hs != "bald":
        parts.append(P("hair", "ell", (hd[0], hd[1] - hr * 0.42, hr * 1.04, hr * 0.7), hair))
    if hs == "curly":
        for dx, dy, rr in ((-0.75, -0.55, 0.5), (0, -0.95, 0.55), (0.75, -0.55, 0.5)):
            parts.append(P("hair", "circ", (hd[0] + dx * hr, hd[1] + dy * hr, rr * hr), hair))
    ex = 0.42 * hr
    if walk:
        parts += [P("face", "circ", (hd[0] + 0.5 * hr, hd[1] + 0.1 * hr, 1.5 * s + 0.3), INK, True)]
    else:
        parts += [P("face", "circ", (hd[0] - ex, hd[1] + 0.15 * hr, 1.5 * s + 0.3), INK, True),
                  P("face", "circ", (hd[0] + ex, hd[1] + 0.15 * hr, 1.5 * s + 0.3), INK, True),
                  P("face", "cap", (hd[0] - 2.5, hd[1] + hr * 0.55, hd[0] + 2.5, hd[1] + hr * 0.55, 0.8), INK, True)]
    acc_t = p["accessory"]
    if acc_t == "glasses" and not walk:
        parts += [P("glasses", "ring", (hd[0] - ex, hd[1] + 0.15 * hr, 3.3 * s + 0.5, 1.4), INK, True),
                  P("glasses", "ring", (hd[0] + ex, hd[1] + 0.15 * hr, 3.3 * s + 0.5, 1.4), INK, True),
                  P("glasses", "cap", (hd[0] - ex + 3, hd[1] + 0.15 * hr, hd[0] + ex - 3, hd[1] + 0.15 * hr, 0.7), INK, True)]
    elif acc_t == "glasses":
        parts.append(P("glasses", "ring", (hd[0] + 0.5 * hr, hd[1] + 0.1 * hr, 3.3 * s + 0.5, 1.4), INK, True))
    if acc_t == "hat":
        parts += [P("hat", "rect", (hd[0] - hr * 1.4, hd[1] - hr * 0.9, hr * 2.8, 3.5), acc),
                  P("hat", "rect", (hd[0] - hr * 0.85, hd[1] - hr * 1.7, hr * 1.7, hr * 0.85), acc)]
    parts += limb_arm("l", True)
    return parts


def table(p):
    wood, ch = col(p["wood"], COLORS["brown"]), col(p["chair"], COLORS["red"])
    return [P("table-leg", "rect", (18, 66, 6, 38), wood), P("table-leg", "rect", (74, 66, 6, 38), wood),
            P("tabletop", "rect", (12, 58, 74, 8), wood),
            P("chair-leg", "rect", (90, 80, 5, 24), ch), P("chair-leg", "rect", (108, 80, 5, 24), ch),
            P("backrest", "rect", (108, 46, 6, 36), ch), P("seat", "rect", (88, 74, 26, 7), ch),
            P("mug", "rect", (30, 46, 10, 12), WHITE, True), P("mug", "ring", (41, 52, 3, 1.5), WHITE, True)]


def device(p):
    kind, scr = p["kind"], col(p["screen"], COLORS["blue"])
    if kind == "phone":
        return [P("body", "rect", (40, 10, 48, 94), INK), P("screen", "rect", (45, 20, 38, 70), scr, True),
                P("ui", "rect", (50, 26, 28, 6), WHITE, True), P("ui", "rect", (50, 38, 28, 24), COLORS["orange"], True),
                P("ui", "rect", (50, 68, 28, 6), WHITE, True), P("button", "circ", (64, 97, 3), HUB, True),
                P("camera", "circ", (64, 15, 2), HUB, True)]
    if kind == "monitor":
        return [P("stand", "rect", (56, 80, 16, 18), INK), P("stand", "rect", (40, 98, 48, 6), INK),
                P("body", "rect", (12, 16, 104, 66), INK), P("screen", "rect", (18, 22, 92, 54), scr, True),
                P("ui", "rect", (26, 30, 40, 8), WHITE, True), P("ui", "rect", (26, 44, 60, 22), COLORS["orange"], True)]
    return [P("window", "rect", (8, 16, 112, 84), WHITE), P("titlebar", "rect", (8, 16, 112, 16), scr),
            P("dots", "circ", (19, 24, 2.8), COLORS["red"], True), P("dots", "circ", (28, 24, 2.8), COLORS["yellow"], True),
            P("dots", "circ", (37, 24, 2.8), COLORS["green"], True), P("address", "rect", (46, 20, 68, 8), WHITE, True),
            P("content", "rect", (16, 42, 30, 28), COLORS["orange"], True), P("content", "rect", (49, 42, 30, 28), scr, True),
            P("content", "rect", (82, 42, 30, 28), COLORS["green"], True), P("lines", "rect", (16, 78, 96, 4), HUB, True),
            P("lines", "rect", (16, 86, 70, 4), HUB, True)]


def _int(lo, hi):
    return list(range(lo, hi + 1))


T = {
    "car": (car, {"kind": ["sedan", "van", "pickup"], "color": COLOR_NAMES, "accent": COLOR_NAMES}),
    "building": (building, {"floors": _int(3, 7), "color": COLOR_NAMES, "accent": COLOR_NAMES,
                            "windows": ["none", "some", "all"], "roof": ["flat", "antenna"]}),
    "house": (house, {"wall": COLOR_NAMES, "roof": COLOR_NAMES, "chimney": [True, False], "floors": [1, 2]}),
    "tree": (tree, {"kind": ["round", "pine", "palm"], "leaf": COLOR_NAMES}),
    "animal": (animal, {"species": ["dog", "cat"], "coat": COLOR_NAMES, "collar": COLOR_NAMES, "pattern": ["plain", "spots"]}),
    "airplane": (airplane, {"kind": ["jet", "propeller"], "color": COLOR_NAMES, "accent": COLOR_NAMES}),
    "bicycle": (bicycle, {"frame": COLOR_NAMES, "basket": [True, False]}),
    "boat": (boat, {"kind": ["sailboat", "ship"], "hull": COLOR_NAMES, "sail": COLOR_NAMES}),
    "train": (train, {"wagons": [0, 1, 2], "color": COLOR_NAMES, "accent": COLOR_NAMES}),
    "person": (person, {"skin": list(SKIN), "hair_style": ["short", "long", "bun", "bald", "curly"], "hair": COLOR_NAMES,
                        "top": COLOR_NAMES, "bottom": COLOR_NAMES, "accent": COLOR_NAMES,
                        "accessory": ["none", "glasses", "hat", "backpack"], "age": ["child", "adult", "elder"],
                        "build": ["slim", "average", "broad"], "pose": ["stand", "walk", "wave"]}),
    "table_chair": (table, {"wood": COLOR_NAMES, "chair": COLOR_NAMES}),
    "device": (device, {"kind": ["phone", "browser_window", "monitor"], "screen": COLOR_NAMES}),
}
DEFAULTS = {"accent": "navy", "color": "red", "collar": "blue", "pattern": "plain", "kind": None}


def catalog_text():
    lines = []
    for name, (_, spec) in T.items():
        ps = "; ".join(f"{k}: {v[0]}..{v[-1]}" if isinstance(v[0], int) and not isinstance(v[0], bool) else
                       f"{k}: " + "|".join(map(lambda x: str(x).lower(), v)) if len(v) < 8 else f"{k}: <nombre de color>"
                       for k, v in spec.items())
        lines.append(f"- {name}: {ps}")
    lines.append("<nombre de color> = " + "|".join(COLOR_NAMES))
    return "\n".join(lines)


def validate(name, params):
    """Devuelve (params_completos, errores)."""
    errs = []
    if name not in T:
        return None, [f"plantilla `{name}` desconocida; use una de: {', '.join(T)}"]
    spec = T[name][1]
    if not isinstance(params, dict):
        return None, ["`params` debe ser un objeto"]
    out = {}
    for k, allowed in spec.items():
        v = params.get(k)
        if v is None:
            out[k] = allowed[0] if not (allowed is COLOR_NAMES) else "gray"
            continue
        if isinstance(v, str):
            v = v.strip().lower()
            # el 4B escribe "5" y "true" como texto: se coercionan al tipo del esquema (tolerancia de la capa JSON)
            if isinstance(allowed[0], bool) and v in ("true", "false"):
                v = v == "true"
            elif isinstance(allowed[0], int) and not isinstance(allowed[0], bool) and v.lstrip("-").isdigit():
                v = int(v)
        if v not in allowed:
            errs.append(f"{name}.{k}=`{v}` no es valido; permitidos: {', '.join(map(str, allowed))}")
        else:
            out[k] = v
    for k in params:
        if k not in spec:
            errs.append(f"{name}: parametro `{k}` no existe (existen: {', '.join(spec)})")
    return (out if not errs else None), errs


# ---------------------------------------------------------------- estilos
STYLE_INK, STYLE_BG, STYLE_FG = INK, "#f1faee", "#1d3557"


def _f(x):
    s = f"{x:.1f}"
    return s[:-2] if s.endswith(".0") else s


def _group(parts_svg):
    """parts_svg: lista de (gid, elemento); agrupa consecutivos con el mismo gid."""
    out, cur, buf, used = [], None, [], {}

    def uid(g):
        used[g] = used.get(g, 0) + 1
        return g if used[g] == 1 else f"{g}-{used[g]}"

    for g, el in parts_svg:
        if g != cur and buf:
            out.append(f'<g id="{uid(cur)}">' + "".join(buf) + "</g>")
            buf = []
        cur = g
        buf.append(el)
    if buf:
        out.append(f'<g id="{uid(cur)}">' + "".join(buf) + "</g>")
    return "".join(out)


def _flat_el(pt, stroke=INK, sw=2.5):
    k, a, c = pt["k"], pt["a"], pt["c"]
    st = f' stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round"'
    if k == "rect":
        return f'<rect x="{_f(a[0])}" y="{_f(a[1])}" width="{_f(a[2])}" height="{_f(a[3])}" rx="2" fill="{c}"{st}/>'
    if k == "circ":
        return f'<circle cx="{_f(a[0])}" cy="{_f(a[1])}" r="{_f(a[2])}" fill="{c}"{st}/>'
    if k == "ell":
        return f'<ellipse cx="{_f(a[0])}" cy="{_f(a[1])}" rx="{_f(a[2])}" ry="{_f(a[3])}" fill="{c}"{st}/>'
    if k == "poly":
        return f'<polygon points="{" ".join(_f(x) + "," + _f(y) for x, y in a)}" fill="{c}"{st}/>'
    if k == "cap":
        r = a[4]
        under = f'<line x1="{_f(a[0])}" y1="{_f(a[1])}" x2="{_f(a[2])}" y2="{_f(a[3])}" stroke="{stroke}" stroke-width="{_f(2 * r + 2.5)}" stroke-linecap="round"/>' if sw else ""
        return under + f'<line x1="{_f(a[0])}" y1="{_f(a[1])}" x2="{_f(a[2])}" y2="{_f(a[3])}" stroke="{c}" stroke-width="{_f(2 * r)}" stroke-linecap="round"/>'
    if k == "ring":
        return f'<circle cx="{_f(a[0])}" cy="{_f(a[1])}" r="{_f(a[2])}" fill="none" stroke="{c}" stroke-width="{_f(a[3])}"/>'
    raise ValueError(k)


def render_flat(parts):
    return _wrap(_group([(p["g"], _flat_el(p)) for p in parts]))


def render_picto(parts):
    els = []
    for p in parts:
        q = dict(p, c=STYLE_BG if p["d"] else STYLE_FG)
        e = _flat_el(q, stroke=STYLE_FG, sw=0)
        e = e.replace(' stroke="#1d3557" stroke-width="0" stroke-linejoin="round"', "")
        els.append((p["g"], e))
    return _wrap(_group(els))


def _inside(pt, x, y):
    k, a = pt["k"], pt["a"]
    if k == "rect":
        return a[0] <= x <= a[0] + a[2] and a[1] <= y <= a[1] + a[3]
    if k == "circ":
        return (x - a[0]) ** 2 + (y - a[1]) ** 2 <= a[2] ** 2
    if k == "ell":
        return ((x - a[0]) / a[2]) ** 2 + ((y - a[1]) / a[3]) ** 2 <= 1
    if k == "poly":
        n, ins = len(a), False
        for i in range(n):
            (x1, y1), (x2, y2) = a[i], a[(i + 1) % n]
            if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
                ins = not ins
        return ins
    if k == "cap":
        x1, y1, x2, y2, r = a
        r = max(r, 2.4)
        dx, dy = x2 - x1, y2 - y1
        t = 0 if dx == dy == 0 else max(0, min(1, ((x - x1) * dx + (y - y1) * dy) / (dx * dx + dy * dy)))
        return (x - (x1 + t * dx)) ** 2 + (y - (y1 + t * dy)) ** 2 <= r * r
    if k == "ring":
        d = math.hypot(x - a[0], y - a[1])
        return abs(d - a[2]) <= max(a[3], 4) / 2
    return False


def _center(pt):
    k, a = pt["k"], pt["a"]
    if k in ("rect",):
        return a[0] + a[2] / 2, a[1] + a[3] / 2
    if k in ("circ", "ell"):
        return a[0], a[1]
    if k == "poly":
        return sum(x for x, _ in a) / len(a), sum(y for _, y in a) / len(a)
    if k == "cap":
        return (a[0] + a[2]) / 2, (a[1] + a[3]) / 2
    return None


def render_pixel(parts, cell=4):
    n = 128 // cell
    grid = {}
    for pt in parts:
        for j in range(n):
            for i in range(n):
                if _inside(pt, (i + 0.5) * cell, (j + 0.5) * cell):
                    grid[(i, j)] = (pt["g"], pt["c"])
        if pt["k"] in ("circ", "cap", "ell"):  # que un rasgo pequeno no desaparezca
            c = _center(pt)
            if c and ((pt["k"] == "circ" and pt["a"][2] < 4) or pt["k"] == "cap"):
                grid[(int(c[0] // cell), int(c[1] // cell))] = (pt["g"], pt["c"])
    by = {}
    seen = []
    for pt in parts:
        if pt["g"] not in seen:
            seen.append(pt["g"])
    for (i, j), (g, c) in grid.items():
        by.setdefault(g, {}).setdefault(c, []).append((i, j))
    groups = []
    for g in seen:
        if g not in by:
            continue
        paths = []
        for c, cells in by[g].items():
            d = []
            rows = {}
            for i, j in cells:
                rows.setdefault(j, []).append(i)
            for j, xs in sorted(rows.items()):
                xs.sort()
                s = prev = xs[0]
                for x in xs[1:] + [None]:
                    if x is None or x != prev + 1:
                        d.append(f"M{s * cell} {j * cell}h{(prev - s + 1) * cell}v{cell}h-{(prev - s + 1) * cell}z")
                        if x is not None:
                            s = x
                    prev = x if x is not None else prev
            paths.append(f'<path d="{"".join(d)}" fill="{c}"/>')
        groups.append(f'<g id="{g}">' + "".join(paths) + "</g>")
    return _wrap("".join(groups))


def _wrap(body, extra=""):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128"{extra}>{body}</svg>'


def build(name, params, style):
    parts = T[name][0](params)
    return {"flat": render_flat, "pixel": render_pixel, "picto": render_picto}[style](parts)
