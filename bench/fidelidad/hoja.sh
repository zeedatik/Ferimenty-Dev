#!/bin/sh
# Hoja de contacto de una corrida: reduce cada PNG de DIR/png a 360x640 y los junta en una rejilla.
# Uso: bench/fidelidad/hoja.sh DIR_PNG SALIDA.png [COLUMNAS]   (necesita ffmpeg en el PATH)
set -eu
dir="$1"
out="$2"
cols="${3:-6}"
n=$(ls "$dir"/*.png | wc -l | tr -d ' ')
rows=$(( (n + cols - 1) / cols ))
ffmpeg -v error -y -pattern_type glob -i "$dir/*.png" \
  -vf "scale=360:640,tile=${cols}x${rows}:padding=6:color=0x222222" -frames:v 1 "$out"
echo "$out ($n escenas)"
