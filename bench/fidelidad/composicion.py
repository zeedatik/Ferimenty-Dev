#!/usr/bin/env python3
"""Métrica de composición sobre el PNG (contrato v12, docs/contratos/CAMBIO-12.md).

Solo biblioteca estándar. El PNG se decodifica y se localiza la «tinta»: los píxeles del color de
contorno del estilo (#1e2026), que dibujan personajes, props e iconos pero no el título, el fondo ni
el suelo. Con ella se mide, sobre el campo (bajo el título, 20 % del alto, hasta el borde inferior):

- `heroe_alto_pct`, `heroe_ancho_pct`: caja de la tinta del campo respecto del alto del campo y del ancho.
- `vacio_pct`: por cuadrante (arr. izq., arr. der., abj. izq., abj. der.), fracción de celdas de 48 px sin tinta.
- `vacio_max_pct`: el peor cuadrante.

Es una aproximación: el relleno plano de un suelo o de un fondo cuenta como vacío (no tiene contorno),
así que sobreestima el vacío frente a la métrica por cajas de Rust (`composition::analyze`).
Uso: composicion.py DIR_PNG [--json]   (lee DIR/N0X.png)
"""
import json
import os
import struct
import sys
import zlib

INK = (0x1E, 0x20, 0x26)
TOL = 14
CELL = 48
FIELD_TOP = 0.20


def decode(path):
    data = open(path, 'rb').read()
    assert data[:8] == b'\x89PNG\r\n\x1a\n'
    pos, idat, w, h, ct = 8, b'', 0, 0, 2
    while pos < len(data):
        n, typ = struct.unpack('>I4s', data[pos:pos + 8])
        body = data[pos + 8:pos + 8 + n]
        if typ == b'IHDR':
            w, h, depth, ct, _, _, il = struct.unpack('>IIBBBBB', body)
            assert depth == 8 and il == 0, 'solo PNG de 8 bits sin entrelazar'
        elif typ == b'IDAT':
            idat += body
        pos += 12 + n
    bpp = {2: 3, 6: 4}[ct]
    raw = zlib.decompress(idat)
    stride = w * bpp
    rows, prev = [], bytearray(stride)
    i = 0
    for _ in range(h):
        f = raw[i]
        cur = bytearray(raw[i + 1:i + 1 + stride])
        i += 1 + stride
        if f == 1:
            for k in range(bpp, stride):
                cur[k] = (cur[k] + cur[k - bpp]) & 255
        elif f == 2:
            for k in range(stride):
                cur[k] = (cur[k] + prev[k]) & 255
        elif f == 3:
            for k in range(stride):
                a = cur[k - bpp] if k >= bpp else 0
                cur[k] = (cur[k] + ((a + prev[k]) >> 1)) & 255
        elif f == 4:
            for k in range(stride):
                a = cur[k - bpp] if k >= bpp else 0
                b = prev[k]
                c = prev[k - bpp] if k >= bpp else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                cur[k] = (cur[k] + pr) & 255
        rows.append(cur)
        prev = cur
    return w, h, bpp, rows


def medir(path):
    w, h, bpp, rows = decode(path)
    y0 = int(FIELD_TOP * h)
    xs0 = w
    xs1 = -1
    ys0 = h
    ys1 = -1
    gw, gh = w // CELL + 1, (h - y0) // CELL + 1
    celdas = [[0] * gw for _ in range(gh)]
    for y in range(y0, h):
        r = rows[y]
        for x in range(0, w, 2):
            k = x * bpp
            if abs(r[k] - INK[0]) < TOL and abs(r[k + 1] - INK[1]) < TOL and abs(r[k + 2] - INK[2]) < TOL:
                celdas[(y - y0) // CELL][x // CELL] += 1
                if x < xs0:
                    xs0 = x
                if x > xs1:
                    xs1 = x
                if y < ys0:
                    ys0 = y
                if y > ys1:
                    ys1 = y
    campo = h - y0
    alto = max(0, ys1 - ys0) / campo if ys1 >= 0 else 0
    ancho = max(0, xs1 - xs0) / w if xs1 >= 0 else 0
    q = [[0, 0], [0, 0]]
    tot = [[0, 0], [0, 0]]
    for cy in range(gh):
        for cx in range(gw):
            qy = 0 if cy < gh / 2 else 1
            qx = 0 if cx < gw / 2 else 1
            tot[qy][qx] += 1
            if celdas[cy][cx] >= 6:
                q[qy][qx] += 1
    vac = [round(100 * (1 - q[a][b] / max(1, tot[a][b])), 1) for a in (0, 1) for b in (0, 1)]
    return {'heroe_alto_pct': round(100 * alto, 1), 'heroe_ancho_pct': round(100 * ancho, 1),
            'vacio_pct': vac, 'vacio_max_pct': max(vac)}


def main():
    d = sys.argv[1]
    res = {}
    for f in sorted(os.listdir(d)):
        if f.endswith('.png') and f.startswith('N'):
            res[f[:-4]] = medir(os.path.join(d, f))
    if '--json' in sys.argv:
        print(json.dumps(res, indent=1))
        return
    print(f"{'escena':<7}{'alto%':>7}{'ancho%':>8}{'vacío por cuadrante %':>26}{'peor':>7}")
    for k, m in res.items():
        print(f"{k:<7}{m['heroe_alto_pct']:>7}{m['heroe_ancho_pct']:>8}{str(m['vacio_pct']):>26}{m['vacio_max_pct']:>7}")
    n = len(res)
    if n:
        print(f"{'media':<7}{sum(m['heroe_alto_pct'] for m in res.values()) / n:>7.1f}"
              f"{sum(m['heroe_ancho_pct'] for m in res.values()) / n:>8.1f}{'':>26}"
              f"{sum(m['vacio_max_pct'] for m in res.values()) / n:>7.1f}")


if __name__ == '__main__':
    main()
