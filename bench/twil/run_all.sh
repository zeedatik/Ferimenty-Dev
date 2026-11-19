#!/bin/sh
# Ejecuta los tres modos, uno a la vez (un modelo en memoria). Uso: run_all.sh DIR_SALIDA RUTA_benchtool
OUT=${1:?dir salida}; TOOL=${2:?ruta twil-benchtool}
GGUF=${GGUF:-/Users/luisran/Documents/trinity/models/twil-iq4xs/TwIL-8B.i1-IQ4_XS.gguf}
cd "$(dirname "$0")"; mkdir -p "$OUT"
pgrep -f com.docker >/dev/null && { echo "Docker activo: detén la medición"; exit 3; }
memory_pressure | tail -1 | tee "$OUT/baseline_memory_pressure.txt"
python3 -I run_bench.py --mode qwen --model qwen3:4b-instruct-2507-q4_K_M --tool "$TOOL" --out "$OUT/qwen.jsonl"
sleep 5
python3 -I run_bench.py --mode twil-nothink --gguf "$GGUF" --tool "$TOOL" --out "$OUT/twil-nothink.jsonl"
sleep 5
python3 -I run_bench.py --mode twil-think --gguf "$GGUF" --budget 600 --tool "$TOOL" --out "$OUT/twil-think.jsonl"
