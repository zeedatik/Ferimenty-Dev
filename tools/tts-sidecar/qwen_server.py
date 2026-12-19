#!/usr/bin/env python3
"""Sidecar de voz con Qwen3-TTS (MLX, Apple Silicon). Contrato: README.md (aditivo, v14).

Lo arranca y lo detiene la app (`ferimenty-adapter-tts-http`), con el Python aislado del
entorno que gestiona la app. No descarga nada: los pesos ya están en --model-dir (verificados por
hash por la app) y se fuerza el modo sin conexión. Solo escucha en 127.0.0.1.

Voces:
  - incluidas: --builtin-dir/catalog.json con una referencia de audio y su texto por voz
    (generadas con Qwen3-TTS VoiceDesign; ver tools/tts-sidecar/voices/LEEME.md);
  - propias: --voices-dir/<id>/sample.wav + meta.json (las escribe la app tras el consentimiento).

Seguridad: Host solo loopback; cuerpo JSON de hasta 64 KiB; ids de voz con lista blanca de
caracteres; las rutas `sample` solo valen dentro de --voices-dir; sin shell ni red.
"""

import argparse
import json
import os
import re
import sys
import threading
import time
import wave
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

os.environ.setdefault("HF_HUB_OFFLINE", "1")
os.environ.setdefault("TRANSFORMERS_OFFLINE", "1")
os.environ.setdefault("HF_HUB_DISABLE_TELEMETRY", "1")

MAX_BODY = 64 * 1024
MAX_TEXT_CHARS = 6000
MAX_SEGMENT_CHARS = 260
SAMPLE_RATE = 24000
ID_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,39}$")
LANGS = {"es": "spanish", "en": "english", "pt": "portuguese", "fr": "french", "de": "german", "it": "italian"}
# Pausas (s): tras una frase, tras una coma larga y al final de la locución (separa los beats).
PAUSE_SENTENCE = 0.30
PAUSE_TAIL = 0.28
TARGET_RMS = 0.10  # ~ -20 dBFS


class State:
    model = None
    lock = threading.Lock()  # una síntesis a la vez: el modelo no es reentrante
    last_activity = time.time()
    busy = 0  # peticiones en curso: mientras haya alguna no se considera inactivo
    args = None
    builtin = {}
    model_label = ""
    model_version = ""


def log(msg):
    print(f"[qwen-sidecar] {msg}", file=sys.stderr, flush=True)


def load_builtin(builtin_dir):
    out = {}
    cat = Path(builtin_dir) / "catalog.json"
    if not cat.is_file():
        return out
    for v in json.loads(cat.read_text("utf-8")):
        if not ID_RE.match(v["id"]):
            continue
        wav = (Path(builtin_dir) / v["ref_wav"]).resolve()
        if not wav.is_relative_to(Path(builtin_dir).resolve()) or not wav.is_file():
            continue
        out[v["id"]] = {**v, "wav": str(wav), "tipo": "builtin"}
    return out


def cloned_voices(voices_dir):
    out = {}
    root = Path(voices_dir)
    if not root.is_dir():
        return out
    for d in sorted(root.iterdir()):
        meta, wav = d / "meta.json", d / "sample.wav"
        if not (ID_RE.match(d.name) and meta.is_file() and wav.is_file()):
            continue
        try:
            m = json.loads(meta.read_text("utf-8"))
        except (OSError, ValueError):
            continue
        out[d.name] = {
            "id": d.name,
            "nombre": str(m.get("nombre", d.name))[:80],
            "idioma": str(m.get("idioma", "es")),
            "ref_text": m.get("ref_text") or None,
            "wav": str(wav),
            "tipo": "sample",
        }
    return out


def all_voices():
    voices = dict(State.builtin)
    voices.update(cloned_voices(State.args.voices_dir))
    return voices


def use_icl():
    """ICL (referencia + transcripción) clona algo mejor pero pesa ~2 GB más y tarda el doble:
    solo con RAM de sobra. Sin él, el modelo usa el embedding de locutor de la muestra."""
    mode = State.args.icl
    if mode != "auto":
        return mode == "on"
    try:
        ram = os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES")
    except (ValueError, OSError, AttributeError):
        return False
    return ram >= 15 * 1024**3


def ensure_model():
    if State.model is None:
        import mlx.core as mx
        from mlx_audio.tts.utils import load_model

        # MLX guarda en caché los búferes liberados: en una Mac de 8 GB eso dispara la memoria.
        mx.set_cache_limit(int(State.args.cache_mb) * 1024 * 1024)
        # El decodificador de audio domina el pico de memoria: decodificar en trozos de 40
        # fotogramas (3,2 s) con 25 de contexto lo baja ~1,5 GB sin cambiar el resultado.
        from mlx_audio.tts.models.qwen3_tts import speech_tokenizer as st

        st.Qwen3TTSSpeechTokenizerDecoder.chunked_decode.__defaults__ = (40, 25)
        t = time.time()
        State.model = load_model(State.args.model_dir)
        log(f"modelo cargado en {time.time() - t:.1f} s")
    return State.model


def split_text(text):
    """Frases cortas: el motor neuronal mantiene mejor el ritmo y no divaga en textos largos."""
    text = " ".join(text.split())
    parts = re.split(r"(?<!a\.m\.)(?<!p\.m\.)(?<=[.!?…;:])\s+", text, flags=re.IGNORECASE)
    out = []
    for p in parts:
        p = p.strip()
        while len(p) > MAX_SEGMENT_CHARS:
            cut = max(p.rfind(", ", 0, MAX_SEGMENT_CHARS), p.rfind(" ", 0, MAX_SEGMENT_CHARS))
            cut = cut if cut > 40 else MAX_SEGMENT_CHARS
            out.append(p[:cut].strip(" ,"))
            p = p[cut:].strip(" ,")
        if p:
            out.append(p)
    return out


def trim_silence(np, a, thresh=0.004, keep=int(0.04 * SAMPLE_RATE)):
    idx = np.nonzero(np.abs(a) > thresh)[0]
    if idx.size == 0:
        return a
    return a[max(0, idx[0] - keep): min(a.size, idx[-1] + keep)]


def synthesize(text, language, voice):
    import mlx.core as mx
    import numpy as np

    model = ensure_model()
    lang = LANGS.get(language.lower().replace("_", "-").split("-")[0], "auto")
    pieces = []
    for seg in split_text(text):
        words = len(seg.split())
        max_seconds = max(6, 3 + 1.2 * words)
        for tokens in (min(700, int(max_seconds * 12.5) + 8), min(640, int(max_seconds * 12.5))):
            results = list(model.generate(
                text=seg,
                ref_audio=voice["wav"],
                ref_text=voice.get("ref_text") if use_icl() else None,
                lang_code=lang,
                max_tokens=tokens,
            ))
            chunks = [np.asarray(result.audio, dtype=np.float32) for result in results]
            mx.clear_cache()
            if (not chunks or sum(result.token_count for result in results) >= tokens
                    or not any(chunk.size for chunk in chunks)):
                continue
            chunk = trim_silence(np, np.concatenate(chunks))
            if 0 < chunk.size <= round(max_seconds * SAMPLE_RATE) and np.any(np.abs(chunk) > 0.004):
                break
        else:
            raise ValueError("la voz produjo un tramo vacío o demasiado largo")
        pieces.append(chunk)
        pieces.append(np.zeros(int(PAUSE_SENTENCE * SAMPLE_RATE), dtype=np.float32))
    if not pieces:
        raise ValueError("el motor no produjo audio")
    pieces.pop()  # la última pausa de frase se sustituye por la cola
    pieces.append(np.zeros(int(PAUSE_TAIL * SAMPLE_RATE), dtype=np.float32))
    audio = np.concatenate(pieces)
    rms = float(np.sqrt(np.mean(np.square(audio[np.abs(audio) > 0.004]))) or 1e-6)
    gain = min(max(TARGET_RMS / rms, 0.5), 3.0)
    audio = np.clip(audio * gain, -0.97, 0.97)
    return (audio * 32767.0).astype("<i2").tobytes()


def wav_bytes(pcm):
    import io

    buf = io.BytesIO()
    with wave.open(buf, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SAMPLE_RATE)
        w.writeframes(pcm)
    return buf.getvalue()


class Handler(BaseHTTPRequestHandler):
    server_version = "ferimenty-qwen-sidecar"
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):  # sin ruido ni datos del usuario en el registro
        pass

    def _send(self, code, body, ctype="application/json"):
        if isinstance(body, (dict, list)):
            body = json.dumps(body, ensure_ascii=False).encode("utf-8")
        elif isinstance(body, str):
            body = body.encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(body)

    def _host_ok(self):
        host = (self.headers.get("Host") or "").rsplit(":", 1)[0].strip("[]").lower()
        return host in ("127.0.0.1", "localhost", "::1")

    def do_GET(self):
        State.last_activity = time.time()
        if not self._host_ok():
            return self._send(403, {"error": "host"})
        if self.path == "/capabilities":
            return self._send(200, {
                "engine": "qwen3-tts-mlx",
                "model": State.model_label,
                "model_version": State.model_version,
                "cloning": True,
                "min_sample_s": 3,
                "max_sample_s": 60,
                "sample_rate": SAMPLE_RATE,
                "loaded": State.model is not None,
                "icl": use_icl(),
            })
        if self.path == "/voices":
            voices = [
                {k: v.get(k) for k in ("id", "nombre", "idioma", "tipo", "genero", "calidad") if v.get(k)}
                for v in all_voices().values()
            ]
            for v in voices:
                v.setdefault("calidad", "alta")
            return self._send(200, {"voices": voices})
        if self.path == "/health":
            return self._send(200, {"ok": True})
        return self._send(404, {"error": "not found"})

    def do_POST(self):
        State.last_activity = time.time()
        if not self._host_ok():
            return self._send(403, {"error": "host"})
        if self.path != "/synthesize":
            return self._send(404, {"error": "not found"})
        try:
            n = int(self.headers.get("Content-Length", "-1"))
        except ValueError:
            n = -1
        if n < 0 or n > MAX_BODY:
            return self._send(413, {"error": "cuerpo demasiado grande"})
        try:
            req = json.loads(self.rfile.read(n))
            text = req["text"]
            language = str(req.get("language", "es"))[:16]
            voice_req = req.get("voice") or {"kind": "builtin", "id": "default"}
            if not isinstance(text, str) or not text.strip() or len(text) > MAX_TEXT_CHARS:
                raise ValueError("texto inválido")
            if any(ord(c) < 32 and c not in "\n\t" for c in text):
                raise ValueError("el texto contiene caracteres de control")
            voices = all_voices()
            if voice_req.get("kind") == "sample":
                root = Path(State.args.voices_dir).resolve()
                p = Path(str(voice_req.get("path", ""))).resolve()
                if root not in p.parents:
                    raise ValueError("muestra fuera del almacén de voces")
                voice = voices.get(p.parent.name)
            else:
                vid = str(voice_req.get("id", "default"))
                if vid == "default":
                    vid = "qwen-en-ryan" if language.lower().replace("_", "-").split("-")[0] == "en" and "qwen-en-ryan" in voices else State.args.default_voice
                voice = voices.get(vid) if ID_RE.match(vid) else None
            if voice is None:
                return self._send(404, {"error": "voz desconocida"})
        except (KeyError, ValueError, TypeError, json.JSONDecodeError) as e:
            return self._send(400, {"error": str(e)[:200]})
        State.busy += 1
        try:
            with State.lock:
                t = time.time()
                pcm = synthesize(text, language, voice)
                dur = len(pcm) / 2 / SAMPLE_RATE
                log(f"{dur:.1f} s de audio en {time.time() - t:.1f} s")
            return self._send(200, wav_bytes(pcm), "audio/wav")
        except Exception as e:  # noqa: BLE001 - se informa y el servicio sigue vivo
            log(f"error de síntesis: {type(e).__name__}: {str(e)[:200]}")
            return self._send(500, {"error": "fallo de síntesis"})
        finally:
            State.busy -= 1
            State.last_activity = time.time()


def watchdog(parent_pid, idle_s):
    while True:
        time.sleep(2)
        if parent_pid > 0 and os.getppid() != parent_pid:
            log("la app terminó: salgo")
            os._exit(0)
        if idle_s and State.busy == 0 and time.time() - State.last_activity > idle_s:
            log("inactivo: libero la memoria")
            os._exit(0)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=0)
    ap.add_argument("--model-dir", required=True)
    ap.add_argument("--model-label", default="Qwen3-TTS-12Hz-0.6B-Base")
    ap.add_argument("--model-version", default="")
    ap.add_argument("--builtin-dir", required=True)
    ap.add_argument("--voices-dir", required=True)
    ap.add_argument("--default-voice", default="qwen-es-f")
    ap.add_argument("--idle-seconds", type=int, default=120)
    ap.add_argument("--cache-mb", type=int, default=256)
    ap.add_argument("--icl", choices=["auto", "on", "off"], default="auto")
    ap.add_argument("--parent-pid", type=int, default=os.getppid())
    State.args = ap.parse_args()
    State.model_label = State.args.model_label
    State.model_version = State.args.model_version
    State.builtin = load_builtin(State.args.builtin_dir)
    Path(State.args.voices_dir).mkdir(parents=True, exist_ok=True)
    srv = ThreadingHTTPServer(("127.0.0.1", State.args.port), Handler)
    srv.daemon_threads = True
    threading.Thread(target=watchdog, args=(State.args.parent_pid, State.args.idle_seconds), daemon=True).start()
    # La app lee esta línea para saber el puerto.
    print(f"FERIMENTY_TTS_READY {srv.server_address[1]}", flush=True)
    srv.serve_forever()


if __name__ == "__main__":
    main()
