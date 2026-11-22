#!/bin/sh
# Copia (solo lectura en el origen) lo necesario del kit de marca Zeedatik a web/public.
# Uso: web/scripts/sync-brand.sh [ruta-del-kit]
set -eu
KIT="${1:-/Users/luisran/Documents/ferimenty/_referencia/marca/Zeedatik-kit-de-marca}"
HERE="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$HERE/public"
[ -d "$KIT" ] || { echo "No existe el kit de marca: $KIT" >&2; exit 1; }
mkdir -p "$OUT/css" "$OUT/assets/fonts" "$OUT/assets/brand"
cp "$KIT/css/tokens.css" "$OUT/css/tokens.css"
cp "$KIT/css/base.css" "$OUT/css/base.css"
cp "$KIT/fuente/inter-variable-latin.woff2" "$KIT/fuente/OFL-Inter.txt" "$OUT/assets/fonts/"
# Logo Zeedatik para el pie (fondo claro) y recursos provisionales (Ferimenty aun no tiene logo: PENDIENTE-LOGO)
cp "$KIT/logos/Zeedatik-logo-claro.svg" "$OUT/assets/brand/"
cp "$KIT/favicons-og/favicon.svg" "$KIT/favicons-og/favicon-32.png" "$KIT/favicons-og/apple-touch-icon.png" "$KIT/favicons-og/og-image.png" "$OUT/assets/brand/"
echo "OK: marca sincronizada en $OUT"
