# Dirección y verificación de acciones 3D

El plan visual y el de movimiento se combinan por escena para la revisión de performance v2. El comprobante depende de los dos planes y del lienzo. Si cambia el plan, hay que volver a revisar la toma. Los proyectos anteriores pueden requerir una revisión nueva. Conservar el flujo 2D existente en los proyectos 2D.

## Contrato del MCP

En plan_scene_motion, añadir staging al mismo nivel que movers y camera. Los nombres son ids de performance o sus alias bind. Una pista de objeto puede estar quieta. Usar el mismo id entre tomas.

```json
{"staging":{"focus":"boton","travel":["vera"],"contacts":[{"actor":"vera","target":"boton"}]}}
```

- **Encuadre.** En detail indicar focus. Si se omite, se intenta usar el primer objeto previsto en movers. Se proyectan los límites de sus piezas con la cámara de cada instante. El centro debe estar entre el 20 y el 80 % de ambos ejes y su extensión visible alcanzar el 28 % del ancho o del alto en al menos 4 de 17 muestras. En otros planos, si hay foco explícito, el mínimo es 7 % y el centro debe permanecer en cuadro durante esas muestras.
- **Recorrido.** En travel declarar quién tiene que cambiar de lugar. También se reconocen algunos verbos de desplazamiento en acciones. Se toman 33 muestras. La distancia entre dos posiciones visibles de la raíz debe alcanzar 0,35 unidades de mundo. Girar brazos o mover la cámara deja la raíz fija.
- **Contacto.** Para cada pareja de contacts se compara la posición de ambas manos del actor block con las cajas locales del objetivo en 65 instantes. La distancia mínima admitida es de hasta 0,12 unidades con la mano en pantalla. El resultado contiene gap y at. Una distancia cero indica intersección o contacto con el volumen aproximado. No garantiza agarre sostenido, oclusión correcta ni colisión exacta con una malla.
- **Revisión.** Inspeccionar staging, visibility_hints y los nueve cuadros de preview_scene_3d. Las pistas de cámara se interpolan linealmente según los pesos de las tomas. Después de confirmar cada documento, consultar list_scenes con audit=true. staging_hints avisa sobre encuadres abiertos que cortan el cuerpo y tres tomas seguidas sin desplazamiento apreciable. Se admiten conversaciones quietas. Revisar el video exportado incluso si no hay avisos.
- **Duración.** Tras la voz, get_illustration_tasks devuelve timing con la duración normal, el objetivo, suggested_speed y la estimación. El cálculo ya incluye el ritmo base de 1,15. El multiplicador admitido de 1 a 1,3 no alarga voces cortas. Las pausas y el redondeo de cuadros pueden cambiar el resultado.

## Integración y reproducción

Compilar juntos dominio, app y MCP. La geometría la sigue renderizando el motor Rust del paquete anterior. [Implementación](../crates/ferimenty-app/src/scene3d_staging.rs) · [Ensayo autónomo](../pruebas/agente-escena/README.md) · Paquete de desarrollo Mac arm64 (paquete ya borrado).

Desde la raíz del repositorio en el Mac de pruebas, con los dos proyectos aislados disponibles, ejecutar los siguientes comandos.

```sh
cargo test --locked -p ferimenty-app -p ferimenty-domain -p ferimenty-adapter-mcp --lib
cargo test --locked -p ferimenty --test scene3d
D="$PWD/pruebas/agente-escena"
P="$PWD/pruebas/agente-3d"
STAGING_PROJECT="$P/data/proyectos/$(cat "$P/project")" STAGING_REJECT=s03 cargo test --locked -p ferimenty-app --lib staging::tests -- --include-ignored --nocapture
STAGING_PROJECT="$D/data/proyectos/$(cat "$D/id")" cargo test --locked -p ferimenty-app --lib staging_project -- --ignored --nocapture
python3 "$D/comprobar_paquete.py"
```

Para otra compilación usar una ruta de salida nueva con deploy/macos/build-app.sh y el binario ferimenty-3d de la entrega. Reiniciar el cliente MCP si sigue conectado al ejecutable antiguo. No se sustituyó la instalación del usuario.
