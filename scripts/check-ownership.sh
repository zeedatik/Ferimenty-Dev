#!/usr/bin/env bash
# Uso: scripts/check-ownership.sh <slice A..K> [base-ref]   (docs/14 §4.1 y §4.3)
# Lista los archivos modificados respecto a base-ref (def. main, incluye el árbol de trabajo y los
# no versionados) y falla si alguno no pertenece al slice. Cargo.lock lo pueden tocar todos.
set -euo pipefail
set -f  # los patrones se comparan como texto, no se expanden
cd "$(dirname "$0")/.."

slice="${1:-}"; base="${2:-main}"
[ -n "$slice" ] || { echo "uso: $0 <A..K> [base-ref]" >&2; exit 2; }

patterns_for() {
  case "$1" in
    A) echo "Cargo.toml rust-toolchain.toml deny.toml clippy.toml rustfmt.toml .gitignore \
crates/ferimenty-ports/* crates/ferimenty-domain/src/model/* crates/ferimenty-domain/src/error.rs \
crates/ferimenty-domain/src/events.rs crates/ferimenty-domain/src/lib.rs \
crates/ferimenty-domain/Cargo.toml crates/ferimenty-config/* crates/ferimenty/* \
crates/ferimenty-testkit/tests/arch.rs crates/*/Cargo.toml scripts/* deploy/* \
docs/14-* docs/contratos/* docs/README.md" ;;
    B) echo "crates/ferimenty-domain/src/logic/* crates/ferimenty-domain/tests/*" ;;
    C) echo "crates/ferimenty-scene/* crates/ferimenty-playbook/src/* \
crates/ferimenty-playbook/assets/schemas/* crates/ferimenty-playbook/assets/templates/* \
crates/ferimenty-playbook/assets/styles/* crates/ferimenty-playbook/assets/symbols/* \
crates/ferimenty-playbook/assets/examples/* crates/ferimenty-playbook/assets/anti-patterns/* \
crates/ferimenty-playbook/Cargo.toml" ;;
    D) echo "crates/ferimenty-render-plan/* crates/ferimenty-adapter-ffmpeg/* crates/ferimenty-adapter-align-proportional/*" ;;
    E) echo "crates/ferimenty-adapter-sqlite/* crates/ferimenty-adapter-fs/*" ;;
    F) echo "crates/ferimenty-app/* crates/ferimenty-testkit/src/* crates/ferimenty-testkit/tests/* crates/ferimenty-testkit/Cargo.toml crates/ferimenty-testkit/assets/*" ;;
    G) echo "crates/ferimenty-adapter-llm-ollama/* crates/ferimenty-playbook/assets/prompts/*" ;;
    H) echo "crates/ferimenty-adapter-capture-chromium/* crates/ferimenty-adapter-tts-say/* crates/ferimenty-adapter-tts-http/* tools/tts-sidecar/*" ;;
    I) echo "crates/ferimenty-adapter-http/*" ;;
    J) echo "front/*" ;;
    K) echo "crates/ferimenty-adapter-mcp/*" ;;
    *) echo "slice desconocido: $1" >&2; exit 2 ;;
  esac
}

# F posee testkit/tests/* EXCEPTO arch.rs (de A).
owned() {
  local f="$1" pat
  [ "$f" = "Cargo.lock" ] && return 0
  if [ "$slice" = F ] && [ "$f" = "crates/ferimenty-testkit/tests/arch.rs" ]; then return 1; fi
  for pat in $(patterns_for "$slice"); do
    # shellcheck disable=SC2053
    [[ "$f" == $pat ]] && return 0
  done
  return 1
}

changed=$( { git diff --name-only "$base" -- . 2>/dev/null; git ls-files --others --exclude-standard; } | sort -u )
[ -n "$changed" ] || { echo "sin cambios respecto a $base"; exit 0; }

bad=0
while IFS= read -r f; do
  if owned "$f"; then echo "  ok   $f"; else echo "  AJENO $f"; bad=1; fi
done <<< "$changed"

if [ "$bad" = 1 ]; then
  echo "check-ownership: el slice $slice toca archivos que no posee (docs/14 §4.1). Pide el cambio con §4.4." >&2
  exit 1
fi
echo "check-ownership: slice $slice OK"
