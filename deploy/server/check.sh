#!/usr/bin/env bash
# Comprobaciones de solo lectura (más una de red que no cambia nada). Sirve tras cada despliegue.
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/common.sh"
fallos=0
ok()  { echo "  ok: $1"; }
mal() { echo "  FALLO: $1"; fallos=$((fallos+1)); }
echo "== Contenedores"
rsh "cd ~/$REMOTE_DIR && docker compose ps --format 'table {{.Service}}\t{{.Status}}'"
echo "== Qué escucha el servidor (esperado: solo 22 y loopback)"
rsh "ss -ltnH | awk '{print \$4}' | sort -u"
echo "== Frontend y rutas"
[ "$(rsh "curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:8080/healthz")" = 200 ] && ok "healthz" || mal "healthz"
[ "$(rsh "curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:8080/")" = 200 ] && ok "página de inicio" || mal "página de inicio"
[ "$(rsh "curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:8080/v1/legal/documentos/vigentes")" = 200 ] && ok "la API responde a través del frontend" || mal "la API no responde a través del frontend"
[ "$(rsh "curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:8080/readyz")" = 404 ] && ok "/readyz no se expone" || mal "/readyz expuesto"
[ "$(rsh "curl -s -o /dev/null -w '%{http_code}' -X POST http://127.0.0.1:8080/v1/webhooks/stripe")" = 404 ] && ok "webhooks no expuestos" || mal "webhooks expuestos"
rsh "curl -sI http://127.0.0.1:8080/ | grep -iE 'content-security-policy|strict-transport|x-frame|server:'" | sed 's/^/  /'
echo "== Aislamiento"
if curl -s -o /dev/null --max-time 4 "http://$(echo "$FERIMENTY_SERVER" | sed 's/.*@//'):8080/"; then mal "el 8080 responde desde la LAN (debería ser solo loopback)"; else ok "el 8080 no responde desde otra máquina"; fi
rsh "cd ~/$REMOTE_DIR && docker compose exec -T mongo bash -c 'timeout 4 bash -c \"</dev/tcp/1.1.1.1/53\"' >/dev/null 2>&1" && mal "mongo SALE a internet" || ok "mongo no tiene salida a internet"
rsh "cd ~/$REMOTE_DIR && docker compose exec -T backend curl -s --max-time 4 -o /dev/null https://example.com" && mal "el backend SALE a internet" || ok "el backend no tiene salida a internet"
rsh "docker port ferimenty-backend-1 2>/dev/null | grep -q ." && mal "el backend publica puertos" || ok "el backend no publica ningún puerto"
[ "$fallos" -eq 0 ] && echo "TODO CORRECTO" || { echo "$fallos comprobación(es) fallaron"; exit 1; }
