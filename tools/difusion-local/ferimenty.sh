#!/bin/sh
set -eu
base="${FERIMENTY_DIFFUSION_HOME:-$HOME/Library/Application Support/Ferimenty/diffusion-runtime}"
export FERIMENTY_PHOTO_PYTHON="$base/venv/bin/python"
export FERIMENTY_PHOTO_MODEL="$base/sd15"
export FERIMENTY_LOCAL_DIFFUSION=1
if [ "$#" -eq 0 ]; then
    echo "Uso: $0 comando [argumentos...]" >&2
    exit 2
fi
if [ ! -x "$FERIMENTY_PHOTO_PYTHON" ] || [ ! -f "$FERIMENTY_PHOTO_MODEL/model_index.json" ]; then
    echo "Ejecuta primero tools/difusion-local/preparar.sh" >&2
    exit 1
fi
exec "$@"
