#!/bin/sh
# Secuencia completa: Qwen (A,B) -> descarga -> TwIL (C,D) -> descarga y mata llama-server. Brave solo después (render.py).
OUT=${1:?dir salida}; TOOL=${2:?ruta twil-benchtool}
GGUF=${GGUF:-/Users/luisran/Documents/trinity/models/twil-iq4xs/TwIL-8B.i1-IQ4_XS.gguf}
cd "$(dirname "$0")"; mkdir -p "$OUT"
pgrep -f com.docker >/dev/null && { echo "Docker activo: detener"; exit 3; }
memory_pressure | tail -1 | tee "$OUT/baseline_qwen.txt"
python3 -I run_ronda2.py --family qwen --tool "$TOOL" --out "$OUT"
curl -s localhost:11434/api/generate -d '{"model":"qwen3:4b-instruct-2507-q4_K_M","keep_alive":0}' >/dev/null; sleep 8
ollama ps; memory_pressure | tail -1 | tee "$OUT/baseline_twil.txt"
python3 -I run_ronda2.py --family twil --gguf "$GGUF" --tool "$TOOL" --out "$OUT"
pkill llama-server; sleep 3; pgrep -fl llama-server; memory_pressure | tail -1 | tee "$OUT/final.txt"
echo FIN
