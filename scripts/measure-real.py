#!/usr/bin/env python3
"""Mide memoria y la exclusión Ollama/Chromium de una corrida real en macOS."""

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path
from urllib.request import urlopen


def processes():
    output = subprocess.check_output(["/bin/ps", "-Ao", "pid=,ppid=,pgid=,rss=,command="], text=True)
    for line in output.splitlines():
        values = line.split(None, 4)
        if len(values) == 5:
            pid, parent, group, rss, command = values
            yield int(pid), int(parent), int(group), int(rss), command


def sample(timer_pid, browser_groups):
    state = {"timestamp": time.time(), "models": None, "model_vram_bytes": 0,
             "runner_rss_kib": 0, "browser_rss_kib": 0, "other_browser_rss_kib": 0}
    try:
        with urlopen("http://127.0.0.1:11434/api/ps", timeout=1) as response:
            models = json.load(response)["models"]
        state["models"] = [model["model"] for model in models]
        state["model_vram_bytes"] = sum(model.get("size_vram", 0) for model in models)
    except (OSError, ValueError, KeyError):
        pass

    rows = list(processes())
    children = {}
    for pid, parent, *_ in rows:
        children.setdefault(parent, []).append(pid)
    descendants = set()
    pending = children.get(timer_pid, []).copy()
    while pending:
        pid = pending.pop()
        descendants.add(pid)
        pending.extend(children.get(pid, []))
    for pid, _, group, _, command in rows:
        if pid in descendants and "--headless=new" in command and "--remote-debugging-port=0" in command:
            browser_groups.add(group)
    for _, _, group, rss, command in rows:
        binary, _, arguments = command.partition(" ")
        if (binary.endswith("/ollama/llama-server") and "--model " in arguments) or \
                (Path(binary).name == "ollama" and arguments.startswith("runner ")):
            state["runner_rss_kib"] += rss
        if group in browser_groups:
            state["browser_rss_kib"] += rss
        elif "--headless" in command and ("Brave Browser.app/" in command or "chrome-headless-shell" in command):
            state["other_browser_rss_kib"] += rss
    return state


def measure(command, trace):
    counts = {"samples": 0, "ollama_sample_failures": 0, "model_samples": 0,
              "browser_samples": 0, "overlap_samples": 0, "external_overlap_samples": 0}
    peaks = {metric: 0 for metric in ("model_vram_bytes", "runner_rss_kib", "browser_rss_kib")}
    browser_groups = set()
    with trace.open("w") as evidence:
        process = subprocess.Popen(["/usr/bin/time", "-lp", *command])
        try:
            while True:
                state = sample(process.pid, browser_groups)
                model = bool(state["models"] or state["runner_rss_kib"])
                browser = state["browser_rss_kib"] > 0
                state["overlap"] = model and browser
                counts["samples"] += 1
                counts["ollama_sample_failures"] += state["models"] is None
                counts["model_samples"] += model
                counts["browser_samples"] += browser
                counts["overlap_samples"] += state["overlap"]
                counts["external_overlap_samples"] += model and state["other_browser_rss_kib"] > 0
                for metric in peaks:
                    peaks[metric] = max(peaks[metric], state[metric])
                print(json.dumps(state), file=evidence, flush=True)
                try:
                    exit_code = process.wait(timeout=0.2)
                    break
                except subprocess.TimeoutExpired:
                    continue
        finally:
            if process.poll() is None:
                process.wait()

    # El proceso del runner también permite observar Ollama cuando /api/ps no responde.
    valid = (exit_code == 0 and counts["model_samples"] > 0 and counts["browser_samples"] > 0
             and counts["overlap_samples"] == 0)
    print(json.dumps({"kind": "ferimenty_resources", "exit": exit_code, "valid": valid,
                      **counts, "peak": peaks, "trace": str(trace)}), flush=True)
    return 0 if valid else exit_code or 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--trace", type=Path, required=True, help="destino de las muestras JSONL")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("se requiere el comando a medir después de --")
    if sys.platform != "darwin":
        parser.error("la medición con /usr/bin/time -l requiere macOS")
    return measure(command, args.trace)


if __name__ == "__main__":
    sys.exit(main())
