#!/usr/bin/env python3
"""Valida los ejemplos de cloud-mongo-schemas contra los $jsonSchema (subconjunto de Mongo).

Uso:  python3 -I check_schemas.py
Sin dependencias. Soporta: bsonType (string, int, long, double, bool, date, objectId, object, array, null,
y listas de tipos), enum, required, properties, additionalProperties, items, minimum, maximum, minLength,
maxLength, pattern, minItems, maxItems, uniqueItems, anyOf. Los valores usan Extended JSON
({"$date": ...}, {"$oid": ...}). Sale con codigo 1 si algun ejemplo valido falla o algun invalido pasa.
"""
import json, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
RFC3339 = re.compile(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?Z$")


def bson_type_ok(t, v):
    if t == "null": return v is None
    if t == "string": return isinstance(v, str)
    if t in ("int", "long"): return isinstance(v, int) and not isinstance(v, bool)
    if t in ("double", "number"): return isinstance(v, (int, float)) and not isinstance(v, bool)
    if t == "bool": return isinstance(v, bool)
    if t == "date": return isinstance(v, dict) and set(v) == {"$date"} and isinstance(v["$date"], str) and bool(RFC3339.match(v["$date"]))
    if t == "objectId": return isinstance(v, dict) and set(v) == {"$oid"} and isinstance(v["$oid"], str) and bool(re.fullmatch(r"[0-9a-f]{24}", v["$oid"]))
    if t == "object": return isinstance(v, dict) and not (set(v) in ({"$date"}, {"$oid"}))
    if t == "array": return isinstance(v, list)
    raise ValueError("bsonType no soportado: %r" % t)


def cmp_val(v):
    return v["$date"] if isinstance(v, dict) and "$date" in v else v


def validate(s, v, path, errs):
    if "anyOf" in s:
        if not any(not _sub(a, v) for a in s["anyOf"]):
            errs.append("%s: no cumple ninguna rama de anyOf" % path)
    t = s.get("bsonType")
    if t is not None:
        ts = t if isinstance(t, list) else [t]
        if not any(bson_type_ok(x, v) for x in ts):
            errs.append("%s: tipo %r no permitido (esperado %s)" % (path, type(v).__name__, ts)); return
    if "enum" in s and v not in s["enum"]:
        errs.append("%s: valor %r fuera de enum" % (path, v))
    if isinstance(v, str):
        if "minLength" in s and len(v) < s["minLength"]: errs.append("%s: demasiado corto" % path)
        if "maxLength" in s and len(v) > s["maxLength"]: errs.append("%s: demasiado largo" % path)
        if "pattern" in s and not re.search(s["pattern"], v): errs.append("%s: no cumple el patron %s" % (path, s["pattern"]))
    if isinstance(v, (int, float)) and not isinstance(v, bool):
        if "minimum" in s and v < s["minimum"]: errs.append("%s: menor que el minimo" % path)
        if "maximum" in s and v > s["maximum"]: errs.append("%s: mayor que el maximo" % path)
    if isinstance(v, list):
        if "minItems" in s and len(v) < s["minItems"]: errs.append("%s: pocos elementos" % path)
        if "maxItems" in s and len(v) > s["maxItems"]: errs.append("%s: demasiados elementos" % path)
        if s.get("uniqueItems") and len({json.dumps(x, sort_keys=True) for x in v}) != len(v): errs.append("%s: elementos repetidos" % path)
        if "items" in s:
            for i, x in enumerate(v): validate(s["items"], x, "%s[%d]" % (path, i), errs)
    if isinstance(v, dict) and (t is None or "object" in (t if isinstance(t, list) else [t])) and not (set(v) in ({"$date"}, {"$oid"})):
        for r in s.get("required", []):
            if r not in v: errs.append("%s: falta el campo requerido %r" % (path, r))
        props = s.get("properties", {})
        for k, x in v.items():
            if k in props: validate(props[k], x, "%s.%s" % (path, k), errs)
            elif s.get("additionalProperties") is False: errs.append("%s: campo no declarado %r" % (path, k))


def _sub(s, v):
    e = []; validate(s, v, "$", e); return e


def main():
    sdir, edir = os.path.join(HERE, "schemas"), os.path.join(HERE, "examples")
    names = sorted(f[:-len(".schema.json")] for f in os.listdir(sdir) if f.endswith(".schema.json"))
    fails, nv, ni = 0, 0, 0
    for n in names:
        schema = json.load(open(os.path.join(sdir, n + ".schema.json"), encoding="utf-8"))["$jsonSchema"]
        for kind in ("valid", "invalid"):
            p = os.path.join(edir, "%s.%s.json" % (n, kind))
            if not os.path.exists(p):
                print("FALTA %s" % p); fails += 1; continue
            for case in json.load(open(p, encoding="utf-8")):
                errs = _sub(schema, case["doc"])
                if kind == "valid":
                    nv += 1
                    if errs: fails += 1; print("FALLA valido  %s :: %s -> %s" % (n, case["caso"], errs[:3]))
                else:
                    ni += 1
                    if not errs: fails += 1; print("FALLA invalido aceptado %s :: %s" % (n, case["caso"]))
    idx = json.load(open(os.path.join(HERE, "indexes.json"), encoding="utf-8"))
    for n in names:
        if n not in idx["colecciones"]: fails += 1; print("FALTA indice de", n)
    for n, lst in idx["colecciones"].items():
        for i in lst:
            if "expireAfterSeconds" in i and i["keys"][0][0] != "purgar_en": fails += 1; print("TTL fuera de purgar_en en", n)
    print("%d colecciones, %d ejemplos validos, %d invalidos, %d fallos" % (len(names), nv, ni, fails))
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
