#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
port="${FERIMENTY_HTTP_PORT:-$(sed -n 's/^FERIMENTY_HTTP_PORT=//p' .env)}"
domain="${DOMAIN:-$(sed -n 's/^DOMAIN=//p' .env)}"
base="http://127.0.0.1:${port:-8081}"

expect() {
  local status="$1"
  shift
  actual="$(curl -sS --max-time 12 -o /dev/null -w '%{http_code}' "$@")"
  [ "$actual" = "$status" ] || { echo "Esperado HTTP $status, recibido $actual" >&2; exit 1; }
}
docker compose ps
expect 200 "$base/"
expect 200 "$base/healthz"
expect 200 "$base/turnstile-sitekey.txt"
expect 200 "$base/v1/claves"
expect 200 "$base/v1/legal/documentos/vigentes?momento=registro&idioma=es"
expect 404 "$base/readyz"
expect 404 -X POST "$base/v1/webhooks/stripe"
expect 400 -H "Origin: https://$domain" -H 'Content-Type: application/json' \
  --data '{"correo":"prueba@example.invalid"}' "$base/v1/web/recuperar"
for service in mongo backend proxy; do
  id="$(docker compose ps --status running -q "$service")"
  [ -n "$id" ] && [ -z "$(docker port "$id")" ]
done
for service in mongo backend; do
  id="$(docker compose ps --status running -q "$service")"
  while IFS= read -r network; do
    [ "$(docker network inspect --format '{{.Internal}}' "$network")" = true ] ||
      { echo "$service usa una red con salida: $network" >&2; exit 1; }
  done < <(docker inspect --format '{{range $name, $_ := .NetworkSettings.Networks}}{{println $name}}{{end}}' "$id" | sed '/^$/d')
done
if docker compose exec -T backend curl --noproxy '*' -sS --max-time 4 https://1.1.1.1/ >/dev/null 2>&1; then
  echo "El backend tiene salida directa" >&2; exit 1
fi
if docker compose exec -T mongo timeout 4 bash -c ':</dev/tcp/1.1.1.1/443' >/dev/null 2>&1; then
  echo "Mongo tiene salida directa" >&2; exit 1
fi
proxied() {
  docker compose exec -T backend curl --proxy http://proxy:3128 --max-time 10     -sS -o /dev/null -w '%{http_connect}' "$1" 2>/dev/null || true
}
[ "$(proxied https://api.resend.com/emails)" = 200 ]
[ "$(proxied https://challenges.cloudflare.com/turnstile/v0/api.js)" = 200 ]
[ "$(proxied https://example.com/)" = 403 ]
echo "Backend y Mongo solo en redes internas, con proxy limitado a Resend y Turnstile"
binding="$(docker compose port frontend 8080)"
[ "$binding" = "127.0.0.1:${port:-8081}" ]
echo "Verificación local de producción correcta en $binding"
