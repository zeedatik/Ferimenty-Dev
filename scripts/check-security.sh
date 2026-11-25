#!/usr/bin/env bash
# Pruebas de regresión de seguridad de entradas (docs/contratos/SEGURIDAD-ENTRADAS.md, ENT-1 a ENT-3).
# Falla ante cualquier regresión. Sin Ollama ni red. Con FERIMENTY_IT_MEDIA=1 añade Chromium real.
#   scripts/check-security.sh            # rápido: unitarias, caja negra HTTP/MCP, front, guardas estáticas
#   FERIMENTY_IT_MEDIA=1 scripts/check-security.sh   # y HTML hostil renderizado en Chromium real
# CARGO_TARGET_DIR y JOBS se respetan (por defecto JOBS=2).
set -euo pipefail

cd "$(dirname "$0")/.."
export PATH="/opt/homebrew/opt/rustup/bin:/opt/homebrew/bin:$PATH"
JOBS="${JOBS:-2}"
step() { printf '\n==> %s\n' "$*"; }
fail() { printf 'FALLO de seguridad: %s\n' "$*" >&2; exit 1; }

step "guardas estáticas"
# ENT-2: Chromium no lanza la bandera de lectura de archivos (solo la nombran pruebas de control).
if grep -rn -- '--allow-file-access' crates --include='*.rs' | grep -v '/tests/'; then
  fail "Chromium vuelve a lanzarse con --allow-file-access-from-files"
fi
# La CSP de la escena nunca autoriza scripts en línea sin hash ni eval.
if grep -rn "script-src 'unsafe" crates --include='*.rs' | grep -v '/tests/'; then
  fail "script-src con unsafe-inline/unsafe-eval en el HTML de escena"
fi
# IN-06: ningún proceso se lanza a través de un shell.
if grep -rnE 'Command::new\("(sh|bash|zsh|cmd|cmd\.exe|powershell)"\)|\.arg\("-c"\)' crates --include='*.rs' | grep -v '/tests/'; then
  fail "se lanza un proceso con shell"
fi
# IN-03: el front no interpreta HTML (también lo comprueba front/tests/contract.mjs).
if grep -rnE '\.(inner|outer)HTML|insertAdjacentHTML|document\.write' front/js; then
  fail "el front asigna HTML"
fi

step "dominio: validación central, CSP"
cargo test -j "$JOBS" --locked -p ferimenty-domain --lib -- logic::input logic::csp

step "casos de uso: ENT-1 sobre los servicios (los usan HTTP, MCP y CLI)"
cargo test -j "$JOBS" --locked -p ferimenty-app --test security_inputs

step "HTML de escena: escapes, CSP, campos de texto libre con cargas"
cargo test -j "$JOBS" --locked -p ferimenty-scene --test security
cargo test -j "$JOBS" --locked -p ferimenty-render-plan

step "SQLite, archivos, say (con binarios falsos), HTTP"
cargo test -j "$JOBS" --locked -p ferimenty-adapter-sqlite --test conformance sql_injection
cargo test -j "$JOBS" --locked -p ferimenty-adapter-fs --test conformance hostile
cargo test -j "$JOBS" --locked -p ferimenty-adapter-tts-say --test security
cargo test -j "$JOBS" --locked -p ferimenty-adapter-http --test routes

step "front: textContent, on* solo como función, URLs"
node front/tests/security.mjs
node front/tests/contract.mjs

step "caja negra: binario real por HTTP y MCP stdio (perfil fake)"
cargo build -j "$JOBS" --locked -p ferimenty
bin="${CARGO_TARGET_DIR:-target}/debug/ferimenty"
node scripts/security-http.mjs --bin "$bin"

if [ "${FERIMENTY_IT_MEDIA:-0}" = 1 ]; then
  step "Chromium real: ninguna carga ejecuta JS ni lee archivos locales"
  cargo test -j "$JOBS" --locked -p ferimenty --test security_media -- --ignored --test-threads=1
else
  echo
  echo "(se omite Chromium real; usa FERIMENTY_IT_MEDIA=1 para incluirlo)"
fi

printf '\ncheck-security.sh OK\n'
