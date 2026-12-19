#!/bin/sh
set -eu
dir=$(cd "$(dirname "$0")" && pwd)
base="${FERIMENTY_DIFFUSION_HOME:-$HOME/Library/Application Support/Ferimenty/diffusion-runtime}"
python="$base/venv/bin/python"
if [ ! -x "$python" ]; then
    runtime="$HOME/Library/Application Support/Ferimenty/voice-runtime/python/cpython-3.12-macos-aarch64-none/bin/python3.12"
    if [ ! -x "$runtime" ]; then runtime=python3.12; fi
    "${PYTHON312:-$runtime}" -I -m venv "$base/venv"
fi
"$python" -I -m pip install --disable-pip-version-check --only-binary=:all: -r "$dir/requirements.txt"
"$python" -I -m pip check
"$python" -I "$dir/descargar.py" "$base/sd15"
