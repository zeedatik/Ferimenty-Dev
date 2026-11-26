#!/usr/bin/env python3
"""Genera las voces incluidas con Qwen3-TTS VoiceDesign (Apache-2.0), sin copiar voces de nadie.

Cada voz incluida es un audio de referencia de ~15 s producido por el modelo a partir de una
descripción en texto; la app lo usa como referencia de Qwen3-TTS Base. Se ejecuta UNA vez al
preparar la versión (no en el equipo del usuario) y el resultado se versiona en voces/.

Uso (con el Python del entorno de voz y los pesos de VoiceDesign ya descargados):
    python -I design_voices.py PESOS_VOICEDESIGN SALIDA_DIR [semilla ...]

Escribe SALIDA_DIR/<id>-s<semilla>.wav y un resumen JSON con métricas objetivas (duración, nivel
RMS, mayor silencio, frecuencia fundamental media) para elegir sin depender de oído.
"""

import json
import sys
import wave
from pathlib import Path

import mlx.core as mx
import numpy as np
from mlx_audio.tts.utils import load_model

TEXTO = (
    "Hola, soy tu narrador. Con esta voz voy a contar tu historia, de principio a fin, "
    "con calma y con claridad. Los pequeños hábitos de cada día construyen grandes cambios, "
    "y entenderlos paso a paso nos ayuda a avanzar con confianza."
)

VOCES = {
    "qwen-es-f": (
        "A warm, clear adult woman's voice, native Latin American Spanish with a neutral "
        "Mexican accent, calm and friendly, medium pitch, natural unhurried documentary "
        "narrator pacing."
    ),
    "qwen-es-m": (
        "A warm, clear adult man's voice, native Latin American Spanish with a neutral "
        "Mexican accent, calm and confident, medium-low pitch, natural unhurried "
        "documentary narrator pacing."
    ),
}


def f0_mean(a, sr):
    """Frecuencia fundamental media por autocorrelación en tramos con voz (aprox. objetiva)."""
    win, hop = int(0.04 * sr), int(0.02 * sr)
    vals = []
    for i in range(0, len(a) - win, hop):
        x = a[i : i + win]
        if np.sqrt(np.mean(x * x)) < 0.02:
            continue
        x = x - x.mean()
        ac = np.correlate(x, x, "full")[win - 1 :]
        lo, hi = int(sr / 400), int(sr / 70)
        k = lo + int(np.argmax(ac[lo:hi]))
        if ac[k] > 0.3 * ac[0]:
            vals.append(sr / k)
    return float(np.median(vals)) if vals else 0.0


def longest_silence(a, sr, thresh=0.01):
    quiet = np.abs(a) < thresh
    best = cur = 0
    for q in quiet:
        cur = cur + 1 if q else 0
        best = max(best, cur)
    return best / sr


def main(weights, out_dir, seeds):
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    model = load_model(weights)
    report = []
    for vid, instruct in VOCES.items():
        for seed in seeds:
            mx.random.seed(seed)
            audio = None
            for r in model.generate_voice_design(text=TEXTO, language="spanish", instruct=instruct, max_tokens=900):
                a = np.asarray(r.audio, dtype=np.float32)
                audio = a if audio is None else np.concatenate([audio, a])
            sr = model.sample_rate
            path = out / f"{vid}-s{seed}.wav"
            with wave.open(str(path), "wb") as w:
                w.setnchannels(1)
                w.setsampwidth(2)
                w.setframerate(sr)
                w.writeframes((np.clip(audio, -1, 1) * 32767).astype("<i2").tobytes())
            report.append({
                "id": vid, "seed": seed, "archivo": path.name, "segundos": round(len(audio) / sr, 2),
                "rms_dbfs": round(20 * np.log10(float(np.sqrt(np.mean(audio**2))) + 1e-9), 1),
                "mayor_silencio_s": round(longest_silence(audio, sr), 2),
                "f0_mediana_hz": round(f0_mean(audio, sr), 0),
                "caracteres_por_s": round(len(TEXTO) / (len(audio) / sr), 1),
            })
            print(json.dumps(report[-1], ensure_ascii=False), flush=True)
    (out / "resumen.json").write_text(json.dumps(report, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], [int(s) for s in sys.argv[3:]] or [1, 2, 3])
