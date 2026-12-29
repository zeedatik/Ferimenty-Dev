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
engine="$app/Contents/Resources/ferimenty-3d"
test -x "$engine"
/usr/bin/lipo "$engine" -verify_arch arm64
"$engine" check < "$root/tools/ferimenty-3d/examples/gift.json" | grep -q '"ok":true'
test -s "$app/Contents/Resources/licencias-3d/NOTICE.txt"
"$launcher" --check --profile fake
test "$(/usr/bin/plutil -extract CFBundleURLTypes.0.CFBundleURLSchemes.0 raw "$app/Contents/Info.plist")" = ferimenty
"$binary" version

work="$(mktemp -d "${TMPDIR:-/tmp}/ferimenty-app-smoke.XXXXXXXX")"
data="$work/Application Support/Ferimenty"
logs="$work/launcher-output"
pid=""
app_curl() {
  curl --noproxy '*' --cacert "$cert" -fsS "$@"
}
stop() {
  if [ -z "$pid" ]; then return; fi
  kill -TERM "$pid" 2>/dev/null || true
  wait "$pid"
  pid=""
  if python3 -c 'import socket, sys; s = socket.socket(); s.settimeout(1); sys.exit(s.connect_ex(("127.0.0.1", int(sys.argv[1]))) != 0)' "${base##*:}"; then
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
  cert=""
  "$launcher" --profile "$profile" --no-browser --data-dir "$data" >"$logs" 2>&1 &
  pid=$!
  for _ in $(seq 1 180); do
    base="$(sed -n 's/^Ferimenty disponible en //p' "$logs" | head -n 1)"
    cert="$(sed -n 's/^Certificado HTTPS local: //p' "$logs" | head -n 1)"
    if [[ "$base" == https://127.0.0.1:* && -s "$cert" ]] && app_curl --max-time 1 "$base/api/salud" > /dev/null 2>&1; then return; fi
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
if curl --noproxy '*' -sS --max-time 1 "$base/api/salud" >/dev/null 2>&1; then
  echo "Se aceptó un certificado local sin configurar su confianza." >&2
  exit 1
fi
if curl --noproxy '*' -sS --max-time 1 "http://${base#https://}/api/salud" >/dev/null 2>&1; then
  echo "El puerto HTTPS respondió por HTTP." >&2
  exit 1
fi
first_cert="$(/usr/bin/openssl x509 -in "$cert" -noout -fingerprint -sha256)"
app_curl "$base/" >"$work/index.html"
grep -q 'Ferimenty' "$work/index.html"
app_curl "$base/js/nucleo/api.js" > /dev/null
test "$(app_curl "$base/api/configuracion/idioma" | json_field idioma)" = "es"
app_curl -X PUT -H "Origin: $base" -H 'Content-Type: application/json' \
  -d '{"idioma":"en"}' "$base/api/configuracion/idioma" > /dev/null
id="$(app_curl -H "Origin: $base" -H 'Content-Type: application/json' \
  -d '{"nombre":"Persistencia desde Ferimenty.app","prompt_inicial":"Una historia para validar la aplicación.","duracion_objetivo_seg":60}' \
  "$base/api/proyectos" | json_field id)"
test -f "$data/ferimenty.db"
stop
test ! -e "$cert"
start fake
test "$first_cert" != "$(/usr/bin/openssl x509 -in "$cert" -noout -fingerprint -sha256)"
test "$(app_curl "$base/api/configuracion/idioma" | json_field idioma)" = "en"
test "$(app_curl "$base/api/proyectos/$id" | json_field nombre)" = "Persistencia desde Ferimenty.app"
stop
"$launcher" --profile fake --check-theme --data-dir "$data" | tee "$work/webview.log"
grep -q 'WKWebView abrió el proyecto' "$work/webview.log"
test "$(cat "$data/tema.txt")" = "dark"
"$launcher" --profile fake --check-theme --data-dir "$data"
test "$(cat "$data/tema.txt")" = "light"
echo "Launcher arm64, HTTPS local, rechazo de HTTP y certificados sin confianza, rotación TLS, front, cierre, idioma y SQLite persistentes: correctos."

if [ "$mode" = --render ]; then
  data="$work/Medios locales"
  "$launcher" --check --profile media --data-dir "$data"
  start media
  args='{"nombre":"Render del paquete","prompt_inicial":"Una exploradora busca recuerdos perdidos.","duracion_objetivo_seg":30}'
  # Usa los ajustes por defecto del API y reduce el trabajo de render a ocho momentos.
  id="$(app_curl -H 'Content-Type: application/json' -d "$args" "$base/api/proyectos" | json_field id)"
  patch="$(app_curl "$base/api/proyectos/$id" | python3 -c 'import json,sys; p=json.load(sys.stdin); p["ajustes"]["nodos_objetivo"]=8; print(json.dumps({"ajustes":p["ajustes"]}))')"
  app_curl -X PATCH -H 'Content-Type: application/json' -d "$patch" "$base/api/proyectos/$id" > /dev/null
  job="$(app_curl -H 'Content-Type: application/json' -d '{"force_approve":true}' \
    "$base/api/proyectos/$id/correr-automatico" | json_field job_id)"
  state=""
  for _ in $(seq 1 900); do
    state="$(app_curl "$base/api/trabajos/$job" | json_field status)"
    case "$state" in succeeded | failed | canceled | interrupted) break ;; esac
    sleep 0.5
  done
  if [ "$state" != succeeded ]; then
    app_curl "$base/api/trabajos/$job" >&2
    exit 1
  fi
  app_curl "$base/api/proyectos/$id/renders" | python3 -c 'import json,sys; assert len(json.load(sys.stdin)) == 1'
  python3 "$root/scripts/verify-render.py" "$data" --min-scenes 8
  stop
fi
