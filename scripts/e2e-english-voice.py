#!/usr/bin/env python3
"""Exercise English MCP creation, real Qwen audio, cloned voice persistence, and captions on macOS."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import ssl
import subprocess
import time
from urllib.parse import urlencode
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--bin", type=Path, required=True)
parser.add_argument("--voice-home", type=Path, required=True)
args = parser.parse_args()
binary = args.bin.resolve()
out = ROOT / "pruebas" / "idioma-en" / "integracion"
out.mkdir(parents=True, exist_ok=True)
data = out / "data"
voice_home = out / "voice-home"
voice_home.mkdir(exist_ok=True)
for name in ("models",):
    target = voice_home / name
    if not target.exists():
        target.symlink_to((args.voice_home / name).resolve(), target_is_directory=True)
runtime = voice_home / "voice-runtime"
if not runtime.exists():
    subprocess.run(["cp", "-cR", args.voice_home / "voice-runtime", runtime], check=True)
env = dict(os.environ, FERIMENTY_VOICE_HOME=str(voice_home))
cert, key = out / "cert.pem", out / "key.pem"
if not (cert.exists() and key.exists()):
    config = out / "openssl.cnf"
    config.write_text("[req]\nprompt=no\ndistinguished_name=dn\nx509_extensions=ext\n"
                      "[dn]\nCN=localhost\n[ext]\nsubjectAltName=IP:127.0.0.1\n")
    subprocess.run(["/usr/bin/openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                    "-days", "1", "-keyout", key, "-out", cert, "-config", config],
                   check=True, capture_output=True)
context = ssl.create_default_context(cafile=str(cert))


def finish(child):
    if child.poll() is None:
        child.terminate()
        try:
            child.wait(timeout=12)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()


def serve(label):
    log = out / f"{label}.log"
    with log.open("w") as stream:
        child = subprocess.Popen([binary, "serve", "--profile", "dev-mac", "--data-dir", data,
                                  "--bind", "127.0.0.1:0", "--tls-cert", cert, "--tls-key", key],
                                 env=env, stdout=stream, stderr=stream)
    try:
        for _ in range(200):
            match = re.search(r"Ferimenty disponible en (https://\S+)", log.read_text())
            if match:
                return child, match[1] + "/api"
            if child.poll() is not None:
                break
            time.sleep(0.1)
        raise RuntimeError(log.read_text())
    except BaseException:
        finish(child)
        raise


def http(base, path, data=None, method=None, raw=False):
    if isinstance(data, bytes):
        kind = "audio/wav"
    else:
        kind = "application/json"
        data = None if data is None else json.dumps(data).encode()
    req = Request(base + path, data=data, method=method, headers={"Content-Type": kind})
    with urlopen(req, context=context, timeout=180) as res:
        return res.read() if raw else json.load(res)


reference = ROOT / "tools/tts-sidecar/voices/qwen-en-aiden.wav"
server, base = serve("antes")
try:
    assert http(base, "/configuracion/idioma", {"idioma": "en"}, "PUT")["idioma"] == "en"
    attestation = http(base, "/voces/atestacion")
    query = urlencode({"nombre": "QA English voice", "idioma": "en",
                       "atestacion_version": attestation["version"],
                       "atestacion_sha256": attestation["sha256"],
                       "declaraciones": "1,2,3,4", "mayor_de_edad": "true"})
    clone = http(base, f"/voces/propias?{query}", reference.read_bytes())
    voice_id = clone["id"]
    assert clone["idioma"] == "en" and clone["tipo"] == "sample", clone
    folder = voice_home / "voces" / voice_id
    assert (folder / "sample.wav").is_file() and (folder / "meta.json").is_file()
    print("Cloned sample stored with consent and language:", voice_id, flush=True)
finally:
    finish(server)

server, base = serve("despues")
try:
    assert http(base, "/configuracion/idioma")["idioma"] == "en"
    roster = http(base, "/voces")["voces"]
    assert {"qwen-en-ryan", "qwen-en-aiden", voice_id} <= {v["id"] for v in roster}
    preview = http(base, f"/voces/{voice_id}/preview", raw=True)
    assert preview.startswith(b"RIFF") and len(preview) > 24_000
    (out / "clone-after-restart.wav").write_bytes(preview)
    print("Interface language, cloned voice, and preview survived restart.", flush=True)
finally:
    finish(server)

sentences = [
    "Would you trust a compass that points away from north? On a quiet morning, Nora found one beneath an old bridge.",
    "The needle led to a small wooden box. Inside lay a map with a single note: look where the river bends, and follow the light.",
    "Nora reached the water just before sunset. When the last ray crossed the river, the true path appeared. The compass had never been broken.",
]
phrases = ["A Compass Points Away", "The Hidden Map", "The Path Appears"]
phases = ["gancho", "concepto", "cierre"]
protocol = "2026-07-28"
metadata = {"io.modelcontextprotocol/protocolVersion": protocol,
            "io.modelcontextprotocol/clientInfo": {"name": "english-e2e", "version": "1.0.0"},
            "io.modelcontextprotocol/clientCapabilities": {}}
sequence = 0
with (out / "mcp.log").open("w") as stderr:
    child = subprocess.Popen([binary, "mcp-stdio", "--profile", "dev-mac", "--data-dir", data],
                             env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                             stderr=stderr, text=True)

    def rpc(method, params):
        global sequence
        sequence += 1
        child.stdin.write(json.dumps({"jsonrpc": "2.0", "id": sequence, "method": method,
                                      "params": dict(params, _meta=metadata)}) + "\n")
        child.stdin.flush()
        response = child.stdout.readline()
        assert response, (out / "mcp.log").read_text()
        response = json.loads(response)
        assert "error" not in response, response
        return response["result"]

    def tool(name, **fields):
        result = rpc("tools/call", {"name": name, "arguments": fields})
        assert not result.get("isError"), (name, result)
        return result["structuredContent"]

    def wait_job(job):
        for _ in range(150):
            result = tool("get_job", job_id=job["job_id"])
            if result["status"] == "succeeded":
                return result
            assert result["status"] in ("queued", "running"), result
            time.sleep(1)
        raise TimeoutError(job)

    try:
        idea = "Please make a short video about a compass that points away from north."
        options = tool("get_video_options", idea=idea)
        assert options["proposal"]["language"] == "en", options
        assert options["proposal"]["voice_id"].startswith("qwen-en-")
        assert all(v["language"].startswith("en") for v in options["options"]["voices"])
        project = tool("create_project", title="The Compass", topic=idea, target_seconds=30,
                       aspect="9:16", subtitles="karaoke", decisions="delegated_by_user",
                       voice_id=voice_id, target_beats=3)
        project_id = project["project_id"]
        assert project["settings"]["language"] == "en"
        written = tool("write_script", project_id=project_id, expected_version=project["state_version"],
                       paragraphs=[{"text": line, "emotion": "neutral", "phase": phase}
                                   for line, phase in zip(sentences, phases)])
        assert written["ok"], written
        review = tool("review_script", project_id=project_id,
                      criteria={"gancho": 2, "protagonista": 2, "conflicto_apuestas": 2,
                                "arco": 2, "cierre": 2, "desarrollo": 2, "ritmo_claridad": 1},
                      weaknesses=["The contents of the box could have more texture.",
                                  "The final reveal could show Nora reacting to the light."])
        assert review["rubric_passed"], review
        tool("approve_script", project_id=project_id, script_version=written["script_version"])
        beats = tool("define_beats", project_id=project_id,
                     beats=[{"narration": line, "concept": title, "type": "title", "emotion": "neutral",
                             "phase": phase} for line, title, phase in zip(sentences, phrases, phases)])
        assert beats["ok"], beats
        scenes = tool("list_scenes", project_id=project_id)
        if isinstance(scenes, dict):
            scenes = scenes["scenes"]
        uri = "ferimenty://examples/scene/title"
        example = json.loads(rpc("resources/read", {"uri": uri})["contents"][0]["text"])
        for scene, phrase, phase in zip(scenes, phrases, phases):
            spec = dict(example, scene_id=scene["scene_id"], beat_id=scene["beat_id"],
                        phase=phase, title={"text": phrase, "accent_word": phrase.split()[-1]})
            drawn = tool("submit_scene_spec", project_id=project_id, scene_id=scene["scene_id"],
                         level="full", spec=spec)
            assert drawn["ok"], drawn
        wait_job(tool("generate_voice", project_id=project_id))
        wait_job(tool("assemble_video", project_id=project_id))
        exported = tool("export_project", project_id=project_id, include="all")
        mp4 = Path(exported["path"]) / "video_v1.mp4"
        assert mp4.is_file() and mp4.stat().st_size > 100_000
        ass = next((data / "proyectos" / project_id).glob("work/video_v1.ass"))
        text = ass.read_text()
        assert "compass" in text and "Nora" in text and "river" in text
        shutil.copy2(mp4, out / "the-compass.mp4")
        shutil.copy2(ass, out / "the-compass.ass")
        print("English MCP proposal, script, cloned narration and rendered English captions:", mp4, flush=True)
    finally:
        child.stdin.close()
        try:
            child.wait(timeout=12)
        except subprocess.TimeoutExpired:
            finish(child)
