#!/bin/sh
# Modo twil-think con muestra reducida (el tiempo por tarea es alto): 6 escenas + 3 correcciones, un servidor por invocación.
OUT=${1:?}; TOOL=${2:?}; GGUF=${GGUF:-/Users/luisran/Documents/trinity/models/twil-iq4xs/TwIL-8B.i1-IQ4_XS.gguf}
cd "$(dirname "$0")"
pgrep -f com.docker >/dev/null && { echo "Docker activo"; exit 3; }
memory_pressure | tail -1 | tee "$OUT/baseline_think_memory_pressure.txt"
python3 -I run_bench.py --mode twil-think --gguf "$GGUF" --budget 600 --tool "$TOOL" --only scenes --limit 6 --out "$OUT/twil-think-scenes.jsonl"
sleep 5
python3 -I run_bench.py --mode twil-think --gguf "$GGUF" --budget 600 --tool "$TOOL" --only fixes --out "$OUT/twil-think-fixes.jsonl" --port 8772
