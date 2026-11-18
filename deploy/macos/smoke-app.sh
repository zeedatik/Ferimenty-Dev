#!/usr/bin/env bash
# Verifica el bundle instalado, el arranque del backend, el front y la persistencia.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
app="${1:?Uso: $0 RUTA.app [--render]}"
mode="${2:-}"
if [ -n "$mode" ] && [ "$mode" != --render ]; then
  echo "Modo desconocido: $mode" >&2
  exit 2
fi
launcher="$app/Contents/MacOS/Ferimenty"
binary="$app/Contents/Resources/ferimenty"
/usr/bin/lipo "$launcher" -verify_arch arm64
/usr/bin/lipo "$binary" -verify_arch arm64
"$launcher" --check --profile fake
"$binary" version

work="$(mktemp -d "${TMPDIR:-/tmp}/ferimenty-app-smoke.XXXXXXXX")"
data="$work/Application Support/Ferimenty"
logs="$work/launcher-output"
pid=""
stop() {
  if [ -z "$pid" ]; then return; fi
  kill -TERM "$pid" 2>/dev/null || true
  wait "$pid"
  pid=""
  if curl -fsS --max-time 1 "$base/api/salud" > /dev/null 2>&1; then
    echo "El backend sigue escuchando tras salir de Ferimenty." >&2
    return 1
  fi
}
cleanup() {
  if [ -n "$pid" ]; then
    kill -TERM "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
  fi
  rm -rf -- "$work"
}
trap cleanup EXIT

start() {
  profile="$1"
  base=""
  "$launcher" --profile "$profile" --no-browser --data-dir "$data" >"$logs" 2>&1 &
  pid=$!
  for _ in $(seq 1 180); do
    base="$(sed -n 's/^Ferimenty disponible en //p' "$logs" | head -n 1)"
    if [ -n "$base" ] && curl -fsS --max-time 1 "$base/api/salud" > /dev/null 2>&1; then return; fi
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.1
  done
  cat "$logs" "$data/launcher.log" >&2
  return 1
}
json_field() {
  python3 -c 'import json,sys; print(json.load(sys.stdin)[sys.argv[1]])' "$1"
}

start fake
curl -fsS "$base/" >"$work/index.html"
grep -q 'Ferimenty' "$work/index.html"
curl -fsS "$base/js/nucleo/api.js" > /dev/null
id="$(curl -fsS -H 'Content-Type: application/json' \
  -d '{"nombre":"Persistencia desde Ferimenty.app","prompt_inicial":"Una historia para validar la aplicación.","duracion_objetivo_seg":60}' \
  "$base/api/proyectos" | json_field id)"
test -f "$data/ferimenty.db"
stop
start fake
test "$(curl -fsS "$base/api/proyectos/$id" | json_field nombre)" = "Persistencia desde Ferimenty.app"
stop
echo "Launcher arm64, front empaquetado, cierre del servidor y SQLite persistente: correctos."

if [ "$mode" = --render ]; then
  data="$work/Medios locales"
  "$launcher" --check --profile media --data-dir "$data"
  start media
  args='{"nombre":"Render del paquete","prompt_inicial":"Una exploradora busca recuerdos perdidos.","duracion_objetivo_seg":30}'
  # Usa los ajustes por defecto del API y reduce el trabajo de render a ocho momentos.
  id="$(curl -fsS -H 'Content-Type: application/json' -d "$args" "$base/api/proyectos" | json_field id)"
  patch="$(curl -fsS "$base/api/proyectos/$id" | python3 -c 'import json,sys; p=json.load(sys.stdin); p["ajustes"]["nodos_objetivo"]=8; print(json.dumps({"ajustes":p["ajustes"]}))')"
  curl -fsS -X PATCH -H 'Content-Type: application/json' -d "$patch" "$base/api/proyectos/$id" > /dev/null
  job="$(curl -fsS -H 'Content-Type: application/json' -d '{"force_approve":true}' \
    "$base/api/proyectos/$id/correr-automatico" | json_field job_id)"
  state=""
  for _ in $(seq 1 900); do
    state="$(curl -fsS "$base/api/trabajos/$job" | json_field status)"
    case "$state" in succeeded | failed | canceled | interrupted) break ;; esac
    sleep 0.5
  done
  if [ "$state" != succeeded ]; then
    curl -fsS "$base/api/trabajos/$job" >&2
    exit 1
  fi
  curl -fsS "$base/api/proyectos/$id/renders" | python3 -c 'import json,sys; assert len(json.load(sys.stdin)) == 1'
  python3 "$root/scripts/verify-render.py" "$data" --min-scenes 8
  stop
fi
