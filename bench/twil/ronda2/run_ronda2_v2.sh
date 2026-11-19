#!/bin/sh
# Repite solo las condiciones con prompt detallado (B y D) con el prompt v2 (esqueleto restaurado). Qwen -> descarga -> TwIL -> descarga.
OUT=${1:?}; TOOL=${2:?}; GGUF=${GGUF:-/Users/luisran/Documents/trinity/models/twil-iq4xs/TwIL-8B.i1-IQ4_XS.gguf}
cd "$(dirname "$0")"; mkdir -p "$OUT"
pgrep -f com.docker >/dev/null && { echo "Docker activo"; exit 3; }
memory_pressure | tail -1 | tee "$OUT/v2_baseline_qwen.txt"
python3 -I run_ronda2.py --family qwen --conds B --tag v2 --tool "$TOOL" --out "$OUT"
curl -s localhost:11434/api/generate -d '{"model":"qwen3:4b-instruct-2507-q4_K_M","keep_alive":0}' >/dev/null; sleep 8
ollama ps; memory_pressure | tail -1 | tee "$OUT/v2_baseline_twil.txt"
python3 -I run_ronda2.py --family twil --gguf "$GGUF" --conds D --tag v2 --tool "$TOOL" --out "$OUT"
pkill llama-server; sleep 3; pgrep -fl llama-server; memory_pressure | tail -1 | tee "$OUT/v2_final.txt"
echo FIN2
