#!/usr/bin/env python3
"""Sidecar falso para las pruebas: mismo contrato que qwen_server.py, sin modelo.
Escribe `last_request.json` junto a sí mismo y devuelve 0,5 s de audio por palabra."""
import argparse, io, json, os, struct, sys, threading, time, wave
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ap = argparse.ArgumentParser()
for a in ("--port", "--model-dir", "--model-label", "--model-version", "--builtin-dir",
          "--voices-dir", "--default-voice", "--idle-seconds", "--parent-pid"):
    ap.add_argument(a)
args = ap.parse_args()
HERE = Path(__file__).resolve().parent


def tone(seconds, rate=24000):
    buf = io.BytesIO()
    with wave.open(buf, "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate)
        w.writeframes(b"".join(struct.pack("<h", int(6000 * ((i // 40) % 2 - 0.5))) for i in range(int(rate * seconds))))
    return buf.getvalue()


class H(BaseHTTPRequestHandler):
    def log_message(self, *a): pass

    def _send(self, code, body, ctype="application/json"):
        if not isinstance(body, bytes):
            body = json.dumps(body).encode()
        self.send_response(code); self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)

    def do_GET(self):
        if self.path == "/capabilities":
            return self._send(200, {"engine": "fake", "cloning": True})
        if self.path == "/voices":
            return self._send(200, {"voices": [{"id": "qwen-es-f", "nombre": "Lucía", "idioma": "es-MX", "tipo": "builtin"}]})
        self._send(404, {"error": "nf"})

    def do_POST(self):
        n = int(self.headers.get("Content-Length", "0"))
        req = json.loads(self.rfile.read(n))
        (HERE / "last_request.json").write_text(json.dumps(req))
        if req.get("voice", {}).get("id") == "no-existe":
            return self._send(404, {"error": "voz desconocida"})
        words = max(1, len(req["text"].split()))
        self._send(200, tone(words * 0.5), "audio/wav")


srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
print(f"FERIMENTY_TTS_READY {srv.server_address[1]}", flush=True)
srv.serve_forever()
