#!/usr/bin/env bash
# Ejecutar en la carpeta de producción. Los secretos se generan únicamente en el host.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
domain="${1:-ferimenty.com}"
port="${2:-8081}"
context="${3:-../../..}"
[[ "$domain" =~ ^[a-z0-9]+([.-][a-z0-9]+)+$ ]] || { echo "Dominio inválido" >&2; exit 2; }
[[ "$port" =~ ^[1-9][0-9]{3,4}$ ]] && ((port > 1023 && port <= 65535 && port != 8080)) ||
  { echo "Usa un puerto local alternativo, por ejemplo 8081" >&2; exit 2; }
[[ "$context" = ./src || "$context" = ../../.. ]] || { echo "Contexto inválido" >&2; exit 2; }
if [ "$(id -u)" -eq 0 ]; then echo "Ejecuta como usuario de despliegue" >&2; exit 2; fi
[ -r site/lista-de-espera/index.html ] || { echo "Falta el sitio de la entrega" >&2; exit 2; }
consent="$(sed -n 's/.*id="texto-consentimiento">\(.*\)<\/label>.*/\1/p' site/lista-de-espera/index.html)"
[ -n "$consent" ] || { echo "Falta el texto del consentimiento de la lista de espera" >&2; exit 1; }
digest="$(printf '%s' "$consent" | openssl dgst -sha256 | awk '{print $NF}')"

umask 077
mkdir -p state certs
chmod 700 state certs
if [ ! -e .env ]; then
  printf 'DOMAIN=%s\nFERIMENTY_HTTP_PORT=%s\nFERIMENTY_BUILD_CONTEXT=%s\nAPP_UID=%s\n' \
    "$domain" "$port" "$context" "$(id -u)" > .env
fi
if [ ! -e state/mongo-key ]; then
  openssl rand -hex 64 > state/mongo-key
fi
if [ ! -e state/mongo.env ] && [ ! -e state/backend.env ]; then
  mongo_admin="$(openssl rand -hex 32)"
  mongo_app="$(openssl rand -hex 32)"
  master="$(openssl rand -hex 32)"
  printf 'MONGO_INITDB_ROOT_USERNAME=admin\nMONGO_INITDB_ROOT_PASSWORD=%s\nMONGO_APP_PASSWORD=%s\n' \
    "$mongo_admin" "$mongo_app" > state/mongo.env
  printf 'FERIMENTY_CLOUD_MASTER_SECRET=%s\nFERIMENTY_WAITLIST_CONSENT_SHA256=%s\n' \
    "$master" "$digest" > state/backend.env
  printf 'FERIMENTY_MONGO_URI=mongodb://ferimenty:%s@mongo:27017/ferimenty_cloud?replicaSet=ferimenty-prod&directConnection=true\n' \
    "$mongo_app" >> state/backend.env
  cat >> state/backend.env <<'CONFIG'
FERIMENTY_RESEND_API_KEY=
FERIMENTY_RESEND_FROM=
FERIMENTY_TURNSTILE_SECRET=
FERIMENTY_CLOUD_ROOT_PUBLIC=
FERIMENTY_CLOUD_SIGNING_KEY=
FERIMENTY_CLOUD_SIGNING_KID=svc-prod-1
CONFIG
fi
if [ ! -f state/mongo.env ] || [ ! -f state/backend.env ]; then
  echo "Restaura el archivo de credenciales faltante desde su copia" >&2
  exit 1
fi
if [ ! -e certs/server.key ] && [ ! -e certs/server.crt ] && [ ! -e certs/ca.crt ]; then
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  openssl genrsa -out "$tmp/ca.key" 3072 2>/dev/null
  openssl req -x509 -new -key "$tmp/ca.key" -sha256 -days 397 -subj "/CN=Ferimenty Prod TLS" -out "$tmp/ca.crt"
  openssl genrsa -out "$tmp/server.key" 2048 2>/dev/null
  openssl req -new -key "$tmp/server.key" -subj "/CN=backend" -out "$tmp/server.csr"
  printf 'subjectAltName=DNS:backend,IP:127.0.0.1\nbasicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n' > "$tmp/ext"
  openssl x509 -req -in "$tmp/server.csr" -CA "$tmp/ca.crt" -CAkey "$tmp/ca.key" -CAcreateserial \
    -days 397 -sha256 -extfile "$tmp/ext" -out "$tmp/server.crt" 2>/dev/null
  install -m 644 "$tmp/server.crt" "$tmp/ca.crt" certs/
  install -m 600 "$tmp/server.key" certs/server.key
fi
openssl verify -CAfile certs/ca.crt certs/server.crt
touch state/turnstile-sitekey.txt state/service.fks1
chmod 644 state/turnstile-sitekey.txt
echo "Configuración creada. Completa las credenciales de producción antes de levantar Compose."
