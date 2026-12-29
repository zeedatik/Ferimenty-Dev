# Replanteamiento de la ilustración local de Ferimenty

Encargo para el siguiente agente · 21 de diciembre de 2026 · Propuesta pendiente de implementación

## Objetivo

Conseguir que una historia inédita generada íntegramente en local se entienda al ver las imágenes sin narración ni subtítulos. El espectador debe reconocer quién actúa, dónde está, qué hace y qué cambia. Demostrarlo con el video que produce la aplicación sin retoques manuales.

**Primera entrega propuesta.** Corregir la persistencia errónea del fondo y demostrar una entrega de objeto entre dos personajes distintos. Probar ambas cosas en una historia nueva además del caso de Dani. Estos dos recorridos permiten comprobar la continuidad entre planos antes de ampliar la biblioteca.

Lee primero [continuidad](continuidad.md), el [índice](README.md) y el [protocolo de iteración](contratos/FIDELIDAD-PROTOCOLO-DE-ITERACION.md). Revisa el árbol de trabajo con `git status --short` y `git diff`. Hay trabajo previo sin confirmar. Conserva los cambios ajenos y los proyectos originales. La evaluación se centra en la ruta local de especificaciones vectoriales. Mantén operativas la edición manual, la ilustración externa por MCP y la apertura de proyectos anteriores.

## Qué falló en la prueba de referencia

El 19 de diciembre se ejecutó una historia nueva de Dani desde la idea original en Mac arm64 con el perfil `dev-mac`, Ollama `qwen3:4b-instruct-2507-q4_K_M`, contexto 8192, dos etapas, `flat-night`, 16:9 y animación HTML. El resultado duró 104,23 s de 120 s pedidos. Hubo 23 escenas con advertencias y una de respaldo. Es una ejecución, insuficiente para estimar la frecuencia general de los fallos.

[Video original de la prueba](../pruebas/dani-nueva/run-50duqiww/proyectos/9edfa491-0dd9-4b81-abfb-7df69fa30b45/renders/video_v1.mp4) · [24 fotogramas](../pruebas/dani-nueva/run-50duqiww/centro.jpg) · [Respuestas de Qwen y escenas guardadas](../pruebas/dani-nueva/run-50duqiww/revision.html) · [Recuento](../pruebas/dani-nueva/run-50duqiww/audit.log)

| Escenas | Evidencia | Qué comprobar |
|---|---|---|
| 01–05 | Linterna flotante, hoja enorme y rectángulos opacos. La dirección repitió «mostrar la grieta» de un ejemplo ajeno al relato. | Comparar instrucciones, respuesta, escala, capas y sustituciones. Cambiar el ejemplo para aislar su influencia. |
| 07–19 | Una metáfora sobre las venas llevó al interior del cuerpo. El fondo rojo duró 13 escenas. En ocho escenas del video el informe anunció bosque y el resultado fue distinto. | Seguir cada escritura del fondo hasta el fotograma. Probar también una historia de anatomía donde ese fondo sí corresponda. |
| 11–14 | Una forma tapa a Dani. La linterna aparece lejos de su mano y desaparece cuando el alien la examina. | Comprobar identidad, visibilidad, postura y quién sostiene el objeto en cada instante. |
| 15–22 | La piedra flota. Dos humanos se despiden en la 18. El alien reaparece después de su partida. | Conservar la especie, el dueño de la piedra y las salidas de escena. Distinguir una pregunta sobre alguien de su presencia física. |
| 23–24 | Aparecen «CUERPO» y «TIEMPO», se pierde el lugar y el final carece de contexto. | Separar etiquetas internas del texto visible y justificar el plano final. |

Diez escenas contienen fragmentos que coinciden con los seis motivos incluidos en el programa. La [recomposición anterior](../pruebas/dani-revision/local-revisado.jpg) reutilizó decisiones guardadas. Sirve para comprobar el motor. Atribuir una mejora al modelo exige evaluar sus respuestas originales por separado. Usar el [proyecto de pago](../pruebas/dani-revision/420.jpg) como referencia de pinos, profundidad y transición del atardecer a la noche. También tiene errores de capas.

## Diseño propuesto y orden de trabajo

### 1. Hacer observable cada decisión

Registrar por plano la narración, la intención del modelo, la ficha y el lugar activos, los recursos elegidos, las correcciones automáticas con su motivo, la especificación final y los fotogramas. Conservar la procedencia de cada elemento, incluso cuando una regla lo sustituya. Generar el diagnóstico final desde la especificación que se renderiza. Distinguir entre error del guion, interpretación del modelo, recurso ausente, composición y animación.

### 2. Mantener un estado de la historia entre planos

Resolver una vez por secuencia el lugar, la hora, la iluminación, los personajes presentes y los objetos relevantes. Permitir que un plano de detalle cambie temporalmente la vista sin cambiar el lugar al que se regresa. Dar prioridad a la edición explícita del usuario. Para cambios automáticos, exigir evidencia de traslado o cambio de escena. Conservar el lugar confirmado ante frases ambiguas. Una metáfora corporal requiere distinguir emoción de ubicación.

Separar el escenario de su tratamiento de luz. En el campamento se deben reconocer suelo, capas de pinos, cielo y fuentes de luz. Una escena nocturna debe seguir siendo legible. Probar el regreso a un lugar, un traslado real y un detalle seguido de un plano general.

### 3. Dar identidad persistente a los actores y objetos

Utilizar identificadores estables independientes del símbolo de catálogo. Guardar especie o tipo, proporciones, paleta, peinado, ropa, accesorios, orientación y estado de presencia. Mantener la misma ficha en cambios de plano y expresión. Conservar manos circulares simples al final de los brazos en todos los estilos. Evitar que un personaje no humano termine representado por un humano genérico.

Pedir al modelo local decisiones acotadas sobre acción, actores, lugar, objeto y cambio de estado. Confiar la geometría al motor. Reutilizar las capacidades existentes antes de añadir esquemas o dependencias. Ampliar la biblioteca por familias reutilizables con variantes, escala relativa, anclajes y capas. Evitar reglas específicas de Dani o de frases de esta prueba. Registrar los recursos que falten y presentar una advertencia comprensible cuando el sujeto resulte irreconocible.

### 4. Resolver interacciones y capas

Representar una entrega mediante estados observables. Primero el emisor sostiene el objeto, después lo acerca al receptor, ambos llegan al punto de contacto y finalmente el receptor lo conserva. Mantener una única instancia del objeto. Calcular el alcance de los brazos tras aplicar posición, escala y orientación. Si la distancia resulta imposible, acercar a los actores o cambiar el plano. Conservar el agarre al inicio del plano siguiente.

Validar las capas de fondo, elementos lejanos, cuerpos, brazos, objeto y primer plano en coordenadas de pantalla. Comprobar que la cara y la acción principal permanezcan visibles durante el movimiento. Admitir oclusiones intencionales documentadas. Aplicar el mismo mecanismo a recibir una taza, entregar una llave o recoger una herramienta.

### 5. Verificar antes de ensamblar

Comprobar automáticamente presencia, identidad, fondo, tamaño, recortes, solapamientos, contacto y texto interno. Revisar inicio, centro y final de cada plano, además del instante de intercambio y de ambos lados del corte. Usar la revisión visual local opcional como segunda opinión cuando esté disponible. Limitar los reintentos y registrar el fallo si persiste. Una escena de respaldo debe quedar identificada en el informe. Separar el éxito técnico del ensamble de la aprobación visual.

## Mapa inicial del código

| Área | Archivos desde la raíz |
|---|---|
| Orden de las transformaciones | `crates/ferimenty-app/src/stages/scenes.rs`. Seguir `justify_backdrop`, `apply_backdrop_color`, `restore_visual_context` y la aplicación de la composición. |
| Escenario, identidad y puesta en escena | En ese mismo directorio, `scene_backdrop.rs`, `scene_look.rs` y `scene_staging.rs`. |
| Dibujo generado y sustituciones | `scene_drawing.rs`, `scene_drawing_shapes.rs` y `scene_motifs.rs` en el mismo directorio. |
| Geometría y render | `crates/ferimenty-scene/src/` en `composition.rs`, `cast_art.rs`, `rig.rs` y `compile.rs`. Comprobar qué funciones se ejecutan en local y cuáles son exclusivas del arte externo. |
| Caché y compatibilidad | `crates/ferimenty-scene/src/lib.rs` y `crates/ferimenty-domain/src/logic/hash.rs`. Verificar qué medios deben regenerarse y que el contenido ajeno al cambio siga vigente. |

Consultar los contratos de [fidelidad](contratos/ESCENAS-FIDELIDAD.md) y [estilos y entidades](contratos/ESTILOS-Y-ENTIDADES.md). Hay casos de interacción, identidad y narraciones reservadas en `bench/fidelidad/`. Mantener aparte los casos utilizados para desarrollar y los que se usarán para evaluar.

## Cómo probar y qué entregar

1. Reproducir los fallos con datos guardados y añadir pruebas de regresión breves. Separar los resultados de esta fase de la generación completa.
2. Ejecutar desde cero la idea original y una historia inédita elegida antes de ajustar el código. Variar ubicación, protagonistas y objeto. Incluir una metáfora, un traslado auténtico y un intercambio. Comparar con iguales modelo, perfil, estilo y formato. Registrar versión del binario, ajustes, duración, intentos y respaldos.
3. Examinar el MP4 sin sonido ni subtítulos y después contrastarlo con la narración. Anotar por plano si se reconocen sujeto, acción, objeto y lugar. Revisar también los cortes. Para afirmar que la mejora se generaliza, seguir el protocolo de varias corridas y dos modelos locales.
4. Entregar una tabla antes y después con denominadores y ejemplos fallidos, los videos intactos, hojas de contacto, respuestas originales y pruebas automatizadas. Identificar qué mejora corresponde a Qwen, a instrucciones nuevas, a recursos de biblioteca o al motor.

**Criterios propuestos para la primera entrega.** Cero cambios de lugar injustificados, sustituciones de especie, etiquetas internas o contradicciones entre informe y fondo final en los dos recorridos. En cada entrega de objeto deben verse emisor, receptor y objeto durante el contacto, y el receptor debe conservarlo al corte. Mostrar los fotogramas que lo acreditan. Registrar por separado defectos de guion, voz o duración. Si falla algún criterio, señalar el plano y dejarlo pendiente.

### Reproducción local en este Mac

Los scripts de `pruebas/` son auxiliares locales y pueden faltar en otro clon. Desde la raíz, con Ollama y FFmpeg disponibles, comprobar que el ejecutable corresponda al código evaluado. Por defecto el script usa el paquete de `releases/Mac/`. Para una compilación distinta indicar su ruta mediante `FERIMENTY_PRUEBA_BIN`. El script aprueba el guion automáticamente dentro de una base aislada y reutiliza la idea y los ajustes de `pruebas/dani-revision/local.json`.

```bash
cargo test --locked -p ferimenty-app -p ferimenty-scene --lib --test composition
export FERIMENTY_PRUEBA_PERFIL=dev-mac
python3 -u pruebas/dani-nueva/run.py
# Asignar a r la carpeta nueva impresa en la primera línea de la ejecución.
bash pruebas/dani-nueva/sheet.sh "$r"
python3 pruebas/dani-nueva/video.py "$r"
python3 -I scripts/check-doc-links.py
```

Guardar evidencias en una carpeta nueva de `pruebas/`. Conservar la ejecución de referencia. Actualizar los contratos afectados y [el registro de continuidad](continuidad.md) con decisiones, entorno, comandos, resultados y pendientes. Las entregas compiladas corresponden a `releases/Mac/`, `releases/Web/` o `releases/Windows/` según plataforma.
