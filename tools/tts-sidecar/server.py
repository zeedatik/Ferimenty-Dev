#!/usr/bin/env python3
"""Implementación Linux del contrato de voz HTTP con eSpeak NG."""

import argparse
import json
import subprocess
import tempfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

VOICE_ID = "espeak-es"
VOICE_INFO = {"id": VOICE_ID, "nombre": "Español (eSpeak NG)", "idioma": "es", "tipo": "builtin"}
MAX_BODY_BYTES = 64 * 1024


def synthesize(text):
    with tempfile.TemporaryDirectory(prefix="ferimenty-tts-") as temporary:
        wav = Path(temporary) / "voice.wav"
        subprocess.run(
            ["espeak-ng", "-v", "es", "-b", "1", "-w", wav, "--stdin"],
            input=text.encode("utf-8"),
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
            check=True,
            timeout=30,
        )
        return wav.read_bytes()


class Handler(BaseHTTPRequestHandler):
    def reply(self, status, kind, body):
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def reply_json(self, status, data):
        self.reply(status, "application/json", json.dumps(data).encode("utf-8"))

    def do_GET(self):
        if self.path == "/voices":
            self.reply_json(200, {"voices": [VOICE_INFO]})
        else:
            self.reply_json(404, {"error": "ruta desconocida"})

    def do_POST(self):
        if self.path != "/synthesize":
            self.reply_json(404, {"error": "ruta desconocida"})
            return
        try:
            length = int(self.headers.get("Content-Length", "0"))
            if not 0 < length <= MAX_BODY_BYTES:
                raise ValueError("tamaño de petición inválido")
            data = json.loads(self.rfile.read(length))
            text, language, voice = data["text"], data["language"], data["voice"]
            if not isinstance(text, str) or not text.strip():
                raise ValueError("se requiere el texto de narración")
            if not isinstance(language, str) or language.lower().split("-", 1)[0] != "es":
                raise ValueError("la voz disponible es en español")
            if voice["kind"] != "builtin" or voice["id"] not in ("default", VOICE_ID):
                raise ValueError("voz desconocida")
        except (ValueError, KeyError, TypeError) as error:
            self.reply_json(400, {"error": str(error)})
            return
        try:
            audio = synthesize(text)
        except (OSError, subprocess.SubprocessError):
            self.reply_json(502, {"error": "eSpeak NG no produjo el WAV"})
            return
        self.reply(200, "audio/wav", audio)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bind", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8765)
    args = parser.parse_args()
    with ThreadingHTTPServer((args.bind, args.port), Handler) as server:
        server.serve_forever()


if __name__ == "__main__":
    main()
