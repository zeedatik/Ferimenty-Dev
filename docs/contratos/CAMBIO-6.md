# Contrato v6. Presupuesto de PNG y dos planos en un beat

El ajuste existente `nodos_objetivo` (8 a 60, predeterminado 20; desde el [contrato v15](CAMBIO-15.md) va de 3 a 60 y es una cantidad exacta salvo en proyectos anteriores) limita el número de PNG del video nuevo. En CLI se indica con `--nodes` y en MCP con `create_project.target_beats`. La interfaz distingue el máximo, los momentos clave del guion y los PNG de resultado. Los proyectos antiguos se siguen abriendo, incluso si habían generado más beats que su antiguo objetivo. El cambio no borra archivos. Añadir beats o reducir el tope exige respetar las plazas ya asignadas.

El segmentador propone una cantidad de beats entre el tope y dos por debajo. Si supera el tope, reintenta y usa el segmentador por reglas si agota los intentos. La aplicación reserva una plaza por beat y asigna las que sobran en orden narrativo. Una propuesta opcional `visual_split` pide dos acciones visibles distintas en un mismo beat. Indica `after_word` (número de palabras antes del corte, desde uno), `before` y `after`. Quedan al menos cinco palabras a cada lado en la estimación y 1,5 s a cada lado según la alineación del WAV generado. Sin alineación utilizable, la aplicación usa un plano. Cada beat puede ocupar una o dos plazas.

El autor recibe la narración de su plano, su acción anterior o posterior y las mismas anclas aprobadas del beat. Los dos PNG se generan por el compilador y se guardan separados (`sNN.png` y `sNN-after.png`). La segunda escena queda en `visual_split.scene_after`. La etapa de escenas reusa el PNG vigente de cada plano al reanudarse. La regeneración individual existente sustituye el primer PNG y conserva el segundo. Cambiar la narración de un beat invalida su corte. El corte sigue el orden de palabras y no altera el texto ni el WAV.

El plan almacena un `PlanClip` por beat con un único WAV. El campo opcional `second` contiene el segundo PNG, su cámara y el frame del corte. FFmpeg une los dos segmentos de video con el WAV de todo el beat y el ensamblado mantiene los subtítulos, la duración y las partes a escala del beat. Los planes anteriores conservan su forma serializada. El video maestro y las cuatro salidas utilizan el mismo corte y los mismos activos.

El recurso MCP `ferimenty://projects/{id}/beats` agrega `image_cap` y, donde el corte esté habilitado, `visual_split` con su segundo local. Las variantes del recurso de escena `after-spec`, `after-report` y `after-png` permiten leer el segundo plano. `export_project` lo incluye al exportar PNG. Las 24 herramientas conservan sus nombres. Los flujos manuales pueden definir beats dentro del presupuesto y siguen usando una SceneSpec por beat.

## Comprobaciones

```sh
cargo test -p ferimenty-app --test behaviour visual_split_fills_a_free_slot_without_regenerating_audio
FERIMENTY_IT_MEDIA=1 cargo test -p ferimenty-adapter-ffmpeg --test media second_png_changes_the_visible_frame_and_preserves_the_audio_in_all_ratios -- --ignored
scripts/e2e.sh --profile fake
```

La comprobación de medios usa dos PNG distintos y un WAV de cuatro segundos. Se compara el fotograma anterior y posterior al corte con la variante de una imagen, y el hash del audio decodificado de ambas salidas, en las cuatro proporciones. La selección automática de cortes con una narración nueva de Ollama requiere una corrida real separada.

El caso con fakes verificó siete beats más un segundo PNG con un tope de ocho, ocho beats sin segundo PNG y el reintento de una propuesta de nueve beats. También verificó que los dos prompts compartían el ancla aprobada y que la recaptura del primer plano conservaba el segundo PNG y el WAV. FFmpeg real verificó las cuatro proporciones (9:16, 16:9, 1:1 y 4:5): fotogramas distintos tras el corte, duración dentro de un frame y MD5 del audio PCM decodificado idéntico al de la variante de una imagen.


## Del contexto al detalle en la autoría local

Un segundo plano también puede acercarse a la parte que explica la acción. El primer encuadre sitúa el objeto o la figura y el segundo muestra la pieza, la pista o el cambio a una escala legible. El segmentador conserva la cantidad exacta asignando encuadres a beats consecutivos cuando caben. En automático también puede proponer un corte interno con las plazas y la duración ya definidas. Si hay una sola imagen disponible, el director elige qué encuadre aclara el relato con ayuda de la voz.
