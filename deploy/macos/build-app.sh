#!/usr/bin/env bash
# Ensambla un .app local arm64 con launcher, backend Rust y front del checkout.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"
# Desde Finder o un lanzador el PATH no trae cargo.
PATH="$PATH:$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:/opt/homebrew/bin:/usr/local/bin"
# Sin el entorno de la terminal se usa igualmente la carpeta compartida, si existe.
if [ -z "${CARGO_TARGET_DIR:-}" ] && [ -d "$HOME/.cache/cargo-target" ]; then
  export CARGO_TARGET_DIR="$HOME/.cache/cargo-target"
fi
target_dir() {
  cargo metadata --no-deps --offline --format-version 1 |
    sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p'
}
out="$root/target/macos/Ferimenty.app"
bin=""
engine=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --out) out="${2:?Falta la ruta después de --out}"; shift 2 ;;
    --bin) bin="${2:?Falta la ruta después de --bin}"; shift 2 ;;
    --engine-3d) engine="${2:?Falta la ruta después de --engine-3d}"; shift 2 ;;
    --help) echo "Uso: $0 [--out RUTA.app] [--bin BINARIO_ARM64] [--engine-3d MOTOR_ARM64]"; exit 0 ;;
    *) echo "Opción desconocida: $1" >&2; exit 2 ;;
  esac
done
if [ "$(uname -s)" != Darwin ] || [ "$(uname -m)" != arm64 ]; then
  echo "Ejecuta la construcción en macOS con Apple Silicon." >&2
  exit 1
fi
case "$out" in *.app) ;; *) echo "--out debe terminar en .app" >&2; exit 2 ;; esac
mkdir -p -- "$(dirname -- "$out")"
out="$(cd "$(dirname -- "$out")" && pwd)/$(basename -- "$out")"
[ ! -e "$out" ] || { echo "La salida ya existe: $out" >&2; exit 1; }

if [ -z "$bin" ]; then
  cargo build --locked --release -p ferimenty
  bin="$(target_dir)/release/ferimenty"
fi
if [ -z "$engine" ]; then
  cargo build --locked --release --manifest-path tools/ferimenty-3d/Cargo.toml
  engine="$(cd tools/ferimenty-3d && target_dir)/release/ferimenty-3d"
fi
if [ ! -x "$engine" ] || ! /usr/bin/lipo "$engine" -verify_arch arm64; then
  echo "Se requiere el motor 3D arm64: $engine" >&2
  exit 1
fi
if [ ! -x "$bin" ] || ! /usr/bin/lipo "$bin" -verify_arch arm64; then
  echo "Se requiere un binario Ferimenty arm64: $bin" >&2
  exit 1
fi
version="$("$bin" version | awk '$1 == "ferimenty" { print $2; exit }')"
[ -n "$version" ] || { echo "No se pudo leer la versión de Ferimenty." >&2; exit 1; }

staging="$(mktemp -d "$(dirname -- "$out")/.ferimenty-assembly.XXXXXXXX")"
trap 'rm -rf -- "$staging"' EXIT
bundle="$staging/Ferimenty.app/Contents"
resources="$bundle/Resources"
mkdir -p "$bundle/MacOS" "$resources/front"
cp deploy/macos/Info.plist "$bundle/Info.plist"
/usr/bin/plutil -replace CFBundleShortVersionString -string "$version" "$bundle/Info.plist"
/usr/bin/plutil -replace CFBundleVersion -string "$version" "$bundle/Info.plist"
if [ -n "${FERIMENTY_UPDATES_ORIGIN:-}" ] || [ -n "${FERIMENTY_UPDATES_PUBLIC_KEY:-}" ]; then
  : "${FERIMENTY_UPDATES_ORIGIN:?Falta el origen HTTPS para actualizaciones}"
  : "${FERIMENTY_UPDATES_PUBLIC_KEY:?Falta la clave pública Ed25519 en base64}"
  /usr/bin/plutil -insert FerimentyUpdatesOrigin -string "$FERIMENTY_UPDATES_ORIGIN" "$bundle/Info.plist"
  /usr/bin/plutil -insert FerimentyUpdatesKey -string "$FERIMENTY_UPDATES_PUBLIC_KEY" "$bundle/Info.plist"
fi
/usr/bin/plutil -lint "$bundle/Info.plist"
xcrun swiftc -swift-version 5 -parse-as-library -O -target arm64-apple-macosx14.0 \
  deploy/macos/Launcher.swift deploy/macos/Update.swift -o "$bundle/MacOS/Ferimenty"
install -m 0644 deploy/macos/Ferimenty.icns "$resources/Ferimenty.icns"
install -m 0755 "$bin" "$resources/ferimenty"
# El motor va junto al binario: `engine_3d = "auto"` lo busca ahí.
install -m 0755 "$engine" "$resources/ferimenty-3d"
python3 tools/ferimenty-3d/package-mac.py --notices "$resources/licencias-3d"
install -m 0644 deploy/profiles/dev-mac.toml "$resources/perfil-macos.toml"
cp front/index.html front/proyecto.html front/editor.html front/arranque.html front/configuracion.html "$resources/front"
cp -R front/assets front/css front/js front/legal "$resources/front"
mkdir -- "$out"
if ! mv "$bundle" "$out/Contents"; then
  rmdir "$out"
  exit 1
fi
printf 'Ferimenty.app: %s\n' "$out"
