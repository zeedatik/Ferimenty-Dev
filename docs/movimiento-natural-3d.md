# Movimiento continuo, anticipación y vegetación en Ferimenty 3D

[Dirección por palabra y apoyo de pies · Entrega exprés](direccion-vertical.md)

[Antes y después](../releases/Mac/Rayo-comparativa.mp4) · [Nueva versión](../releases/Mac/Rayo-movimiento.mp4) · [Muestra de cuadros](../pruebas/rayo-movimiento/final.jpg) · [Tomas editables](../releases/Mac/Movimiento-Natural/Rayo-escenas.zip)

## Integración

Compilar conjuntamente el [compilador de dirección](../crates/ferimenty-scene/src/direction_3d.rs), el [muestreo del motor](../tools/ferimenty-3d/src/performance.rs), la [auditoría de contacto](../crates/ferimenty-app/src/scene3d_staging.rs) y el adaptador MCP. Usar el motor incluido en el paquete nuevo. Los motores viejos con deserialización estricta rechazan smooth y gait. Reiniciar el cliente MCP al cambiar de binario. El proyecto original del agente se conserva intacto.

- Una pista manual con smooth=true se interpola mediante curvas cúbicas de Hermite monótonas. El movimiento atraviesa las claves intermedias sin frenar en cada una y se detiene en cambios de sentido. La interpolación anterior sigue disponible al omitir smooth.
- En direct.actions, walk y run calculan pasos según la distancia, orientan el cuerpo con yaw, alternan piernas y brazos opuestos e introducen elevación y contrapeso del torso. El campo gait marca el intervalo de balanceo. El arranque incluye una pequeña preparación. Para enlazar dos tomas usar through=true en la primera y lead=false en la segunda. after permite añadir claves manuales posteriores a until, hasta el límite de 64 claves totales. Ajustar la duración según la velocidad deseada.
- drop mueve una pieza hacia un destino inferior con un pequeño ascenso inicial, aceleración y dos rebotes decrecientes. Dejar holgura encima de la pieza. Es una animación dirigida. No detecta impactos con el suelo.
- direct.garden genera grupos de tres hojas y dos piezas de flor a lo largo del eje X con variación determinista. at fija el centro de la franja y la altura del suelo. Admitidos hasta 24 grupos, respetando el máximo global de 192 nodos. Se heredan mediante reuse.

Ejemplo para una toma que ya tiene nodes, shots y una pista block llamada vera.

```json
{
  "direct": {
    "garden": {"at": [-2, -0.525, -1.3], "width": 11, "count": 13},
    "actions": [
      {"op": "run", "id": "vera", "from": 0, "until": 1,
       "to": [-2.57, -1.05, 0], "yaw": 55, "through": true}
    ]
  }
}
```

## Ensayo controlado de La fuga de Rayo

Mac arm64, motor release y FFmpeg local. Se partió de las cuatro tomas del agente anterior. Se dirigieron manualmente el salto, el gesto previo al pulsador y el momento en que aparece el caracol. La carrera, las plantas y la caída de la reja usan las nuevas operaciones. Los cuatro clips se renderizaron con el CLI RGB24 y se ensamblaron con el ASS original y copia de la pista AAC. [Verificación de duración y audio](../pruebas/rayo-movimiento/verify.log). Las dos versiones tienen 542 cuadros a 30 fps y el mismo hash del audio. [Medición de la mano](../pruebas/rayo-movimiento/metrics.log). Se comprobó proximidad geométrica, sin garantizar ausencia de penetración. Los pies siguen sin una restricción de apoyo continuo.

Reproducción desde la raíz de este Mac con CARGO_TARGET_DIR configurado y la carpeta de la prueba anterior disponible. El script de verificación reemplaza únicamente las dos entregas de esta prueba.

```sh
F="$PWD/pruebas/rayo-movimiento"
cargo build --locked --release --manifest-path tools/ferimenty-3d/Cargo.toml
cp "$CARGO_TARGET_DIR/release/ferimenty-3d" "$F/motor"
(cd "$F" && python3 pilot.py movie && bash verify.sh)
cargo test --locked --release --manifest-path tools/ferimenty-3d/Cargo.toml
PILOTO="$F/contract" cargo test --locked -p ferimenty-scene --lib -- --include-ignored
STAGING_PROJECT="$F/fixture" cargo test --locked -p ferimenty-app --lib staging_project -- --ignored --nocapture
(cd "$F" && python3 smoke.py)
```

El ensayo MCP opera sobre una copia aislada de la base de la prueba del agente. El paquete de desarrollo para Mac no sustituye la aplicación instalada. Pendiente probar en Windows y evaluar otra historia generada desde cero.
