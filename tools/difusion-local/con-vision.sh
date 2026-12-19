#!/bin/sh
# Solo el proceso hijo. La revisión no depende de tener Stable Diffusion.
set -eu
if [ "$#" -eq 0 ]; then
    echo "Uso: $0 comando [argumentos...]" >&2
    exit 2
fi
export FERIMENTY_LOCAL_VISION=1
exec "$@"
