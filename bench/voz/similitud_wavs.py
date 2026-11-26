#!/usr/bin/env python3
"""Coseno de embeddings de locutor (codificador del propio Qwen3-TTS) entre una muestra y otros WAV.

    python -I bench/voz/similitud_wavs.py MODELO MUESTRA.wav SALIDA1.wav [SALIDA2.wav ...]
"""
import sys

import mlx.core as mx
import numpy as np
from mlx_audio.tts.utils import load_model
from mlx_audio.utils import load_audio

model = load_model(sys.argv[1])


def emb(path):
    v = np.array(model.extract_speaker_embedding(load_audio(path, sample_rate=24000))).reshape(-1)
    return v / np.linalg.norm(v)


ref = emb(sys.argv[2])
for p in sys.argv[3:]:
    print(f"{p.rsplit('/', 1)[-1]}: coseno con la muestra = {float(ref @ emb(p)):.3f}")
