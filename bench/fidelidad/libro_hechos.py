#!/usr/bin/env python3
"""FI.1.3 y F0.2: libro de hechos y métricas de spec, sin LLM ni imagen.

Extrae de la narración de cada plano, de forma determinista, sus hechos visuales (sujetos, objetos,
atributos de color, cantidad y tamaño, lugar y negaciones) y mide cuántos sobreviven en cada etapa:
concepto del segmentador -> dirección -> spec. La etapa «imagen» la mide el agente B sobre el PNG.

Lee los proyectos JSON que guardan los e2e (`pruebas/ideas-a-imagen/run-*/<caso>-<esfuerzo>.json`)
y escribe (1) un `MetricsReport` (bench/fidelidad/metrics-report.schema.json) y (2) un libro de
hechos con el detalle por hecho y el histograma de la etapa donde muere cada dato.

LÍMITES (se repiten en la salida): la extracción es léxica y heurística (determinantes + sustantivo,
lista de colores, números y tamaños, «sin X»/«no usa X»); la coincidencia es por raíz con las tildes
y los plurales plegados. No entiende gramática, sinónimos ni traducciones (un concepto en inglés
solo coincide por cognados). Mide si el dato está, no si está bien dibujado. La acción (verbo) no se
mide todavía.

Uso: python3 -I bench/fidelidad/libro_hechos.py PROYECTO.json [...] --out DIR [--case-set X --model M --run N]
"""
import argparse
import json
import re
import statistics
import sys
import unicodedata
from pathlib import Path

EXTRACTOR_VERSION = "libro_hechos@2"
STAGES = ("concept", "direction", "spec")
DETERMINERS = {"el", "la", "los", "las", "un", "una", "unos", "unas", "su", "sus", "este", "esta", "estos", "estas",
               "ese", "esa", "aquel", "aquella"}
NUMBERS = {"dos": 2, "tres": 3, "cuatro": 4, "cinco": 5, "seis": 6, "siete": 7, "ocho": 8, "nueve": 9, "diez": 10,
           "once": 11, "doce": 12}
PRENOMINAL = {"gran", "pequeno", "pequena", "pequenos", "pequenas", "enorme", "enormes", "viejo", "vieja", "nuevo",
              "nueva", "mismo", "misma", "primer", "primera", "ultimo", "ultima", "solo", "sola", "mucha", "muchos",
              "muchas", "pocos", "otro", "otra", "otros", "otras", "cada", "ambos", "ambas", "todo", "toda", "todos",
              "todas", "pocas", "poco"}
COLORS = {"rojo", "roja", "rojos", "rojas", "azul", "azules", "verde", "verdes", "amarillo", "amarilla", "amarillos",
          "amarillas", "rosa", "rosado", "rosada", "rosados", "rosadas", "dorado", "dorada", "dorados", "doradas",
          "blanco", "blanca", "blancos", "blancas", "negro", "negra", "negros", "negras", "gris", "grises", "morado",
          "morada", "naranja", "marron", "celeste", "plateado", "plateada", "violeta", "turquesa", "anaranjado"}
SIZES = {"grande", "grandes", "pequeno", "pequena", "pequenos", "pequenas", "enorme", "enormes", "gigante", "gigantes",
         "diminuto", "diminuta", "minusculo", "minuscula"}
LOCATIVES = ("junto a", "dentro de", "frente a", "a traves de", "en medio de", "sobre", "bajo", "entre", "en")
NON_PLACES = {"manana", "tarde", "noche", "momento", "vez", "instante", "medio", "cambio", "silencio", "voz", "cara",
              "mano", "manos", "cuenta", "serio", "serie", "total", "general", "realidad", "fin", "base", "todo",
              "parte", "forma", "modo", "caso", "lugar", "segundo", "minuto", "hora", "dia", "ano", "mes"}
NEGATION_VERBS = ("usa", "usan", "uso", "lleva", "llevan", "tiene", "tienen", "hay", "necesita", "necesitan", "quiere",
                  "puede", "pone", "ponen", "trae", "traen", "toca", "tocan", "abre", "abren", "come", "beben", "bebe")
NOT_FACTS = {"historia", "explicacion", "conversacion", "despues", "antes", "finalmente", "entonces", "escena", "necesito", "ella", "ellos", "ellas", "nosotros", "tambien", "mientras", "asi", "por", "cada", "sigue", "ahora", "entonces", "luego", "hacia", "aqui", "alli", "cuyo", "mas", "nada", "ningun", "ninguna", "ninguno", "mucho", "poco", "se", "lo", "le", "que", "como", "si",
             "ya", "mas", "tambien", "solo", "cuando", "donde", "porque", "pero", "y", "o", "no", "ni"}
SENTENCE = re.compile(r"[.!?;¿¡\n]+|—|: ")


def fold(text):
    text = unicodedata.normalize("NFD", text.lower())
    return "".join(c for c in text if unicodedata.category(c) != "Mn").replace("ñ", "n")


def words(text):
    return re.findall(r"[a-z0-9ñ]+", fold(text))


def stem(word):
    word = fold(word)
    if len(word) > 4 and word.endswith("es"):
        word = word[:-2]
    elif len(word) > 3 and word.endswith("s"):
        word = word[:-1]
    if len(word) > 3 and word[-1] in "aoe":
        word = word[:-1]
    return word


def same_stem(a, b):
    return a == b or (min(len(a), len(b)) >= 5 and (a.startswith(b) or b.startswith(a)))


def stems_of(text):
    return {stem(w) for w in words(text) if len(w) >= 3}


def covers(fact_stem, blob_stems):
    return any(same_stem(fact_stem, s) for s in blob_stems)


def sentences(text):
    return [s.strip() for s in SENTENCE.split(text) if s.strip()]


def noun_phrases(tokens):
    """[(índice del sustantivo, cantidad|None)] por determinante o número + sustantivo."""
    found = []
    i = 0
    while i < len(tokens):
        token = tokens[i]
        count = NUMBERS.get(token) or (int(token) if token.isdigit() and int(token) > 1 else None)
        if token in DETERMINERS or count:
            j = i + 1
            while j < len(tokens) and (tokens[j] in PRENOMINAL or tokens[j] in DETERMINERS):
                j += 1
            if j < len(tokens) and not re.fullmatch(r"[a-z]{3,}(ar|ir)", tokens[j]) and tokens[j] not in NOT_FACTS and tokens[j] not in COLORS and tokens[j] not in SIZES \
                    and len(tokens[j]) >= 3 and tokens[j] not in NUMBERS:
                found.append((j, count))
                i = j
        i += 1
    return found


def extract(narration):
    """Hechos visuales de una narración: dict con subjects, objects, attributes, place, absent."""
    sheet = {"subjects": [], "objects": [], "attributes": [], "place": None, "absent": []}
    seen = set()

    def add(kind, noun):
        key = stem(noun)
        if key not in seen and noun not in NOT_FACTS:
            seen.add(key)
            sheet[kind].append(noun)

    for sentence in sentences(narration):
        tokens = words(sentence)
        raw = re.findall(r"[A-Za-zÁÉÍÓÚÑáéíóúñ0-9]+", sentence)
        phrases = noun_phrases(tokens)
        head = {j for j, _ in phrases}
        for n, (j, count) in enumerate(phrases):
            add("subjects" if n == 0 and (not raw or raw[0][0].isupper() or tokens[0] in DETERMINERS | set(NUMBERS))
                and j <= 4 else "objects", tokens[j])
            if count:
                sheet["attributes"].append({"of": tokens[j], "kind": "count", "value": str(count)})
        # Nombre propio al inicio de la oración («Clara se detiene»).
        if raw and raw[0][0].isupper() and tokens and tokens[0] not in DETERMINERS | NOT_FACTS and \
                tokens[0] not in NUMBERS and tokens[0] not in {"no", "sin", "en", "con", "cuando", "mientras", "si"} \
                and not any(i == 0 for i in head) and len(tokens) > 1 and len(tokens[0]) >= 3 \
                and not any(tokens[0] in fold(p) for p in (" ".join(LOCATIVES),)):
            add("subjects", tokens[0])
        # Nombres propios dentro de la oración («... y Clara no se mueve»).
        for i, word in enumerate(raw[1:], 1):
            if word[0].isupper() and len(word) >= 3 and fold(word) not in NOT_FACTS | DETERMINERS and i < len(tokens):
                add("subjects", fold(word))
        for i, token in enumerate(tokens):
            kind = "color" if token in COLORS else "size" if token in SIZES else None
            if not kind:
                continue
            target = next((tokens[j] for j in range(i - 1, max(i - 4, -1), -1) if j in head), None) or \
                next((tokens[j] for j in range(i + 1, min(i + 3, len(tokens))) if j in head), None)
            if target:
                sheet["attributes"].append({"of": target, "kind": kind, "value": token})
        normalized = " ".join(tokens)
        if sheet["place"] is None:
            for prep in LOCATIVES:
                m = re.search(rf"\b{prep} (?:{'|'.join(DETERMINERS - {'su', 'sus'})}) (?:(?:{'|'.join(PRENOMINAL)}) )?([a-z0-9]{{3,}})",
                              normalized)
                if m and m.group(1) not in NON_PLACES and m.group(1) not in NOT_FACTS:
                    sheet["place"] = m.group(1)
                    break
        det = "|".join(DETERMINERS)
        for pattern in (rf"\bsin (?:(?:{det}) )?([a-z]{{3,}})",
                        rf"\bno (?:se )?(?:{'|'.join(NEGATION_VERBS)}) (?:(?:{det}) )?([a-z]{{3,}})",
                        rf"\bni (?:(?:{det}) )?([a-z]{{3,}})"):
            for m in re.finditer(pattern, normalized):
                if m.group(1) not in NOT_FACTS and m.group(1) not in PRENOMINAL \
                        and not re.fullmatch(r"[a-z]{3,}(ar|er|ir)", m.group(1)):
                    add_absent = m.group(1)
                    if add_absent not in sheet["absent"]:
                        sheet["absent"].append(add_absent)
    # Lo negado no es sujeto ni objeto.
    gone = {stem(a) for a in sheet["absent"]}
    sheet["subjects"] = [s for s in sheet["subjects"] if stem(s) not in gone]
    sheet["objects"] = [o for o in sheet["objects"] if stem(o) not in gone]
    return sheet


def facts_list(sheet):
    out = [("subject", s) for s in sheet["subjects"]] + [("object", o) for o in sheet["objects"]]
    out += [("attribute", a["value"] if a["kind"] != "count" else a["of"], a) for a in sheet["attributes"]]
    if sheet["place"]:
        out.append(("place", sheet["place"]))
    return [f if len(f) == 3 else (f[0], f[1], None) for f in out]


# --------------------------------------------------------------------------- evidencia por etapa
def direction_blob(direction):
    if not direction:
        return ""
    va = direction.get("visual_action") or {}
    parts = [direction.get(k) or "" for k in ("action", "focal_point", "composition", "title", "emphasis", "mood", "data_point")]
    parts += [c.get("who", "") + " " + (c.get("role") or "") for c in direction.get("cast", [])]
    parts += direction.get("props", [])
    parts += [va.get(k) or "" for k in ("subject", "verb", "metaphor", "place", "moment")]
    parts += va.get("must_show", [])
    return " ".join(parts)


def aliases(project, symbol_id):
    """Palabras que identifican a un símbolo del reparto: su id, el nombre del personaje y su ancla."""
    out = {stem(symbol_id)}
    for c in project.get("personajes") or []:
        if c.get("symbol_id") == symbol_id or fold(c.get("symbol_id", "")) == fold(symbol_id):
            out |= stems_of(" ".join(str(c.get(k, "")) for k in ("nombre", "name", "symbol_id")))
    return out


def present_ids(spec):
    """Ids que la spec FINAL todavía dibuja: reparto, props, atuendos, poses y fondo ambiental.

    `visual_action.resolved` es lo que se pidió; si la guardia del sujeto retiró un icono, ya no está en
    `props` y deja de contar como dibujado aunque siga resuelto.
    """
    ids = {p.get("id") for p in spec.get("props") or []}
    for member in spec.get("cast") or []:
        ids |= {member.get("id"), member.get("outfit"), member.get("pose")}
    ids.add((spec.get("bg") or {}).get("scene"))
    ids.discard(None)
    return ids


def placeholder_of(scene):
    """El marcador honesto de la spec final, o None."""
    resolution = (scene.get("spec") or {}).get("resolution") or {}
    if resolution.get("resolved_by") == "placeholder":
        return resolution.get("placeholder") or {"subject": "", "reason": ""}
    return None


def spec_evidence(project, scene):
    """(dibujado, nombrado en texto, sustituido, iconos) de una escena.

    «Dibujado» son los elementos con id resuelto y el reparto; «nombrado» es el texto que se ve (título,
    chip, rótulos). «Sustituido» es un elemento del catálogo que no corresponde a lo pedido.
    """
    spec = scene.get("spec") or {}
    direction = scene.get("direction") or {}
    va = direction.get("visual_action") or {}
    shown, substituted, icons = set(), set(), []
    still_there = present_ids(spec)
    for r in va.get("resolved", []):
        if not r.get("id") or r["id"] not in still_there:
            continue
        text_stems = stems_of(r.get("text", ""))
        if r.get("kind") == "cast":
            if text_stems & aliases(project, r["id"]) or any(covers(s, aliases(project, r["id"])) for s in text_stems):
                shown |= text_stems
            else:
                substituted |= text_stems
        else:
            shown |= text_stems
            if str(r["id"]).startswith("ic-") or r.get("via") == "library":
                icons.append(text_stems)
    named = stems_of((spec.get("title") or {}).get("text", "")) | stems_of(spec.get("chip") or "")
    named |= stems_of(" ".join(p.get("label", "") for p in spec.get("panels") or []))
    for member in spec.get("cast") or []:
        shown |= aliases(project, member.get("id", ""))
    return shown, named, substituted, icons


def warnings_of(scene):
    return [w.get("code") for w in (scene.get("informe") or {}).get("warnings", [])]


def measure_beat(project, beat):
    scene = beat.get("escena")
    sheet = extract(beat["texto_narracion"])
    facts = facts_list(sheet)
    out = {"beat": beat["id"], "facts": [], "sheet": sheet, "has_scene": bool(scene)}
    if not scene:
        return out
    concept = stems_of(beat.get("concepto", ""))
    direction = stems_of(direction_blob(scene.get("direction")))
    depicted, named, substituted, icons = spec_evidence(project, scene)
    shown = depicted | named
    for kind, word, attribute in facts:
        key = stem(word)
        in_spec = covers(key, shown)
        if kind == "attribute" and attribute and attribute["kind"] != "count":
            # El atributo sobrevive si el valor viaja junto a su objeto en esa etapa.
            in_spec = in_spec and covers(stem(attribute["of"]), shown)
        out["facts"].append({
            "kind": kind, "word": word, "attribute": attribute,
            "concept": covers(key, concept), "direction": covers(key, direction), "spec": in_spec,
            "substituted": covers(key, substituted) and not in_spec,
        })
    narration_stems = stems_of(beat["texto_narracion"])
    out["irrelevant_icons"] = sum(not any(covers(s, narration_stems) for s in icon) for icon in icons)
    out["icons"] = len(icons)
    # Violación = lo negado está DIBUJADO en la spec final. Que el director lo pidiera y la guardia lo
    # retirara no cuenta como violación (queda en `negation_requested` del libro, para diagnóstico).
    va = (scene.get("direction") or {}).get("visual_action") or {}
    requested = stems_of(" ".join(va.get("must_show", []) + (scene.get("direction") or {}).get("props", [])))
    out["negation_violations"] = [a for a in sheet["absent"] if covers(stem(a), depicted)]
    out["negation_requested"] = [a for a in sheet["absent"] if covers(stem(a), requested)]
    return out


def lost_at(fact):
    last = "ninguna_etapa"
    for stage in STAGES:
        if fact[stage]:
            last = stage
    return last


def shot_metrics(project, beat, measured):
    scene = beat.get("escena") or {}
    spec = scene.get("spec") or {}
    direction = scene.get("direction") or {}
    codes = warnings_of(scene)
    metrics = {}
    if not scene:
        return metrics
    facts = measured["facts"]
    if facts:
        metrics["fact_survival"] = {s: round(sum(f[s] for f in facts) / len(facts), 3) for s in STAGES}
    subject = (direction.get("visual_action") or {}).get("subject")
    if subject:
        depicted = spec_evidence(project, scene)[0]
        metrics["subject_present"] = covers(stem(words(subject)[-1] if words(subject) else subject), depicted)
    metrics["gap"] = "catalog_gap" in codes
    metrics["drawing_unavailable"] = "local_drawing_unavailable" in codes
    marker = placeholder_of(scene)
    # El marcador honesto es contenido: un cuadro con marcador no está vacío.
    metrics["empty_frame"] = not (spec.get("cast") or spec.get("props") or spec.get("fragment") or spec.get("panels")
                                  or spec.get("figures") or marker)
    if marker is not None:
        metrics["subject_present"] = False
    # `fallback_honest` solo se informa cuando el sujeto no está dibujado: ¿se dijo con un marcador?
    if metrics.get("subject_present") is False:
        metrics["fallback_honest"] = marker is not None
    if measured["icons"]:
        metrics["irrelevant_icon_rate"] = round(measured["irrelevant_icons"] / measured["icons"], 3)
    else:
        metrics["irrelevant_icon_rate"] = 0.0
    metrics["negation_violations"] = len(measured["negation_violations"])
    attrs = [f for f in facts if f["kind"] == "attribute"]
    if attrs:
        metrics["attribute_match"] = round(sum(f["spec"] for f in attrs) / len(attrs), 3)
    place = [f for f in facts if f["kind"] == "place"]
    if place:
        metrics["place_fidelity"] = float(place[0]["spec"])
    metrics["first_try_valid"] = bool(scene.get("origen") == "llm" and scene.get("intentos") == 1
                                      and scene.get("estado") != "respaldo")
    return metrics


def mean(values):
    values = [v for v in values if v is not None]
    return round(statistics.mean(values), 3) if values else None


def totals_of(shots):
    rows = list(shots.values())
    totals = {}
    holes = [float(r["fallback_honest"]) for r in rows if "fallback_honest" in r]
    if holes:
        totals["fallback_honest"] = mean(holes)
    for key in ("subject_present", "first_try_valid"):
        values = [float(r[key]) for r in rows if key in r]
        if values:
            totals[key] = mean(values)
    for src, dst in (("empty_frame", "empty_frame_rate"), ("gap", "gap_rate"),
                     ("drawing_unavailable", "drawing_unavailable_rate")):
        values = [float(r[src]) for r in rows if src in r]
        if values:
            totals[dst] = mean(values)
    for key in ("irrelevant_icon_rate", "attribute_match", "place_fidelity"):
        values = [r[key] for r in rows if key in r]
        if values:
            totals[key] = mean(values)
    survival = {s: mean([r["fact_survival"][s] for r in rows if "fact_survival" in r]) for s in STAGES}
    if all(v is not None for v in survival.values()):
        totals["fact_survival"] = survival
    totals["negation_violations"] = sum(r.get("negation_violations", 0) for r in rows)
    return totals


def idea_in_script(project):
    """Hechos de la idea inicial que ya no aparecen en ninguna narración del guion (etapa idea -> guion)."""
    facts = facts_list(extract(project.get("prompt_inicial", "")))
    narration = stems_of(" ".join(b["texto_narracion"] for b in project["beats"]))
    lost = [f[1] for f in facts if not covers(stem(f[1]), narration)]
    return {"hechos": len(facts), "perdidos": lost,
            "supervivencia": round(1 - len(lost) / len(facts), 3) if facts else None}


def build(projects, case_set, model, run):
    ideas = {}
    shots, book, histogram = {}, [], {"ninguna_etapa": 0, **{s: 0 for s in STAGES}}
    stems = [Path(p).stem for p in projects]
    for path in projects:
        project = json.loads(Path(path).read_text(encoding="utf-8"))
        # Dos proyectos con el mismo nombre de archivo (p. ej. `proyecto.json` en carpetas distintas)
        # no deben pisarse: se antepone la carpeta solo cuando hay colisión.
        label = Path(path).stem if stems.count(Path(path).stem) == 1 else f"{Path(path).parent.name}/{Path(path).stem}"
        ideas[label] = idea_in_script(project)
        for beat in project["beats"]:
            measured = measure_beat(project, beat)
            if not measured["has_scene"]:
                continue
            metrics = shot_metrics(project, beat, measured)
            shots[f"{label}/{beat['id']}"] = metrics
            for fact in measured["facts"]:
                histogram[lost_at(fact)] += 1
            book.append({"case": label, "beat": beat["id"], "narration": beat["texto_narracion"],
                         "concept": beat.get("concepto"), "sheet": measured["sheet"], "facts": measured["facts"],
                         "negation_violations": measured["negation_violations"],
                         "negation_requested": measured["negation_requested"]})
    report = {"metrics_version": 1, "run": {"case_set": case_set, "model": model, "run": run, "flags": [f"extractor={EXTRACTOR_VERSION}"]},
              "shots": shots, "totals": totals_of(shots)}
    return report, {"limites": __doc__.split("LÍMITES")[1].split("Uso:")[0].strip(),
                    "donde_muere_cada_hecho": histogram, "idea_en_guion": ideas, "planos": book}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("projects", nargs="+", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--case-set", default="sin-nombre")
    parser.add_argument("--model", default="desconocido")
    parser.add_argument("--run", type=int, default=1)
    args = parser.parse_args(argv)
    report, book = build(args.projects, args.case_set, args.model, args.run)
    args.out.mkdir(parents=True, exist_ok=True)
    (args.out / "metricas.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (args.out / "libro-hechos.json").write_text(json.dumps(book, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    h = book["donde_muere_cada_hecho"]
    total = sum(h.values()) or 1
    print(f"{len(report['shots'])} planos, {total} hechos. Última etapa donde el hecho aún se ve (ninguna_etapa = no aparece en concepto, dirección ni spec):")
    for stage in ("ninguna_etapa", *STAGES):
        print(f"  {stage:<10}{h[stage]:>5}  {100 * h[stage] / total:>3.0f} %")
    survival = [i["supervivencia"] for i in book["idea_en_guion"].values() if i["supervivencia"] is not None]
    if survival:
        print(f"idea -> guion: {100 * statistics.mean(survival):.0f} % de los hechos de la idea siguen en alguna narración")
    print("totales:", json.dumps(report["totals"], ensure_ascii=False))


if __name__ == "__main__":
    sys.exit(main())
