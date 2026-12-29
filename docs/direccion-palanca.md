# Ferimenty 3D · Dirección de acciones y revisión por toma

27 de diciembre de 2026 · Mac arm64 · Motor Rust release, app de prueba con perfil media-voz y FFmpeg local.

[Comparación de 12,2 segundos](../releases/Mac/Palanca-comparativa.mp4) · [Montaje 1080p](../releases/Mac/Palanca-3D-1080p.mp4) · [Fotogramas](../pruebas/3d-palanca/1080.jpg) · [Diagnóstico previo](../pruebas/diagnostico-palanca/README.md)

[Tomas editables](../releases/Mac/Direccion-Palanca/Tomas-editables.zip) · Paquete de desarrollo para Mac (paquete ya borrado) · [Comprobación de binarios](../pruebas/3d-palanca/bundle-check.log)

## Integración en la app

Compilar juntos ferimenty-scene, ferimenty-app, el adaptador MCP, el ejecutable y el motor. El motor importa el mismo [compilador de acciones](../crates/ferimenty-scene/src/direction_3d.rs) por ruta. Conservar el árbol del repositorio al compilar. El [empaquetador Mac](../deploy/macos/build-app.sh) instala ferimenty-3d al lado de ferimenty. En el perfil de escritorio conservar el motor automático y RGB24. Reiniciar el proceso MCP del cliente al cambiar de binario. Una aplicación instalada anteriormente seguirá ofreciendo sus instrucciones antiguas.

1. Conservar animation=3d y el texto de estilo en create_project. Tras aprobar el guion, fijar la memoria, las voces y los planes visual y de movimiento. Usar get_illustration_tasks para leer narración, palabras y escenas guardadas. La opción local exclusiva sigue el flujo 2D existente.
2. Elegir el momento que mejor pone a prueba la historia. Ensayar causa, contacto, reacción y consecuencia antes de producir el lote. Para bloques humanos usar model classic o sus variantes, face para expresiones y dialogue solo cuando el personaje pronuncia la frase. En narración, animar el acto que se cuenta.
3. Enviar submit_scene_3d v2 con performance y direct. El servidor expande las instrucciones a claves ordinarias. Con reuse se copia una toma anterior del mismo proyecto, incluyendo decorado, mallas, últimas poses y expresiones. No arrastra diálogo. Una pista del mismo id actualiza la copia. omit retira actores u objetos. Las copias son independientes. Si se corrige un antecedente, reenviar las tomas dependientes. Conservar los JSON de autor para hacerlo.
4. Llamar a preview_scene_3d y comparar nueve cuadros con la narración y el plan. get_scene_preview normal también muestra 3D. Examinar visibility_hints, los objetos, el contacto y el final incluso si no hay alertas. Reenviar el documento con reviewed igual a review_token únicamente después de inspeccionarlo. La revisión genera la miniatura del editor desde RGB24 en proyectos 3D explícitos sin imagen manual. Los documentos antiguos o sin performance conservan su flujo de respaldo.
5. Revisar list_scenes con audit=true. motion_review muestra review_current y, cuando aplica, motion_warning. Los comprobantes por toma son independientes de visual_review_complete. El ensamblador vuelve a verificar el documento y los planes. Ver el montaje con sonido y medir la duración antes de entregarlo.

## Ejemplo del mecanismo

La toma s18 reutiliza s17. La mano llega al pomo al comenzar «agarró» y el giro comienza con «tiró». Las palabras deben ser únicas en el audio de esa toma. La comparación conserva acentos, ignora mayúsculas y puntuación exterior. Para palabras repetidas o el CLI usar tiempos numéricos de 0 a 1. until usa el final de la palabra. Después de modificar la voz, reenviar las instrucciones para recalcular tiempos.

```json
{
  "v": 2,
  "reuse": "s17",
  "omit": ["doctor_formula"],
  "direct": {
    "camera": {
      "from": {"target": [-0.36, 0.22, 0], "zoom": 1.13},
      "to": {"target": [-0.88, -0.04, 0], "zoom": 1.54}
    },
    "actions": [{
      "op": "pull", "id": "mateo", "target": "palanca",
      "grip": "agarró", "from": "tiró", "until": 0.99, "angle": 82,
      "links": [
        {"id": "cadena", "delta": [0, 0.28, 0]},
        {"id": "engranaje", "delta": [0, 0, 0], "turn": -52}
      ]
    }]
  }
}
```

walk y move reciben destino XYZ en to. pull usa el brazo derecho de un actor frontal de escala 1 sobre suelo Y = −1,05. La palanca custom tiene escala 1, pivote en su raíz y la primera esfera sobre +Y. angle es el ángulo final en Z. Los enlaces admiten desplazamiento delta, giro relativo turn y demora lag normalizada. Una pista admite una acción por toma. Para gestos libres se pueden escribir keys directamente. El CLI direct lee un documento de stdin y acepta la escena previa expandida en previous.

## Qué se midió

- Una copia aislada de s16–s19 conservó el plan, los tiempos, la voz y los subtítulos del proyecto. Se retiraron las imágenes de la copia. Ferimenty produjo [36 vistas](../pruebas/3d-palanca/check2.jpg), los cuatro PNG y [774 cuadros a 30 fps](../pruebas/3d-palanca/1080.json). Los WAV locales se leyeron con el perfil media-voz. El perfil media usa otro proveedor e invalidó correctamente sus huellas.
- El primer [montaje](../pruebas/3d-palanca/movie2.log) tardó 94,08 s. La [segunda pasada](../pruebas/3d-palanca/movie3.log) con mecanismo, alarma y anclajes por palabra tardó 135,83 s, compartiendo CPU con compilaciones y pruebas. Son tiempos de Stage::Assemble para 25,80 s, sin generación de voz. No constituyen una comparación controlada de rendimiento.
- La [regresión](../pruebas/3d-palanca/reg2.log) rechazó 25 de 25 documentos antiguos y aceptó 4 de 4 nuevos con sus planes. Valida seis direcciones de cámara, ids duplicados entre geometría y pistas, cubos unitarios sobredimensionados, desplazamiento acumulado y movimiento por responsable. El ensamblado detecta tres coreografías idénticas aunque cambien nombres, colores u orden. Las alertas de encuadre y posible cara oculta son estimaciones para una sola toma con cajas sin rotación. Una composición intencional puede dispararlas.
- El ensayo de contacto interpola 2400 muestras de un giro sintético. La distancia analítica entre mano y empuñadura debe quedar por debajo de 0,002 unidades. El sistema ajusta la raíz del actor durante el giro. No resuelve apoyo de pies ni agarres arbitrarios.
- Se dirigieron las cuatro tomas con [un generador de pruebas](../pruebas/3d-palanca/pilot.py) y se procesaron por las interfaces de la app. La [prueba posterior con un agente autónomo](../pruebas/agente-3d/README.md) documenta el resultado en otra historia. El comprobante no demuestra comprensión narrativa.

## Reproducción en este Mac

Desde la raíz, con el proyecto original disponible. El script extrae el documento con SQLite en modo lectura y crea un repositorio temporal. El ensayo de montaje escribe en pruebas. verify.sh actualiza los dos MP4 de prueba de releases/Mac.

```sh
export PILOTO="$PWD/pruebas/3d-palanca"
export PALANCA="$HOME/Library/Application Support/Ferimenty/proyectos/8f28a87d-217b-4335-a330-c63254984abf"
cargo build --locked --release --manifest-path tools/ferimenty-3d/Cargo.toml
cp "$CARGO_TARGET_DIR/release/ferimenty-3d" "$PILOTO/motor"
(cd "$PILOTO" && python3 pilot.py)
cargo test --locked --release --manifest-path tools/ferimenty-3d/Cargo.toml
cargo test --locked -p ferimenty-app -p ferimenty-adapter-mcp -p ferimenty-scene --lib
cargo test --locked -p ferimenty-scene --lib palanca_schema -- --ignored
cargo test --locked -p ferimenty-app --lib direction_tests -- --include-ignored --nocapture
cargo test --locked -p ferimenty --test scene3d
PALANCA_VIDEO=1 bash "$PILOTO/integration.sh"
bash "$PILOTO/verify.sh"
bash deploy/macos/build-app.sh --out "$PWD/releases/Mac/Direccion-Palanca/Ferimenty-prueba.app" --engine-3d "$PILOTO/motor"
```

Para verificar únicamente revisión y PNG, omitir PALANCA_VIDEO. La carpeta de salida de build-app.sh debe ser nueva. El paquete local es de desarrollo. Quedan pendientes distribución firmada, validación en Windows y una sesión de usuario con la interfaz de escritorio.
