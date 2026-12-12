#!/usr/bin/env bash
# Instala (o actualiza) Ferimenty.app SIN cortar lo que ya está corriendo.
#
# Una IA conectada (Codex, Claude Code, Claude Desktop) lanza `ferimenty mcp-stdio` desde esta misma ruta: si la app
# se borra, se mata con pkill o la ruta queda vacía un instante, esa conexión se pierde en pleno trabajo. Por eso:
#   1. la copia nueva se prepara al lado, en el mismo volumen;
#   2. se intercambia de forma atómica con renamex_np(RENAME_SWAP): la ruta nunca queda vacía;
#   3. a los procesos en marcha no se les envía ninguna señal: siguen con el código anterior hasta que se reinicien;
#   4. la versión anterior se conserva oculta hasta que ningún proceso la use, y entonces se borra.
#
# Uso: install-app.sh RUTA/Ferimenty.app [/Applications]
set -euo pipefail
src="${1:?uso: install-app.sh RUTA/Ferimenty.app [carpeta destino]}"
dest_dir="${2:-/Applications}"
name="$(basename "$src")"
dest="$dest_dir/$name"
staging="$dest_dir/.${name%.app}-nuevo.app"
previous="$dest_dir/.${name%.app}-anterior.app"

[ -d "$src/Contents" ] || { echo "no es una app: $src" >&2; exit 1; }

# Restos de actualizaciones anteriores: se borran solo si nadie los está usando.
remove_if_unused() {
  local old="$1"
  [ -e "$old" ] || return 0
  if [ -n "$(lsof -t +D "$old" 2>/dev/null || true)" ]; then
    echo "se conserva $(basename "$old"): todavía lo usa un proceso en marcha"
  else
    rm -rf "$old"
  fi
}
remove_if_unused "$previous"
[ -e "$previous" ] && previous="$dest_dir/.${name%.app}-anterior-$(date +%s).app"

rm -rf "$staging"
ditto "$src" "$staging"

if [ -d "$dest" ]; then
  python3 - "$staging" "$dest" <<'PY'
import ctypes, sys
libc = ctypes.CDLL("libc.dylib", use_errno=True)
RENAME_SWAP = 0x2
if libc.renamex_np(sys.argv[1].encode(), sys.argv[2].encode(), RENAME_SWAP) != 0:
    err = ctypes.get_errno()
    sys.exit(f"no se pudo intercambiar la app (errno {err})")
PY
  mv "$staging" "$previous"       # tras el intercambio, `staging` contiene la versión anterior
  remove_if_unused "$previous"
else
  mv "$staging" "$dest"
fi
echo "instalada: $dest (los procesos en marcha no se tocaron)"
