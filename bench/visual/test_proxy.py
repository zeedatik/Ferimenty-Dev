"""Prueba de aceptación del proxy con un servidor Ollama simulado en loopback."""

import importlib.util
import json
import threading
import unittest
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("ronda4", ROOT / "bench/twil/ronda4/run_ronda4.py")
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)


class SimulatedOllama(BaseHTTPRequestHandler):
    def do_POST(self):
        self.rfile.read(int(self.headers["Content-Length"]))
        body = (json.dumps({"done": True, "prompt_eval_count": 120, "eval_count": 34,
                            "total_duration": 900_000_000, "load_duration": 200_000_000,
                            "eval_duration": 500_000_000}) + "\n").encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


class ProxyTests(unittest.TestCase):
    def test_profile_routes_chat_and_preserves_terminal_counters(self):
        with ThreadingHTTPServer(("127.0.0.1", 0), SimulatedOllama) as upstream:
            thread = threading.Thread(target=upstream.serve_forever, daemon=True)
            thread.start()
            bench.OLLAMA = upstream.server_address
            bench.PROXY_PORT = 0
            proxy = bench.start_proxy()
            try:
                profile = (ROOT / "deploy/profiles/dev-mac.toml").read_text()
                changed = bench.profile_with_proxy(profile, proxy.server_port)
                line = next(line for line in changed.splitlines() if line.startswith("base_url"))
                url = line.split('"')[1] + "/api/chat"
                payload = {"model": "simulated", "stream": True, "messages": [
                    {"role": "system", "content": "Eres un director de escena"},
                    {"role": "user", "content": "beat_id: b02"},
                ]}
                with urllib.request.urlopen(url, data=json.dumps(payload).encode(), timeout=5) as response:
                    self.assertEqual(json.load(response)["eval_count"], 34)
                url = line.split('"')[1] + "/api/generate"
                payload = {"model": "simulated", "raw": True, "stream": True,
                           "prompt": "<|im_start|>system\nEres un director de escena<|im_end|>\n"
                                     "<|im_start|>user\nbeat_id: b02<|im_end|>"}
                with urllib.request.urlopen(url, data=json.dumps(payload).encode(), timeout=5) as response:
                    self.assertEqual(json.load(response)["eval_count"], 34)
                unload = {"model": "simulated", "keep_alive": 0}
                with urllib.request.urlopen(url, data=json.dumps(unload).encode(), timeout=5) as response:
                    self.assertEqual(response.status, 200)
            finally:
                proxy.shutdown()
                proxy.server_close()
                upstream.shutdown()
        self.assertEqual(bench.CALLS[0]["beat"], "b02")
        self.assertEqual(bench.CALLS[0]["role"], "director")
        self.assertEqual(bench.CALLS[1]["beat"], "b02")
        self.assertEqual(bench.CALLS[2]["kind"], "control")
        self.assertEqual(bench.call_metrics(bench.CALLS[:2]), {
            "call_count": 2, "llm_s": 1.4, "eval_tokens": 68,
            "prompt_tokens": 240, "gen_tok_s": 68.0,
        })

    def test_missing_counters_stay_unknown(self):
        self.assertIsNone(bench.call_metrics([])["prompt_tokens"])
        self.assertIsNone(bench.call_metrics([{"eval_count": 4}, {}])["eval_tokens"])


if __name__ == "__main__":
    unittest.main()
