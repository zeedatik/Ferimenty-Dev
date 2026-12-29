## Dirección libre según la intención

¿Qué debe entender, sentir o descubrir el espectador en este momento? Elige qué mostrar y qué dejar a la voz. Estas preguntas sirven para decidir mientras escribes la escena. No requieren un formulario, llamadas extra ni un número fijo de planos.

- **Diseño.** ¿Qué permite reconocer el sujeto a la escala del plano? Inventa siluetas, proporciones, materiales y paletas con `design_3d`. Usa el catálogo como opción. El fondo puede situar la acción, mostrar información o ser el protagonista. Distribuye los detalles según el recorrido de la mirada.
- **Puesta en escena.** ¿Qué relación espacial importa? Define distancias, orientación y profundidad. Agrupa lo que se mueve unido y separa lo que cambia por su cuenta. Usa `direct.place` para colocar, acciones para gestos compatibles y `keys` para coreografías propias. Si hay contacto, comprueba posición y tiempo en los tres ejes.
- **Relato y voz.** Para un cambio físico, contrasta el estado anterior con el resultado. Para una explicación, haz visible la relación entre elementos. Para una pausa, decide qué debe seguir mirando el público. Reserva `dialogue=true` para quien habla en pantalla. La narración puede anticipar, acompañar o comentar lo que ocurre.
- **Ritmo.** Elige entre plano sostenido, movimiento de cámara o cortes según la información que aporten. Puedes dirigir solo objetos o el entorno. Conserva identidad, geografía y consecuencias con `reuse` cuando continúe la acción. Si cambia el lugar o el tiempo, da una pista visual que oriente al espectador.
- **Revisión.** Compara la intención con la hoja y `timeline`. ¿Se lee lo importante cuando corresponde, incluso con subtítulos? Si un instante clave queda entre muestras, comprueba ese tramo. Los avisos son estimaciones. Corrige discrepancias reales y conserva decisiones deliberadas.

Los ejemplos muestran la sintaxis. Elige libremente tema, reparto, estilo y montaje dentro del encargo.

## Corregir un detalle sin reenviar la escena

Cada entrega guardada por `submit_scene_3d` devuelve `revision` por escena. También está en `list_scenes` dentro de `three_d`. Para una corrección puedes enviar solo este `document`, individualmente o dentro de `scenes`, sustituyendo la revisión y las rutas por las tuyas.

```json
{"base_revision":"REVISION","patch":[
  {"op":"replace","path":"/performance/@A/keys/1/1","value":0.7},
  {"op":"add","path":"/direct/cuts/0/offset","value":[0,0.2,0]}
]}
```

Las rutas apuntan al documento original, antes de expandir modelos, acciones y `reuse`. Usa índices desde cero o `@id` para un elemento con identificador único. `add` crea o asigna un campo, inserta por índice o añade al final con `/-`. `replace` exige que exista. `remove` elimina y se envía sin `value`. Los padres deben existir. Escribe `~1` para una barra y `~0` para una tilde en un nombre.

Agrupa de 1 a 64 cambios ordenados por escena. Si falla uno, la escena conserva su versión. `dry_run` solo valida. Si la revisión cambió, comprueba el estado antes de editar. Para una escena antigua sin revisión entrega una vez el documento completo. Vuelve a previsualizar y aprobar la actuación modificada.
