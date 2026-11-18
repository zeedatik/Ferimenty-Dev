#!/usr/bin/env bash
# Copia el kit de marca Zeedatik al front. No edites a mano lo copiado:
# vuelve a ejecutar este script. `_referencia/` no esta versionado, asi que la copia SI se versiona.
# Uso: front/scripts/sync-brand.sh [ruta-al-kit]
set -euo pipefail

KIT="${1:-${ZEEDATIK_KIT:-/Users/luisran/Documents/ferimenty/_referencia/marca/Zeedatik-kit-de-marca}}"
FRONT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

[ -d "$KIT" ] || { echo "No existe el kit de marca: $KIT" >&2; exit 1; }

mkdir -p "$FRONT/css" "$FRONT/assets/fonts" "$FRONT/assets/logos" "$FRONT/assets/favicons"

cp "$KIT/css/tokens.css" "$FRONT/css/tokens.css"
cp "$KIT/css/base.css"   "$FRONT/css/base.css"
cp "$KIT"/fuente/*       "$FRONT/assets/fonts/"
cp "$KIT"/logos/*.svg    "$FRONT/assets/logos/"
cp "$KIT"/favicons-og/favicon.svg "$KIT"/favicons-og/favicon-32.png \
   "$KIT"/favicons-og/apple-touch-icon.png "$FRONT/assets/favicons/"

# Los tokens ya apuntan a /assets/fonts/...; se comprueba en vez de reescribir.
grep -q 'url("/assets/fonts/inter-variable-latin.woff2")' "$FRONT/css/tokens.css" \
  || { echo "tokens.css: la ruta de la fuente no coincide con /assets/fonts/" >&2; exit 1; }

echo "Marca sincronizada desde $KIT"
