# Contrato v12. Composición de las escenas: jerarquía, planos, cuerpo entero y plantillas de información

Cambio aditivo (proceso de docs/14 §4.4). `CONTRACT_VERSION` pasa de 11 (motor de render animado, [CAMBIO-11](CAMBIO-11.md)) a 12. Continúa [CAMBIO-10](CAMBIO-10.md) y el plan de [ESCENAS-FIDELIDAD](ESCENAS-FIDELIDAD.md). No cambia el modelo (Qwen3-4B instruct). Compatible con proyectos v4 a v11: ninguna spec antigua cambia de dibujo ni de hash.

## Problema

Con v10 el catálogo ya dibuja atuendos, poses, fondos y props, pero en el lienzo 9:16 el personaje ocupaba cerca del 25 % del alto y quedaba arriba, la mitad inferior estaba vacía, todas las caras eran un busto de ojos cerrados o neutros, «tres pasos» quedaba casi vacío, el tercer personaje no se dibujaba, el respaldo era la célula genérica y el fondo de la memoria se imponía a escenas que no tenían que ver con el lugar. HyperFrames lo resume así: «un objeto pequeño en medio de un cuadro vacío nunca es un plano» (`spec.md`, «Composition numbers»).

## Decisiones

- **La composición es un dato de la spec y Rust la decide.** Un 4B no coloca bien un plano; Rust lo hace de forma determinista a partir del plano pedido por la dirección (`visual_action.shot`), el reparto, la escena anterior, la emoción del beat y la forma de la información. El modelo sigue eligiendo personajes, poses, expresión, props y título.
- **Tres escalas de plano realmente distintas** (vertical): `general` (cuerpo entero, cabeza de ≈ 0,46 del ancho de lado, suelo y entorno visibles), `medio` (cabeza de ≈ 0,64 del ancho, cuerpo hasta los pies) y `primer-plano` (≈ 0,92 del ancho, el torso sale por abajo). El héroe llena siempre al menos el 40 % del alto del campo o del ancho; el torso, las piernas, el suelo y la sombra usan el espacio bajo la zona segura.
- **Campo y zona segura.** El campo es lo que queda bajo el título hasta el borde inferior del lienzo; lo esencial (cabeza y cara) va dentro de la zona segura del estilo (74 % del alto en vertical, ahí cae el subtítulo) y el resto es decoración. Anclajes: `center`, `center-low`, `third-left`, `third-right`.
- **Cuerpo entero.** Cuatro posturas (`parado`, `zancada`, `guardia`, `agachado`) con torso y piernas; los brazos de las poses cuelgan de los hombros. Rust las asigna según la pose (`guardia`→`guardia`, `marcha`/`corre`/`entrando`→`zancada`, `cubre-oidos`/`slump`→`agachado`, resto `parado`). Sin `composition` sigue el busto de v1 a v11.
- **Expresiones.** Cuatro nuevas con ojos abiertos (`determined`, `scared`, `joy`, `doubt`) y `calm` pasa de ojos cerrados a ojos abiertos con párpado relajado. Rust sustituye `neutral`/`calm` por la expresión que piden la emoción del beat y palabras de la narración (miedo, combatir, duda, alegría, sorpresa).
- **Plantillas nuevas (4):** `flow-steps` (2 a 4 pasos numerados con icono y rótulo, pista de progreso), `data-figures` («N de cada M»: cifra grande y rejilla con N figuras resaltadas y el resto atenuado), `compare-split` (dos paneles con personaje y rótulo, «VS» en medio) y `trio-group` (tres personajes, héroe al centro). Rust elige la plantilla de información por la forma (`pasos`, «N de cada M» en la narración o en `data_point`, `comparacion`/`antes-despues` con dos personajes) y deriva `panels` o `figures` de la narración («Primero…, después… y por último…»).
- **Hasta 3 personajes** (`maxItems` 3, `BriefLimits.max_cast` 3, el segmentador acepta 3 presentes).
- **Fondo solo si el lugar es del reparto.** Orden: dirección, lugar que nombra la narración y, al final, el lugar de la memoria **solo si** la escena muestra a algún personaje propio de ese lugar (`backdrops.<id>.native_cast`). Un sabio con un libro ya no queda dentro del cuerpo (N05, N09). Sin fondo ambiental se dibuja un suelo con sombra.
- **Respaldo ilustrado.** Si se agotan los intentos, el respaldo ya no es la célula genérica: usa el sujeto de la acción visual, el reparto del beat, su atuendo y pose, los props que la narración nombra y el fondo de la dirección, compuesto con el mismo motor. Si no valida, queda la plantilla genérica.
- **Validación en Rust (avisos, no errores):** `hero_too_small` (héroe bajo el 40 % del alto y del ancho), `empty_quadrant` (un cuadrante del campo con más del 62 % vacío), `composition_repeats` (mismo plano y anclaje que la escena anterior). Autoajuste: `compose` sube el plano si el héroe es pequeño, añade suelo o centra si queda vacío, y el `autofix` baja el plano si el héroe se sale de la zona segura. Las métricas viajan en `report.metrics.composition` (`hero_h_pct`, `hero_w_pct`, `hero_area_pct`, `max_empty_pct`).

## Dominio (todo con `serde(default)`, omitido si está vacío)

| Tipo | Cambio |
| --- | --- |
| `SceneSpec.composition` | `{shot: general\|medio\|primer-plano, anchor: center\|center-low\|third-left\|third-right, floor: bool}` |
| `CastMember.body` | `parado`, `zancada`, `guardia`, `agachado`; un id desconocido es `unknown_asset` y el `autofix` lo quita |
| `SceneSpec.panels` | `[{label ≤ 28, icon?}]`, hasta 4; los pasos de `flow-steps` o los 2 paneles de `compare-split` |
| `SceneSpec.figures` | `{total 2..12, highlighted, icon}`; el icono es un personaje o un prop |
| `SceneSpec.motion` | Parámetros para el render animado y FFmpeg (ver abajo). Solo datos |
| `Template` | `flow-steps`, `data-figures`, `compare-split`, `trio-group` |

### Micro-movimiento (`SceneSpec.motion`, sin implementar aquí)

Cifras de HyperFrames (`motion.md`): un movimiento héroe por plano, los secundarios recorren el 50 a 70 % y arrancan 100 a 200 ms después, las entradas aterrizan lento.

| Campo | Rango | Uso |
| --- | --- | --- |
| `entry` | `none`, `fade`, `pop`, `slide-up`, `slide-left`, `slide-right` | entrada del héroe |
| `entry_ms` | 200 a 800 | duración de la entrada (Rust pone 450) |
| `stagger_ms` | 0 a 200 | retraso entre elementos (150) |
| `secondary_scale` | 0,5 a 0,7 | recorrido relativo de los secundarios (0,6) |
| `emphasis` | `{target: hero\|title\|cast.N\|props.N, kind: none\|pulse\|pop\|shake, at: 0..1}` | un énfasis por la emoción (tensión: `shake`, revelación: `pop`, humor: `pulse`) |
| `zoom` | `{from, to ∈ [1.0, 1.25], target}` | zoom hacia el héroe: general 1,00→1,05; medio y primer plano 1,00→1,08 |

Rust los deriva por plano, fase y emoción (`composition::motion_for`). El motor animado de v11 (`motion_for_spec`) puede leerlos; mientras no lo haga, el render sigue como en v11.

## Compatibilidad con v4 a v11

Sin migración: `composition`, `motion`, `panels`, `figures` y `body` faltan en proyectos antiguos y serde los lee vacíos. Una spec sin `composition` se coloca y se compila exactamente como antes. Cambios de comportamiento: las escenas nuevas llevan plano, cuerpo entero y suelo; las expresiones nuevas están en el catálogo (el hash del brief cambia y las direcciones guardadas quedan `direction_stale`); el esquema JSON admite hasta 3 personajes, 4 plantillas más y los campos nuevos. Un binario v11 rechazaría una spec v12 con los campos nuevos (`deny_unknown_fields`).

## Verificación

```sh
cargo test -j2 --locked -p ferimenty-scene --test composition   # tamaño del héroe, planos, trío, plantillas, expresiones
cargo test -j2 --locked --workspace
cargo run -j2 -p ferimenty-scene --example hoja -- SPECS OUT bench/fidelidad/narraciones.json --compose   # HTML y métricas por cajas
python3 -I bench/fidelidad/composicion.py DIR_PNG   # métrica sobre el PNG
```

Mediciones, entorno y lectura visual: [ESCENAS-FIDELIDAD](ESCENAS-FIDELIDAD.md#estado-v12-composición).

## Pendiente

Ver la sección de estado de ESCENAS-FIDELIDAD (qué quedó parcial).
