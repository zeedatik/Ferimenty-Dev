#!/usr/bin/env python3
"""Similitud de locutor entre una muestra y el audio sintetizado con ella (coseno de embeddings).

Usa el codificador de locutor del PROPIO Qwen3-TTS (el mismo de la clonación), así que mide si el
modelo conserva la identidad que él mismo extrae, no una verificación independiente de locutor.
Se compara también con otras voces para ver cuánto discrimina (línea base). Es una métrica objetiva
imperfecta: no sustituye escuchar.

    python -I bench/voz/similitud.py MODELO DIR_CON_MUESTRAS [texto.txt]

DIR_CON_MUESTRAS contiene `<nombre>.wav` (24 kHz mono) y `texto.txt` con lo que dicen las muestras.
Compara, por muestra, el modo x-vector (sin transcripción) y el modo ICL (con transcripción).
"""

import json
import sys
import time

import mlx.core as mx
import numpy as np
from mlx_audio.tts.models.qwen3_tts import speech_tokenizer as st
from mlx_audio.tts.utils import load_model
from mlx_audio.utils import load_audio

mx.set_cache_limit(256 * 1024 * 1024)
st.Qwen3TTSSpeechTokenizerDecoder.chunked_decode.__defaults__ = (40, 25)  # igual que el sidecar
model = load_model(sys.argv[1])
carpeta = sys.argv[2]
texto_muestra = open(f"{carpeta}/texto.txt", encoding="utf-8").read().strip()
TXT = (
    "Pequeños pasos, repetidos con paciencia, construyen cambios que duran toda la vida. "
    "Hoy puedes empezar con uno solo."
)


def emb(x):
    a = load_audio(x, sample_rate=24000) if isinstance(x, str) else mx.array(x)
    v = np.array(model.extract_speaker_embedding(a)).reshape(-1)
    return v / np.linalg.norm(v)


def gen(ref, ref_text=None):
    mx.reset_peak_memory()
    t = time.time()
    out = None
    for r in model.generate(text=TXT, ref_audio=ref, ref_text=ref_text, lang_code="spanish", max_tokens=500):
        a = np.asarray(r.audio, dtype=np.float32)
        out = a if out is None else np.concatenate([out, a])
    return out, time.time() - t, mx.get_peak_memory() / 1e9


voces = {n: f"{carpeta}/{n}.wav" for n in ("paulina", "grandpa")}
voces["incluida_f"] = "tools/tts-sidecar/voices/qwen-es-f.wav"
voces["incluida_m"] = "tools/tts-sidecar/voices/qwen-es-m.wav"
E = {k: emb(v) for k, v in voces.items()}
print("coseno entre las muestras:", {f"{a}-{b}": round(float(E[a] @ E[b]), 3) for a in E for b in E if a < b}, flush=True)
for nombre in ("paulina", "grandpa"):
    for modo in ("xvector", "icl"):
        out, t, pico = gen(voces[nombre], texto_muestra if modo == "icl" else None)
        sims = {k: round(float(emb(out.astype(np.float32)) @ E[k]), 3) for k in E}
        dur = len(out) / 24000
        print(json.dumps({
            "muestra": nombre, "modo": modo, "audio_s": round(dur, 1), "tiempo_s": round(t, 1),
            "s_calculo_por_s_audio": round(t / dur, 2), "pico_mlx_gb": round(pico, 2),
            "coseno_con_su_muestra": sims[nombre],
            "coseno_con_otras": {k: v for k, v in sims.items() if k != nombre},
        }, ensure_ascii=False), flush=True)
