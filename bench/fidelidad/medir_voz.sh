#!/bin/bash
# Mide si el escritor local pone marcas de voz inventadas: solo el guion de cada idea, con o sin formato de voz.
# Uso, desde la raíz: bench/fidelidad/medir_voz.sh ARM MODO FIXTURE CASO...   (MODO: narrador | personajes | ninguno)
set -u
arm=$1; modo=$2; fixture=$3; shift 3
bin=${FERIMENTY_PRUEBA_BIN:-$HOME/.cache/ferimenty-f02/ferimenty}
dest=pruebas/voz/$arm
mkdir -p "$dest"
for caso in "$@"; do
  until mkdir "$HOME/.cache/ferimenty-bench.lock" 2>/dev/null; do sleep 30; done
  start=$(date -u +%H:%M:%S)
  mkdir -p "$dest/$caso"
  FERIMENTY_PRUEBA_HASTA=guion FERIMENTY_PRUEBA_MODO_VOZ="$modo" FERIMENTY_PRUEBA_IDEAS=1 FERIMENTY_PRUEBA_CASO="$caso" \
    FERIMENTY_PRUEBA_ESFUERZO=low FERIMENTY_PRUEBA_BIN="$bin" FERIMENTY_PRUEBA_PERFIL=pruebas/ideas-a-imagen/dev-mac-say.toml \
    FERIMENTY_PRUEBA_IDEAS_FIXTURE="$fixture" python3 -u scripts/e2e-ideas-inedito.py > "$dest/$caso/salida.log" 2>&1
  code=$?
  ollama stop --all >/dev/null 2>&1; rmdir "$HOME/.cache/ferimenty-bench.lock"
  echo "$arm $caso salida=$code $start-$(date -u +%H:%M:%S)" | tee -a "$dest/resumen.log"
done
