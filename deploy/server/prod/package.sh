#!/usr/bin/env bash
# Empaqueta el sitio generado, Compose y el contexto de compilación. Los secretos se crean en el destino.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
cd "$root"
node web/scripts/build.mjs
node web/tests/links.mjs
node web/tests/csp.mjs
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
name=ferimenty-cloud-prod
dest="$work/$name"
mkdir -p "$dest/src/deploy/server" "$dest/site" releases/Web
for file in compose.yaml bootstrap.sh up.sh check.sh mongo-start.sh mongo-init.js nginx.conf seguridad.conf README.md; do
  cp "$here/$file" "$dest/"
done
cp -R "$here/proxy" "$dest/"
cp Cargo.toml Cargo.lock rust-toolchain.toml "$dest/src/"
cp deploy/server/Dockerfile.cloud "$dest/src/deploy/server/"
rsync -a --exclude target --exclude .env --exclude .DS_Store crates/ "$dest/src/crates/"
rsync -a deploy/profiles/ "$dest/src/deploy/profiles/"
mkdir -p "$dest/src/docs"
cp docs/02-playbook-escenas-png.md "$dest/src/docs/"
rsync -a --exclude .DS_Store web/public/ "$dest/site/"
tar -czf "$work/$name.tar.gz" -C "$work" "$name"
mv "$work/$name.tar.gz" "releases/Web/$name.tar.gz"
(cd releases/Web && shasum -a 256 "$name.tar.gz" > "$name.tar.gz.sha256")
