#!/usr/bin/env bash
# Mac -> servidor. Genera el sitio estático y copia lo necesario. NO compila nada y no toca .env ni certs/.
set -euo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/common.sh"
cd "$ROOT"
echo "== Generando el sitio estático"
node web/scripts/build.mjs
for t in web/tests/links.mjs web/tests/csp.mjs; do node "$t" >/dev/null && echo "ok: $t"; done
echo "== Copiando a $FERIMENTY_SERVER:~/$REMOTE_DIR"
rsh "mkdir -p ~/$REMOTE_DIR/site ~/$REMOTE_DIR/src"
RS=(rsync -az --delete -e "ssh ${SSH_OPTS[*]}")
"${RS[@]}" --exclude '.env' --exclude 'certs' --exclude 'site' --exclude 'src' deploy/server/ "$FERIMENTY_SERVER:~/$REMOTE_DIR/"
"${RS[@]}" web/public/ "$FERIMENTY_SERVER:~/$REMOTE_DIR/site/"
# Solo lo que hace falta para compilar Cloud (espacio de trabajo de Cargo).
for f in Cargo.toml Cargo.lock rust-toolchain.toml; do
  rsync -az -e "ssh ${SSH_OPTS[*]}" "$f" "$FERIMENTY_SERVER:~/$REMOTE_DIR/src/"
done
for d in crates docs; do
  rsync -az --delete --exclude target -e "ssh ${SSH_OPTS[*]}" "$d/" "$FERIMENTY_SERVER:~/$REMOTE_DIR/src/$d/"
done
rsync -az --delete -e "ssh ${SSH_OPTS[*]}" deploy/profiles/ "$FERIMENTY_SERVER:~/$REMOTE_DIR/src/deploy/profiles/"
rsh "chmod +x ~/$REMOTE_DIR/*.sh && cd ~/$REMOTE_DIR && ./bootstrap.sh $FERIMENTY_DOMAIN"
echo "== Sincronizado. Siguiente: ./build.sh (compila Cloud en el servidor: carga pesada) y luego ./up.sh"
