#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

test "${FERIMENTY_IT_TLS:-}" = 1
profile="$(mktemp -d "${TMPDIR:-/tmp}/ferimenty-tls.XXXXXXXX")"
pid=""
cleanup() {
  if [ -n "$pid" ]; then
    kill -TERM "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
  fi
  rm -rf -- "$profile"
}
trap cleanup EXIT
umask 077

cat > "$profile/cert.cnf" <<'CONFIG'
[req]
prompt = no
distinguished_name = dn
x509_extensions = extensions
[dn]
CN = localhost
[extensions]
subjectAltName = DNS:localhost,IP:127.0.0.1
CONFIG
openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -x509 -days 1 \
  -config "$profile/cert.cnf" -out "$profile/cert.pem" -keyout "$profile/key.pem" >"$profile/openssl.log" 2>&1
port="$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')"
origin="https://127.0.0.1:$port"
env FERIMENTY_CLOUD_DEV=1 \
  FERIMENTY_CLOUD_MASTER_SECRET="$(openssl rand -hex 32)" \
  FERIMENTY_CLOUD_BIND="127.0.0.1:$port" FERIMENTY_SITE_ORIGIN="$origin" \
  FERIMENTY_CLOUD_TLS_CERT="$profile/cert.pem" FERIMENTY_CLOUD_TLS_KEY="$profile/key.pem" \
  FERIMENTY_MONGO_DB=ferimenty_tls_smoke target/debug/ferimenty-cloud > "$profile/server.log" 2>&1 &
pid=$!

response=""
for _ in {1..45}; do
  if response="$(curl --noproxy '*' --cacert "$profile/cert.pem" -fsS --max-time 2 "$origin/readyz" 2>/dev/null)"; then break; fi
  if ! kill -0 "$pid" 2>/dev/null; then cat "$profile/server.log" >&2; exit 1; fi
  sleep 1
done
test "$response" = '{"ok":true}'
if curl --noproxy '*' -sS -o /dev/null --max-time 3 "http://127.0.0.1:$port/readyz" 2>/dev/null; then
  echo "El puerto respondió HTTP en claro." >&2
  exit 1
fi
if curl --noproxy '*' --cacert "$profile/cert.pem" -sS -o /dev/null --max-time 3 \
  --resolve "nombre-incorrecto.test:$port:127.0.0.1" "https://nombre-incorrecto.test:$port/readyz" 2>/dev/null; then
  echo "El cliente aceptó un certificado para otro nombre." >&2
  exit 1
fi
echo "HTTPS con certificado verificado: 200. HTTP en el puerto TLS y nombre de certificado incorrecto: rechazados."
