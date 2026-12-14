#!/usr/bin/env bash
# Levanta (o actualiza) todo el conjunto. Antes comprueba que el puerto 8080 del servidor esté libre.
set -euo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/common.sh"
rsh "cd ~/$REMOTE_DIR && if ss -ltnH 'sport = :8080' | grep -q .; then
      if docker compose ps --status running --services 2>/dev/null | grep -qx frontend; then echo 'el frontend ya está en marcha: se actualiza';
      else echo 'El puerto 8080 está ocupado por otra cosa (¿el proyecto anterior sigue instalado?). Libéralo antes de seguir.' >&2; exit 1; fi
    fi
    docker compose up -d --remove-orphans && docker compose ps"
echo "== En marcha. Comprueba con ./check.sh"
