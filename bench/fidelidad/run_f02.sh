#!/bin/bash
# Corrida de F0.2 (12 sujetos nuevos) por brazo: `off` (todas las banderas apagadas) u `on` (pila de fidelidad).
# Uso, desde la raíz: bench/fidelidad/run_f02.sh ARM CASO... ; salida en pruebas/fidelidad-f02/ARM/CASO/.
# Toma el candado ~/.cache/ferimenty-bench.lock por caso y comprueba que `ollama ps` quede vacío.
set -u
arm=$1; shift
bin=${FERIMENTY_PRUEBA_BIN:-$HOME/.cache/ferimenty-f02/ferimenty}
set_name=${SET:-f02}
fixture=${FIXTURE:-bench/fidelidad/fixtures/f02-sujetos-nuevos.json}
dest=pruebas/fidelidad-$set_name/$arm
mkdir -p "$dest"
flags=()
case "$arm" in on*) ;; *) arm_off=1;; esac
if [ -z "${arm_off:-}" ]; then
  flags=(FERIMENTY_SCENE_PROMPT_V2=1 FERIMENTY_SCENE_DRAWER_V2=1 FERIMENTY_SCENE_FACT_SHEET=1
    FERIMENTY_SCENE_SEQUENCE_CONTEXT=1 FERIMENTY_SCENE_SUBJECT_CLASS=1 FERIMENTY_SCENE_CLASS_TEMPLATES=1
    FERIMENTY_SCENE_SUBJECT_GUARD=1 FERIMENTY_SCENE_REPEAT_GUARD=1 FERIMENTY_SCRIPT_KEEP_SUBJECT=1)
fi
for caso in "$@"; do
  until mkdir "$HOME/.cache/ferimenty-bench.lock" 2>/dev/null; do sleep 30; done
  start=$(date -u +%H:%M:%S)
  mkdir -p "$dest/$caso"
  env ${flags[@]+"${flags[@]}"} FERIMENTY_LLM_TRACE="$dest/$caso/traza" FERIMENTY_PRUEBA_IDEAS=1 FERIMENTY_PRUEBA_CASO="$caso" \
    FERIMENTY_PRUEBA_ESFUERZO=low FERIMENTY_PRUEBA_BIN="$bin" \
    FERIMENTY_PRUEBA_PERFIL=pruebas/ideas-a-imagen/dev-mac-say.toml \
    FERIMENTY_PRUEBA_IDEAS_FIXTURE="$fixture" \
    python3 -u scripts/e2e-ideas-inedito.py > "$dest/$caso/salida.log" 2>&1
  code=$?
  ollama stop --all >/dev/null 2>&1; rmdir "$HOME/.cache/ferimenty-bench.lock"
  echo "$arm $caso salida=$code $start-$(date -u +%H:%M:%S) ollama_ps=$(ollama ps | tail -n +2 | wc -l)" | tee -a "$dest/resumen.log"
done
