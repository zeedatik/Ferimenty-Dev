#!/usr/bin/env bash
# CARGA PESADA: compila Cloud dentro de Docker en el servidor (varios minutos de CPU). Ejecútalo solo con permiso del dueño.
set -euo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/common.sh"
echo "== Compilando Cloud en el servidor (prioridad baja, ${CARGO_BUILD_JOBS:-3} trabajos)"
rsh "cd ~/$REMOTE_DIR && CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-3} nice -n 19 docker compose build backend"
echo "== Imagen lista. Siguiente: ./up.sh"
