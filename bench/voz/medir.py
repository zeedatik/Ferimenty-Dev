#!/usr/bin/env python3
"""Mide el sidecar de voz real (Qwen3-TTS MLX) como lo arranca la app: tiempo por segundo de audio,
memoria máxima del proceso (rusage de `/usr/bin/time -l`) y métricas objetivas del audio.

    python3 -I bench/voz/medir.py --python VENV/bin/python --model-dir MODELO --voices-dir DIR \
        --out SALIDA_DIR [--voice qwen-es-f] [--text-file TEXTO] [--repeat 1]

No se puede escuchar el audio: se reportan duración, nivel RMS, mayor silencio interno, sílabas
por segundo aproximadas (caracteres/s) y la frecuencia fundamental mediana. La salida es JSON.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import time
import urllib.request
import wave
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SIDECAR = ROOT / "tools" / "tts-sidecar" / "qwen_server.py"
BUILTIN = ROOT / "tools" / "tts-sidecar" / "voices"

TEXTO = (
    "En 2026, el 7% de las personas empezó un hábito nuevo. Según el Dr. Pérez, la clave no es la "
    "fuerza de voluntad, sino el entorno. Si dejas la ropa de deporte lista, el primer paso cuesta "
    "menos. Después de 21 días, tu cerebro ya espera esa rutina. Y cuando falles un día, no pasa "
    "nada: lo importante es volver al siguiente. Pequeños pasos, repetidos con paciencia, "
    "construyen cambios que duran toda la vida."
)


def post(port, voice, text, language="es", timeout=600):
    body = json.dumps({"text": text, "language": language, "voice": {"kind": "builtin", "id": voice}}).encode()
    req = urllib.request.Request(f"http://127.0.0.1:{port}/synthesize", data=body, headers={"Content-Type": "application/json"})
    t = time.time()
    with urllib.request.urlopen(req, timeout=timeout) as r:
        data = r.read()
    return data, time.time() - t


def wav_samples(path):
    import array
    with wave.open(str(path)) as w:
        sr, n = w.getframerate(), w.getnframes()
        a = array.array("h")
        a.frombytes(w.readframes(n))
    return [x / 32768.0 for x in a], sr


def metrics(path, texto):
    import math
    a, sr = wav_samples(path)
    dur = len(a) / sr
    rms = math.sqrt(sum(x * x for x in a) / len(a)) if a else 0
    quiet, best, cur, longest_inner = 0, 0, 0, 0
    # Mayor silencio INTERNO (sin contar el recorte inicial y final del audio).
    lead = next((i for i, x in enumerate(a) if abs(x) > 0.01), 0)
    tail = len(a) - next((i for i, x in enumerate(reversed(a)) if abs(x) > 0.01), 0)
    for x in a[lead:tail]:
        cur = cur + 1 if abs(x) < 0.01 else 0
        best = max(best, cur)
    # f0 mediana por autocorrelación en tramos sonoros (aprox.).
    win, hop = int(0.04 * sr), int(0.04 * sr)
    f0 = []
    for i in range(0, len(a) - win, hop):
        x = a[i:i + win]
        if math.sqrt(sum(v * v for v in x) / win) < 0.02:
            continue
        m = sum(x) / win
        x = [v - m for v in x]
        lo, hi = int(sr / 400), int(sr / 70)
        r0 = sum(v * v for v in x)
        bestk, bestv = 0, 0
        for k in range(lo, hi, 2):
            v = sum(x[j] * x[j + k] for j in range(0, win - k, 2))
            if v > bestv:
                bestk, bestv = k, v
        if bestk and bestv > 0.15 * r0:
            f0.append(sr / bestk)
    f0.sort()
    return {
        "segundos": round(dur, 2),
        "frecuencia_muestreo": sr,
        "rms_dbfs": round(20 * math.log10(rms + 1e-9), 1),
        "mayor_silencio_interno_s": round(best / sr, 2),
        "inicio_silencio_s": round(lead / sr, 2),
        "fin_silencio_s": round((len(a) - tail) / sr, 2),
        "caracteres_por_s": round(len(texto) / dur, 1),
        "f0_mediana_hz": round(f0[len(f0) // 2], 0) if f0 else 0,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--python", required=True)
    ap.add_argument("--model-dir", required=True)
    ap.add_argument("--voices-dir", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--voice", default="qwen-es-f")
    ap.add_argument("--text-file")
    ap.add_argument("--repeat", type=int, default=1)
    a = ap.parse_args()
    texto = Path(a.text_file).read_text("utf-8") if a.text_file else TEXTO
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    timelog = out / "time.txt"
    # Normalización como la hace la app (Rust); aquí se envía el texto ya expandido a mano.
    cmd = ["/usr/bin/time", "-l", a.python, "-I", str(SIDECAR), "--port", "0", "--model-dir", a.model_dir,
           "--builtin-dir", str(BUILTIN), "--voices-dir", a.voices_dir, "--idle-seconds", "8",
           "--parent-pid", "0"]  # `time` es el padre: sin vigilancia del padre
    with open(timelog, "w") as tl:
        p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=tl, text=True)
        port = None
        for line in p.stdout:
            m = re.match(r"FERIMENTY_TTS_READY (\d+)", line)
            if m:
                port = int(m.group(1))
                break
        assert port, "el servicio no arrancó"
        runs = []
        for i in range(a.repeat):
            data, secs = post(port, a.voice, texto)
            wav = out / f"{a.voice}-{i + 1}.wav"
            wav.write_bytes(data)
            m = metrics(wav, texto)
            m["tiempo_pared_s"] = round(secs, 1)
            m["factor_tiempo_real"] = round(secs / m["segundos"], 2)  # s de cálculo por s de audio
            runs.append(m)
            print(json.dumps(m, ensure_ascii=False), flush=True)
        p.wait(timeout=60)  # el servicio sale solo por inactividad: así `time` informa de la memoria
    rus = timelog.read_text()
    def pick(label):
        m = re.search(r"(\d+)\s+" + label, rus)
        return int(m.group(1)) if m else None
    print(json.dumps({
        "voz": a.voice, "texto_caracteres": len(texto), "ejecuciones": runs,
        "rss_maximo_mb": round((pick("maximum resident set size") or 0) / 1e6),
        "memoria_pico_mb": round((pick("peak memory footprint") or 0) / 1e6),
    }, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
