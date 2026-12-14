#!/usr/bin/env bash
# Se ejecuta EN EL SERVIDOR, dentro de ~/ferimenty. Idempotente: no pisa lo que ya existe.
#   - crea .env con un secreto maestro aleatorio (nunca se imprime) y el dominio;
#   - crea una autoridad certificadora interna y el certificado TLS del backend (nombre `backend`, IP 127.0.0.1).
# Uso: ./bootstrap.sh DOMINIO     (p. ej. ./bootstrap.sh ferimenty.com)
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
domain="${1:?uso: ./bootstrap.sh DOMINIO}"
case "$domain" in *[!a-zA-Z0-9.-]*|"") echo "dominio no válido: $domain" >&2; exit 2 ;; esac
command -v openssl >/dev/null || { echo "falta openssl" >&2; exit 1; }
umask 077

if [ -f .env ]; then
  echo ".env ya existe: no se toca."
else
  secret="$(openssl rand -hex 32)"
  {
    printf 'DOMAIN=%s\n' "$domain"
    printf 'FERIMENTY_CLOUD_MASTER_SECRET=%s\n' "$secret"
    printf 'APP_UID=%s\n' "$(id -u)"
  } > .env
  chmod 600 .env
  echo ".env creado (permisos 600). El secreto no se muestra."
fi

mkdir -p certs
if [ -f certs/server.key ] && [ -f certs/server.crt ] && [ -f certs/ca.crt ]; then
  echo "certs/ ya existe: no se toca."
else
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  openssl genrsa -out certs/ca.key 4096 2>/dev/null
  openssl req -x509 -new -key certs/ca.key -sha256 -days 3650 -subj "/CN=Ferimenty interna" -out certs/ca.crt
  openssl genrsa -out certs/server.key 2048 2>/dev/null
  openssl req -new -key certs/server.key -subj "/CN=backend" -out "$tmp/server.csr"
  printf 'subjectAltName=DNS:backend,IP:127.0.0.1\nbasicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n' > "$tmp/ext.cnf"
  openssl x509 -req -in "$tmp/server.csr" -CA certs/ca.crt -CAkey certs/ca.key -CAcreateserial -days 825 -sha256 -extfile "$tmp/ext.cnf" -out certs/server.crt 2>/dev/null
  chmod 600 certs/*.key
  chmod 644 certs/ca.crt certs/server.crt
  echo "certificados internos creados en certs/."
fi
echo "listo."
