#!/usr/bin/env bash
# E2E de interfaz contra los mocks: arranca dos servidores de mocks, ejecuta contract.mjs y shots.mjs
# (Brave headless por CDP) y deja las capturas en front/tests/out/.
# Uso: front/scripts/e2e-ui.sh        (variables: BROWSER, OUT, MOCK_PORT)
set -euo pipefail

FRONT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PORT="${MOCK_PORT:-8799}"
PORT_VACIO=$((PORT - 1))
export OUT="${OUT:-$FRONT/tests/out}"
export BROWSER="${BROWSER:-/Applications/Brave Browser.app/Contents/MacOS/Brave Browser}"

[ -x "$BROWSER" ] || { echo "No se encuentra el navegador: $BROWSER (define BROWSER=)" >&2; exit 1; }
command -v node >/dev/null || { echo "Falta node" >&2; exit 1; }

node "$FRONT/tests/contract.mjs"

node "$FRONT/mocks/server.mjs" --port "$PORT" --rapido >/dev/null 2>&1 &
P1=$!
node "$FRONT/mocks/server.mjs" --port "$PORT_VACIO" --rapido --vacio >/dev/null 2>&1 &
P2=$!
trap 'kill $P1 $P2 2>/dev/null || true' EXIT

for _ in $(seq 1 50); do
  curl -fs "http://127.0.0.1:$PORT/api/salud" >/dev/null 2>&1 && curl -fs "http://127.0.0.1:$PORT_VACIO/api/salud" >/dev/null 2>&1 && break
  sleep 0.1
done

BASE="http://127.0.0.1:$PORT" BASE_VACIO="http://127.0.0.1:$PORT_VACIO" node "$FRONT/tests/shots.mjs"
echo "Capturas en $OUT"
