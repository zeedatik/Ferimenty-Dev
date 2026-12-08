#!/bin/bash
# Espera a que termine la cola de F0.2 y repite una vez los casos con salida distinta de 0.
set -u
while ! grep -q "COLA TERMINADA" /tmp/claude-501/cola.log 2>/dev/null; do sleep 60; done
for arm in on-a off on-b; do
  log=pruebas/fidelidad-f02/$arm/resumen.log
  [ -f "$log" ] || continue
  # el último resultado de cada caso manda
  casos=$(awk '{c[$2]=$3} END{for(k in c) if (c[k]!="salida=0") print k}' "$log")
  [ -n "$casos" ] && bench/fidelidad/run_f02.sh "$arm" $casos
done
echo "REINTENTOS TERMINADOS $(date -u +%H:%M:%S)"
