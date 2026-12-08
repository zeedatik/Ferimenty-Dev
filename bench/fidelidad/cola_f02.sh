#!/bin/bash
# Cola nocturna de F0.2: M2 (3 casos) y después la corrida completa: pila encendida, control apagado y repetición.
set -u
todos="pulpo piano robot faro jirafa bicicleta velero avion tortuga mariposa guitarra cohete"
bench/fidelidad/run_f02.sh on2-m2 pulpo piano jirafa
bench/fidelidad/run_f02.sh on-a $todos
bench/fidelidad/run_f02.sh off $todos
bench/fidelidad/run_f02.sh on-b $todos
echo "COLA TERMINADA $(date -u +%H:%M:%S)"
