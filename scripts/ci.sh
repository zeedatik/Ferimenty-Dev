#!/usr/bin/env bash
# CI local de Ferimenty (docs/14 §5.2). Corre en la Mac y luego en cualquier CI.
# Memoria limitada (8 GB): JOBS controla el paralelismo de cargo (por defecto 4).
set -euo pipefail

cd "$(dirname "$0")/.."
export PATH="/opt/homebrew/opt/rustup/bin:/opt/homebrew/bin:$PATH"
JOBS="${JOBS:-4}"

step() { printf '\n==> %s\n' "$*"; }

step "cargo fmt --check"
cargo fmt --all -- --check

step "cargo clippy (-D warnings)"
cargo clippy --locked -j "$JOBS" --workspace --all-targets -- -D warnings

step "cargo test --workspace (perfil fake: sin herramientas externas)"
cargo test --locked -j "$JOBS" --workspace

step "IOP-1 (Node.js y vectores Rust del workspace)"
node --test services/cloud/test/interop.test.mjs
git diff --exit-code HEAD -- crates/ferimenty-licensing/tests/vectors

step "cargo deny check"
if cargo deny --version >/dev/null 2>&1; then
  cargo deny check
else
  echo "AVISO: cargo-deny no está instalado; se omite. Instálalo con: brew install cargo-deny" >&2
  [ "${REQUIRE_DENY:-0}" = "1" ] && exit 1
fi

step "copia y reapertura de proyectos en perfiles temporales"
python3 -I scripts/tests/test_copy_project.py

step "seguridad de entradas (ENT-1 a ENT-3; FERIMENTY_IT_MEDIA=1 añade Chromium real)"
JOBS="$JOBS" scripts/check-security.sh

step "documentación (enlaces y anclas de todos los .md, e índice de docs/ y docs/contratos/)"
python3 -I scripts/check-doc-links.py

if [ -x scripts/e2e.sh ]; then
  step "e2e (perfil fake)"
  scripts/e2e.sh --profile fake
  scripts/e2e.sh --profile fake --scene-authoring single
else
  echo "(scripts/e2e.sh aún no existe: llega en N5/N8)"
fi

# Opcionales: FERIMENTY_IT_MEDIA=1 cargo test --workspace -- --ignored ; FERIMENTY_IT_OLLAMA=1 ...
printf '\nci.sh OK\n'
