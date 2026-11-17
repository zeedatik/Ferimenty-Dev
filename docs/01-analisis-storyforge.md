# 01 - Análisis del código de referencia StoryForge (-> Ferimenty)

> Alcance: lectura completa de `_referencia/storyforge` (`src/storyforge`, `frontend`, `workflows`, `scripts`). No hay README ni `pyproject.toml`; la única "documentación" son los docstrings. Se ignoraron `__pycache__` y `vendor`. Toda mención a "StoryForge" pasa a llamarse **Ferimenty** (variables de entorno `STORYFORGE_*` -> `FERIMENTY_*`, etc.).
>
> Rutas abreviadas: `SF` = `_referencia/storyforge`, `src` = `SF/src/storyforge`.

---

## 1. Resumen funcional y flujo del pipeline

### 1.1 Qué hace
Aplicación web local (un solo usuario, `127.0.0.1:8000`) que convierte una **idea de texto** en un **video narrado**:

1. Un LLM local (Ollama, `qwen3:14b` por defecto) escribe un guion; otro "rol" del mismo modelo lo critica con una rúbrica y se itera (ciclo escritor <-> crítico).
2. El usuario aprueba una versión del guion (checkpoint humano).
3. Un segmentador (LLM) lo parte en **nodos de acción** (1 imagen cada 3-6 s de narración) y extrae **fichas visuales de personajes**.
4. TTS por nodo (Chatterbox multilingüe, voz clonada) + alineación forzada de palabras (stable-ts/Whisper).
5. Una imagen por nodo vía ComfyUI (SDXL base+refiner o Flux Schnell).
6. Ensamblado con FFmpeg (imagen fija + audio por nodo -> clip; concat sin recodificar), con subtítulos quemados opcionales y división en N partes.
7. Editor de timeline: editar texto/prompt, reordenar, borrar, agregar nodos, regenerar imagen o audio de un nodo y volver a renderizar.

Todo corre en **un solo proceso FastAPI** (`src/storyforge/adaptadores/entrada/api.py`), con las etapas largas en hilos de background y progreso por **polling**.

### 1.2 Etapas, entradas y salidas

Orquestador: `src/storyforge/orquestador.py` (clase `Orquestador`, inyecta todos los puertos). Cada método público = una etapa.

| # | Etapa (método) | Estado requerido -> resultante | Entra | Sale / efectos | Recurso |
|---|---|---|---|---|---|
| 1 | `generar_guion` | `BORRADOR -> GUION_GENERADO` | `prompt_inicial`, `duracion_objetivo_seg`, `tonos_guion`, restricciones (catálogo + texto libre), `umbral_aprobacion_guion`, `max_iteraciones_guion` | `Guion.versiones[]` con `VersionGuion{texto, feedback{score, comentarios, aprobado}}`; `guion/vN.json` | GPU (LLM, etiqueta `ollama-llm`) |
| 1b | `aprobar_guion(version)` | `GUION_GENERADO -> GUION_APROBADO` | versión elegida por el humano | `version_aprobada`, `aprobado_por_usuario=True`, `guion/aprobado.json` | - (solo la web lo dispara) |
| 2 | `segmentar` | `GUION_APROBADO -> SEGMENTADO` | texto aprobado, duración, `nodos_objetivo` (±2 de tolerancia) | `Proyecto.personajes[]` + `Timeline.nodos[]` con ids `0.1, 0.2...` | GPU (LLM) |
| 3 | `generar_audio` (parte TTS) | (dentro de `SEGMENTADO -> AUDIO_LISTO`) | `texto_narracion` por nodo, `voz_tts_default` (ruta al clip de referencia) | `audio/<id>.wav`, `ruta_audio`, `duracion_real_seg`; si el nodo no tiene texto: silencio de 1.5 s con `ffmpeg anullsrc` | GPU (TTS, etiqueta `tts`) |
| 3b | `generar_audio` (parte alineación) | idem | wav + texto del nodo | `segmentos_alineados[]` (por palabra, tiempos locales al nodo), `timestamp_inicio_seg`, `audio/timestamps.json` | GPU (aparte, etiqueta `alineador`) |
| 4 | `generar_imagenes` | `AUDIO_LISTO -> IMAGENES_LISTAS` | `prompt_imagen`, `Estilo`, fichas de personajes presentes, expresiones, `seed_base` | `imagenes/<id>.png`, `ruta_imagen` | GPU (ComfyUI, etiqueta `generador-imagen`) |
| 5 | `ensamblar` | `IMAGENES_LISTAS -> ENSAMBLADO`; `ENSAMBLADO/EDITADO -> EDITADO` | timeline, `partes_video`, `incluir_subtitulos` | `renders/video_vN.mp4` o `video_vN_parteI_de_M.mp4` (N autoincremental, nunca pisa) | CPU/FFmpeg, **no** toca el gestor de GPU |
| R1 | `regenerar_imagen_nodo` | no cambia estado | un nodo | nueva PNG con **seed aleatoria** (`random.randint(0, 2**32-1)`) | GPU |
| R2 | `regenerar_audio_nodo` | no cambia estado | un nodo | re-TTS + re-alineación de ese nodo; silencio si el texto quedó vacío | GPU (dos sesiones: TTS y luego alineador) |
| A | `correr_automatico` | `BORRADOR -> ... -> ENSAMBLADO` | idem 1 | encadena 1->5, **auto-aprueba solo si** el último guion alcanza el umbral; si no, se detiene en `GUION_GENERADO` | - |
| B | `ejecutar_hasta_ensamblado` | idem | idem | atajo CLI/pruebas: aprueba siempre la última versión sin importar score. La web no lo usa | - |

### 1.3 Detalle del ciclo escritor <-> crítico (`generar_guion`)
- Bajo `gestor_gpu.adquirir("ollama-llm")`; al salir (`finally`) se llama `descargar_modelo()`/`liberar_vram()` del adaptador (para Ollama = `POST /api/generate {keep_alive:0}`).
- `generar` -> versión 1. Luego, hasta `max_iteraciones` vueltas: `critico.evaluar(texto, prompt_inicial)` -> **el booleano `aprobado` del LLM se descarta** y se recalcula como `score >= umbral_aprobacion_guion` (criterio determinístico, se sobreescribe `feedback.aprobado` para que la UI muestre lo mismo que se usó).
- Si aprueba -> corta. Si es la última vuelta -> emite mensaje con la **mejor versión por score** (no necesariamente la última). Si no, comprueba cancelación y llama `reescribir(texto, feedback)` -> nueva `VersionGuion`.
- Siempre termina en `GUION_GENERADO` (aunque no haya alcanzado el umbral): decide el humano. Si se cancela antes de la primera versión, no cambia estado ni guarda.
- Defaults: umbral 8.0, max iteraciones 5 en el dominio; el formulario del frontend ofrece 15 por defecto (`frontend/index.html`, `input-max-iteraciones`).

### 1.4 Manejo de errores, reintentos y cancelación
- **Reintentos**: prácticamente **no existen**. El docstring de `ollama_adapter.py` lista como TODO "parsing robusto de JSON + reintento con el error como feedback (máx. 3)", no implementado. Si el crítico/segmentador devuelve JSON inválido, `_extraer_json` lanza `ValueError` con un fragmento de 400 chars y la pista de "llaves no cierran -> probable truncado por `num_ctx`". La etapa falla y el usuario relanza a mano.
- **Limpieza defensiva del LLM** (hay que portarla): quitar `<think>...</think>`, quitar cercas ```` ```json ````, cortar el guion en la primera línea `---` (el LLM documentaba su propio proceso), quitar `[sonido: ...]` del `texto_narracion` con regex `\[[^\]]*\]`.
- **Errores en hilo**: `_lanzar_en_hilo` captura `StoryForgeError` (mensaje) y cualquier `Exception` (traceback a consola + `"Tipo: mensaje"`) y lo deja en `info["error"]` de `/progreso`. El estado del proyecto **no** se revierte: simplemente no avanza.
- **Concurrencia**: un solo trabajo por proyecto (`409` si `corriendo`); y un lock de GPU global no bloqueante.
- **Cancelación cooperativa** (`OperacionCancelada`, `threading.Event` por proyecto, `POST .../cancelar`):
  - Guion/segmentación: se comprueba en cada línea del stream de Ollama (`stream=true` solo cuando hay `debe_cancelar`); corta en 1-2 s. Antes se tenía que tumbar el servidor (timeout 900 s).
  - Audio/imágenes: se comprueba **entre nodos**; lo ya hecho se guarda (`repositorio.guardar`) pero el estado **no avanza**.
  - Ensamblar y regeneraciones puntuales: no cancelables.
  - Tras cancelar en el guion: no se reescribe más, pero **sí** se evalúa lo ya escrito (para no dejar una versión sin score lista para aprobar).
- **Aviso de desviación de duración** tras el audio: si `|real - objetivo| / objetivo > 15 %` emite advertencia al log (no bloquea).

### 1.5 Gestor de GPU ("un modelo a la vez", RNF1)
- Puerto `puertos/gestor_gpu.py`; adaptador `adaptadores/salida/gestor_gpu_adapter.py`.
- `adquirir(etiqueta)` es un context manager sobre un `threading.Lock` **no bloqueante**: si está tomado lanza `RecursoGPUOcupadoError` (falla explícita, nunca espera).
- Ciclo obligatorio: cargar -> lote completo -> descargar -> soltar lock. El orquestador llama `descargar_modelo()` o `liberar_vram()` por `hasattr` en cada `finally`.
- TTS y alineador son **dos sesiones separadas** (no asume que Chatterbox + Whisper-small caben juntos).
- `vram_libre_mb()` usa `nvidia-smi` (devuelve -1 si no hay info); `forzar_limpieza()` es un `pass` (TODO). No se usa para decidir nada hoy.
- Descarga real de VRAM: Chatterbox/stable-ts -> `gc.collect()` + `torch.cuda.empty_cache()`; Ollama -> `keep_alive=0`; ComfyUI -> `liberar_vram()` está definido en el adaptador (el fichero termina con el docstring "Llama al endpoint /free", ver nota en §3).

### 1.6 Regeneración de escenas y editor
- Editar texto/prompt (`PATCH nodos/{id}`) solo escribe en disco; **no** invalida audio/imagen ni cambia estado. Es responsabilidad del usuario pulsar "Regenerar audio" tras cambiar la narración.
- Reordenar/agregar/borrar nodos tampoco cambian el estado. El estado `EDITADO` solo se alcanza al **re-renderizar** (`ENSAMBLADO/EDITADO -> EDITADO`), porque la máquina de estados no permite `ENSAMBLADO -> ENSAMBLADO` (bug histórico corregido en `ensamblar`).
- Nodos agregados a mano: id `manual-{n}-{HHMMSS}`; nacen sin imagen ni audio y el render falla (`ValueError`) hasta que se regeneren.
- Los ids `0.N` se asignan por posición en la segmentación y **no** se renumeran al reordenar/borrar (las miniaturas usan el nombre de archivo `imagenes/<id>.png`).
- Render rápido (RNF3): por diseño cada clip de nodo es autocontenido y el concat usa `-c copy`; **pero** el código actual vuelve a renderizar todos los clips en cada `renderizar` (la reutilización de clips que describe el docstring no está implementada).

---

## 2. Modelo de dominio

Archivos: `src/storyforge/dominio/{entidades,estados,excepciones,presets_estilo,presets_tono_guion}.py`. Sin dependencias de frameworks.

### 2.1 Entidades

| Entidad | Campos | Notas |
|---|---|---|
| `Proyecto` (raíz de agregado) | `id` (slug del nombre, con sufijo `-2`, `-3` si colisiona), `nombre`, `prompt_inicial`, `duracion_objetivo_seg`, `estilo: EstiloProyecto`, `estado: EstadoPipeline`, `guion: Guion`, `timeline: Timeline`, `personajes: [PersonajeVisual]`, `nodos_objetivo=20`, `umbral_aprobacion_guion=8.0`, `max_iteraciones_guion=5`, `tonos_guion: [slug]`, `restricciones_guion_catalogo: [slug]`, `restricciones_guion: str`, `incluir_subtitulos=False`, `partes_video=1`, `proyecto_padre_id` (para continuaciones, "Fase 4", sin uso), `creado_en`, `actualizado_en` | Config global: `min_nodos=16`, `max_nodos=60`, `max_iteraciones_critico=3` en `config.py` (no se aplican en ningún sitio; el frontend limita el slider a 8-60). |
| `Guion` | `versiones: [VersionGuion]`, `aprobado_por_usuario`, `version_aprobada` | `version_actual()`, `texto_aprobado()` |
| `VersionGuion` | `version`, `texto`, `feedback?: FeedbackCritico`, `creado_en` | |
| `FeedbackCritico` | `score` 0-10, `comentarios`, `aprobado` | `aprobado` se recalcula contra el umbral. |
| `PersonajeVisual` | `nombre` (slug corto), `descripcion_visual` (inglés, rasgos estables, sin estilo ni anatomía base) | Se repite **literal** en cada prompt donde aparece (consistencia sin LoRA de personaje). |
| `NodoDeAccion` | `id` ("0.1"...), `texto_narracion`, `prompt_imagen` (inglés), `personajes_presentes: [nombre]`, `expresion_por_personaje: {nombre: expresión en inglés}`, `duracion_estimada_seg?`, `duracion_real_seg?`, `timestamp_inicio_seg?`, `ruta_imagen?`, `ruta_audio?`, `segmentos_alineados: [{texto, inicio_seg, fin_seg}]` | Tiempos de alineación **locales** al audio del nodo. |
| `Timeline` | `nodos: [NodoDeAccion]` | `duracion_total_seg()` (real, o estimada), `obtener_nodo(id)` |
| `EstiloProyecto` | `preset`, `workflow_comfyui?`, `lora?`, `seed_base?`, `prompt_estilo_prefijado?`, `negativo_extra?`, `referencias: [ruta]` | `lora` y `referencias` no se usan (preset "referencia" es Fase 4). |

Los DTO de puerto: `ResultadoSegmentacion{personajes, nodos}`, `ResultadoTTS{ruta_audio_wav, duracion_seg}`, `SegmentoAlineado{texto, inicio_seg, fin_seg}` (en la práctica, **una palabra** por segmento).

### 2.2 Máquina de estados (`dominio/estados.py`)

`EstadoPipeline`: `BORRADOR, GUION_GENERADO, GUION_APROBADO, SEGMENTADO, AUDIO_LISTO, IMAGENES_LISTAS, ENSAMBLADO, EDITADO`.

| Desde | Hacia permitido |
|---|---|
| BORRADOR | GUION_GENERADO |
| GUION_GENERADO | GUION_GENERADO, GUION_APROBADO |
| GUION_APROBADO | SEGMENTADO |
| SEGMENTADO | AUDIO_LISTO |
| AUDIO_LISTO | IMAGENES_LISTAS |
| IMAGENES_LISTAS | ENSAMBLADO |
| ENSAMBLADO | EDITADO |
| EDITADO | EDITADO |

`validar_transicion` lanza `TransicionInvalidaError`. Consecuencias a tener presentes (limitaciones del original):
- **No hay retroceso**: una vez `SEGMENTADO` no se puede re-segmentar, ni regenerar el guion (el botón "Generar guion" solo se habilita sin versiones), ni regenerar todo el audio/imágenes en masa. Solo hay regeneración por nodo.
- `GUION_GENERADO -> GUION_GENERADO` está permitido pero el orquestador no lo usa (todas las iteraciones ocurren dentro de una sola llamada).
- Una etapa cancelada o fallida deja el estado como estaba.

### 2.3 Excepciones (`dominio/excepciones.py`)
`StoryForgeError` (base) -> `TransicionInvalidaError`, `ValidacionEsquemaError` (declarada, sin uso), `RecursoGPUOcupadoError`, `ProyectoNoEncontradoError`, `OperacionCancelada` (interrupción intencional, no error). -> En Rust: enum `FerimentyError` con variantes equivalentes (`thiserror`).

### 2.4 Presets de estilo visual (`presets_estilo.py`)

Cada preset aporta `prefijo_positivo` y `negativo_extra`. Funciones: `prefijo_para_preset`, `negativo_para_preset`, `requisito_base_rostro_para_preset`. El preset `referencia` se menciona en `EstiloProyecto` pero no existe en el catálogo.

| Preset | `prefijo_positivo` | `negativo_extra` |
|---|---|---|
| `stickman` | `simple stick figure style, minimalist` | `realistic anatomy, detailed muscles, skin texture, photorealistic, 3d render, photograph, sketchy pencil lines, portrait, close-up, formal wear, business suit, tie, glasses` |
| `realista` | `photorealistic, cinematic lighting, detailed, high quality photography, sharp focus` | `cartoon, illustration, drawing, anime, 3d render, unrealistic, line art` |
| `anime` | `anime style illustration, cel shaded, vibrant colors, clean line art, japanese animation style` | `photorealistic, realistic skin texture, 3d render, western comic style` |
| `animacion` | `3D animated cartoon style, pixar-like render, colorful, smooth shading, friendly character design` | `photorealistic, realistic skin texture, flat 2d illustration` |
| `abstracto` | `abstract minimalist art, geometric shapes, bold flat colors, no realistic details, high contrast composition` | `photorealistic, realistic details, recognizable objects, human anatomy` |

Extra de `stickman`: `requisito_base_rostro = "round white head with dot eyes, small mouth"` (solo se inyecta si hay LoRA activo, porque el LoRA a 0.75 a veces dejaba la cara en blanco). En el workflow SDXL, `stickman` activa el LoRA `stickman.safetensors` (fuerza 0.75, trigger `stickman`).

Armado del prompt positivo (`ComfyUIAdapter._armar_prompt_positivo`), orden relevante porque CLIP prioriza el inicio y solo ve ~77 tokens:
`(prefijo_estilo:1.3), [trigger LoRA], [requisito rostro si hay LoRA], por cada personaje: descripcion_visual, (expresión:1.3), (prompt_escena:1.2)`. Negativo: `prompt_negativo_default` del mapping (`blurry, low quality, deformed` en SDXL; vacío en Flux) + `negativo_extra`.

> En Ferimenty estos presets dejan de alimentar un modelo de difusión: se reinterpretan como **presets de dirección de arte para el LLM que escribe HTML** (ver §6). El catálogo y los slugs se conservan; el contenido de `prefijo_positivo`/`negativo_extra` se reescribe como guía de diseño (paleta, tipografía, formas, animación).

### 2.5 Tonos de guion (`presets_tono_guion.py`)
Combinables (`tonos_guion: [slug]`); `descripcion_para_tonos` concatena las descripciones con espacio; slugs desconocidos se ignoran en silencio. Se inyectan en el mensaje de usuario como `Tono narrativo a combinar en la escritura: ...`.

| Slug | Descripción (texto exacto del original) |
|---|---|
| `accion` | Ritmo trepidante: persecuciones, peleas, decisiones bajo presión de tiempo. Frases cortas en los momentos de tensión física. |
| `misterio` | Información revelada por partes, pistas que el espectador nota pero no entiende del todo hasta más adelante. Preguntas abiertas que se sostienen varias escenas. |
| `suspenso` | Anticipación constante de que algo malo va a pasar. Cliffhangers frecuentes, no solo al final del video. |
| `fantasia` | Elementos mágicos, sobrenaturales o mundos que no siguen las reglas físicas normales, tratados como parte natural de la historia. |
| `terror` | Atmósfera de amenaza latente, algo que acecha o no se entiende del todo. El miedo viene más de la incertidumbre que de la violencia explícita. |
| `comedia` | Situaciones absurdas o irónicas, diálogos con humor, un tono que no se toma a sí mismo demasiado en serio. |
| `drama` | Conflicto emocional real entre personajes, consecuencias que importan, decisiones difíciles sin salida fácil. |
| `romance` | Tensión y conexión emocional entre personajes, deseo de cercanía, miradas y silencios que dicen tanto como el diálogo. |
| `erotismo_sutil` | Atracción física y tensión romántica insinuada con elegancia -- sugerida, no explícita ni gráfica. |
| `morbo` | Curiosidad por lo prohibido o incómodo: secretos oscuros, dilemas morales sin respuesta limpia, la sensación de 'no debería querer saber esto, pero quiero'. |
| `crimen` | Investigación, delito, moralidad ambigua entre perseguidor y perseguido. Detalles concretos que hacen sentir realismo, no glamour gratuito. |

### 2.6 Restricciones de guion (catálogo)
Se unen con `, ` y con el texto libre `restricciones_guion` -> `El guion NO debe incluir: ...`.

| Slug | Texto |
|---|---|
| `sin_violencia_grafica` | sangre, heridas o violencia física explícita/gráfica |
| `sin_gore` | mutilación, cuerpos mutilados o descripciones de tortura explícita |
| `sin_menores` | personajes menores de edad en cualquier contexto romántico, sexual o de riesgo |
| `sin_contenido_explicito` | descripciones sexuales explícitas (se permite tensión/insinuación, no gráfico) |
| `sin_drogas` | consumo de drogas o alcohol como parte de la trama |
| `sin_lenguaje_ofensivo` | insultos fuertes o lenguaje discriminatorio |
| `sin_autolesion` | autolesión, suicidio o su glorificación |
| `sin_odio_discriminacion` | discurso de odio o discriminación por raza, género, religión u orientación |
| `sin_personas_reales` | personas reales identificables (famosos, políticos, conocidos) como personajes |
| `sin_actividad_ilegal_detallada` | instrucciones detalladas de actividades ilegales (armas, hacking, fabricación de sustancias) |
| `sin_crueldad_animal` | crueldad o maltrato animal explícito |
| `sin_spoilers_finales_tristes` | finales trágicos o sin resolución -- preferir cierre esperanzador o ambiguo |

### 2.7 Prompts de sistema (`adaptadores/salida/ollama_adapter.py`)
Los tres son parte del "producto" y deben conservarse (traducidos a constantes Rust, idealmente en archivos `.md`/`.txt` embebidos con `include_str!`).

**Escritor (`PROMPT_SISTEMA_ESCRITOR`)** - rol: guionista de videos narrativos para redes (gancho en 5 s, ritmo ágil, cliffhangers intermedios, CTA final). Reglas:
- *#1 Fidelidad a la idea*: desarrollar cada beat del usuario en escenas con detalle sensorial/emocional; no resumir; no inventar finales distintos.
- *#2 Largo proporcional*: ~**2.0 palabras/seg** (ej. 240 s -> 400-480 palabras); ni resumen de 12 líneas ni exceso. (Inconsistencia: el comentario del orquestador dice 2.5 palabras/seg.)
- *#3 Solo el guion*: nada de explicaciones del cambio ni "revisión implementada".
- *Formato sonido*: efectos/ambiente siempre `[sonido: ...]` en su propia línea, con moderación.
- Mensaje de usuario (generar): `Idea: ...`, `Duración objetivo: N segundos.`, bloque tonos/restricciones, `Escribe el guion completo (solo el texto narrado, sin acotaciones).` Reescribir: `Guion actual:...`, `Feedback del crítico (score X/10): ...`, bloque tonos/restricciones, `Reescribe el guion incorporando este feedback...`.
- Se llama con `think` por defecto (None = decide Ollama, normalmente activo).

**Crítico (`PROMPT_SISTEMA_CRITICO`)** - rúbrica: gancho inicial, ritmo, claridad, cliffhangers, CTA final y **fidelidad/desarrollo** (un guion que aplana beats a una línea es falla grave). Respuesta: `{"score": 0-10, "comentarios": "...", "aprobado": true|false}`. `think=false`. Entrada: `Idea original: ...\n\nGuion a evaluar:\n...`.

**Segmentador (`PROMPT_SISTEMA_SEGMENTADOR`)** - produce un único JSON `{personajes:[{nombre, descripcion_visual}], nodos:[{texto_narracion, prompt_imagen, personajes_presentes, expresion_por_personaje}]}`. `think=false`. Puntos clave:
- 1 imagen cada 3-6 s, "como un storyboard"; cada frase/beat nuevo merece nodo.
- Personajes: slug corto; `descripcion_visual` en inglés, rasgos estables (ropa, accesorios, pelo), **sin** estilo artístico ni anatomía de rostro.
- `texto_narracion` en español, sin anotaciones `[...]` (se traducen a elementos visibles en el `prompt_imagen`).
- `prompt_imagen` en inglés, 25-40 palabras; DEBE indicar dónde, qué acción, encuadre/cámara variado entre nodos consecutivos y luz/atmósfera, con 2-3 calificadores sensoriales; no redescribir la ropa de los personajes.
- **Fidelidad al contenido** (la más importante): si la narración menciona un objeto/evento concreto (pantalla de error roja, nota, herida), el prompt debe representarlo como elemento central.
- `expresion_por_personaje`: solo para presentes, en inglés, sin pesos ni paréntesis.
- Exige entre `nodos_min` y `nodos_max` (= objetivo ∓ tolerancia 2) como "requisito duro" (no se valida tras el parseo).
- Los ids se asignan en código: `0.{i+1}`.

Parámetros Ollama: `POST /api/chat`, `options.num_ctx = 16384` (env), `stream` condicional, timeout 900 s, `think` opcional.

---

## 3. Puertos y adaptadores, y API HTTP

### 3.1 Puertos (`src/storyforge/puertos/`)

| Puerto | Métodos | Adaptador(es) actual(es) |
|---|---|---|
| `GeneradorDeGuionPort` | `generar(prompt, duracion, tonos, restricciones, debe_cancelar) -> str`; `reescribir(guion, feedback, tonos, restricciones, debe_cancelar) -> str` | `OllamaAdapter` |
| `CriticoPort` | `evaluar(guion, prompt_inicial, debe_cancelar) -> FeedbackCritico` | `OllamaAdapter` |
| `SegmentadorPort` | `segmentar(guion, duracion, nodos_objetivo, tolerancia, debe_cancelar) -> ResultadoSegmentacion` | `OllamaAdapter` |
| `TTSPort` | `sintetizar(texto, ruta_wav, voz?) -> ResultadoTTS` | `ChatterboxAdapter` (real), `KokoroAdapter` (descartado) |
| `AlineadorPort` | `alinear(ruta_wav, texto) -> [SegmentoAlineado]` | `StableTsAdapter` (real), `WhisperXAdapter` (stub `NotImplementedError`) |
| `GeneradorDeImagenPort` | `generar(prompt_escena, estilo, ruta_png, seed, personajes_presentes, expresiones) -> ruta` | `ComfyUIAdapter` (SDXL base+refiner / Flux Schnell por JSON de workflow + `.mapping.json`) |
| `RenderPort` | `renderizar(timeline, ruta_mp4, incluir_subtitulos) -> ruta` | `FFmpegAdapter` |
| `RepositorioDeProyectosPort` | `guardar, cargar, listar, existe, borrar, ruta_carpeta_proyecto` | `FileSystemRepository` |
| `GestorDeRecursosGPUPort` | `adquirir(etiqueta) -> ctx`, `vram_libre_mb`, `forzar_limpieza` | `GestorDeRecursosGPU` |

Los puertos son `typing.Protocol`; métodos opcionales de ciclo de vida (`descargar_modelo`, `liberar_vram`, `cargar_modelo`) no están en el puerto: se consultan por `hasattr`. **En Rust deben pasar a ser parte explícita del trait** (p. ej. `ModelLifecycle`).

### 3.2 Adaptadores relevantes

- **`ollama_adapter.py`**: un solo cliente para los tres roles (mismo modelo, distinto system prompt). Streaming línea a línea (JSON por línea de Ollama) solo si hay cancelación; ignora el campo `thinking` separado y toma solo `message.content`. Limpieza `<think>`, `---`, fences. `liberar_vram` = `keep_alive:0`.
- **`chatterbox_adapter.py`**: `ChatterboxMultilingualTTS.from_pretrained(device)`; `generate(texto, language_id, audio_prompt_path, cfg_weight, exaggeration)`; `cfg_weight` por defecto 0.3 (calibrado a mano: 0.5 sonaba a acento de España); recorta la referencia a **20 s** máx (`limite_referencia_seg`) y cachea el recorte (`_recortada_20s_*.wav`); WAV con `soundfile`; duración = muestras / `sr`. Si el texto está vacío Chatterbox habla un mensaje de placeholder en inglés, por eso el orquestador genera silencio con ffmpeg.
- **`stable_ts_adapter.py`**: `stable_whisper.load_model("small")` + `model.align(audio, texto, language="es")`, devuelve **palabras** (`all_words()`), no frases. Nota del código: el repo de stable-ts fue archivado (30-may-2026) pero sigue en PyPI.
- **`comfyui_adapter.py`**: carga `workflows/*.json` (export API de ComfyUI) y su `.mapping.json` (ids de nodos de prompt +/-, seed y campo de seed `noise_seed`/`seed`, nodo SaveImage, nodo LoRA, LoRA por preset, negativo por defecto). `POST /prompt` -> polling `GET /history/{id}` cada 1 s (timeout 300 s) -> `GET /view`. Seed: parámetro, o `estilo.seed_base`, o aleatoria. `liberar_vram` existe en el adaptador (en el fichero que se leyó, el cuerpo estaba cortado tras el docstring; debe hacer `POST /free`).
- **`ffmpeg_adapter.py`**: por nodo `-loop 1 -i img -i wav -vf scale+pad(1024x1024),setsar=1 [,subtitles=...] -c:v libx264 -tune stillimage -pix_fmt yuv420p -c:a aac -b:a 192k -shortest` -> clip; luego `-f concat -safe 0 -c copy`. Subtítulos: SRT por nodo (un cue **por palabra**, lo que produce parpadeo; mejorar agrupando) quemado con `force_style='FontSize=22,Outline=2,Shadow=0,MarginV=40'` ejecutando ffmpeg con `cwd` = carpeta del SRT. Resolución fija **1024x1024** (hay que parametrizar, p. ej. 1080x1920 / 1920x1080).
- **`filesystem_repository.py`**: `proyectos/<id>/proyecto.json` (fuente de verdad, `asdict`) + espejos `guion/vN.json`, `guion/aprobado.json`, `estilo/config.json`; subcarpetas `guion, audio, imagenes, imagenes/descartadas, estilo, estilo/referencias, renders`. `borrar` = `rmtree`. Carga con defaults (`d.get(...)`) para compatibilidad hacia atrás.
- **`gestor_gpu_adapter.py`**: ver §1.5.

### 3.3 Composición (api.py)
Un único `Orquestador` global con `FileSystemRepository`, `GestorDeRecursosGPU`, un `OllamaAdapter` compartido para guion/crítico/segmentador, `ChatterboxAdapter(cuda, es, cfg_weight)`, `StableTsAdapter(es)`, `ComfyUIAdapter`, `FFmpegAdapter`, `voz_tts_default = chatterbox_voz_referencia` (por defecto `voces/esp.mp3`). Config por variables de entorno en `config.py` (`STORYFORGE_OLLAMA_URL`, `_OLLAMA_MODELO`, `_OLLAMA_NUM_CTX`, `_COMFYUI_URL`, `_CHATTERBOX_DEVICE/IDIOMA/VOZ/CFG_WEIGHT`, `_KOKORO_*`, `_HOST` (127.0.0.1), `_PUERTO` (8000)).

### 3.4 API HTTP (FastAPI, `adaptadores/entrada/api.py`)

Todo en un puerto: API `/api/*`, estáticos `/js`, `/css`, `/vendor`, `/`, `/proyecto.html`, y archivos generados en `/media/proyectos/<id>/{imagenes,audio,renders}/...` (lectura pública, aceptable por ser local). Un middleware pone `Cache-Control: no-store` a `/js/`, `/css/`, `/` y `/proyecto.html`.

| Método y ruta | Cuerpo / respuesta | Notas |
|---|---|---|
| `GET /api/salud` | `{status:"ok"}` | badge "servidor activo" |
| `GET /api/presets-estilo` | `{presets:[...], motores_imagen:["sdxl","flux"]}` | |
| `GET /api/tonos-guion` | `{tonos:{slug:descripcion}}` | |
| `GET /api/restricciones-guion` | `{restricciones:{slug:descripcion}}` | |
| `GET /api/proyectos` | `[{id,nombre,estado,actualizado_en}]` ordenado por `actualizado_en` desc | |
| `POST /api/proyectos` | `CrearProyectoRequest{nombre, prompt_inicial, duracion_objetivo_seg, estilo_preset="stickman", motor_imagen="sdxl", nodos_objetivo=20, umbral_aprobacion_guion=8.0, max_iteraciones_guion=5, tonos_guion=[], restricciones_guion_catalogo=[], restricciones_guion="", incluir_subtitulos=false, partes_video=1}` -> `{id, estado}` | `400` si `motor_imagen` inválido. No valida `estilo_preset` |
| `GET /api/proyectos/{id}` | proyecto completo (mismo dict que `proyecto.json`) | `404` |
| `PATCH /api/proyectos/{id}` | `EditarProyectoRequest` (todos opcionales, mismos campos) | cambiar estilo/motor/nodos no regenera nada |
| `DELETE /api/proyectos/{id}` | `{ok:true}` | `409` si hay etapa corriendo |
| `GET /api/proyectos/{id}/progreso` | `{corriendo, eventos:[{etapa,mensaje,hora,paso_actual,paso_total}], error, porcentaje}` | `porcentaje = round(100*(paso_actual-1)/paso_total)` (usa el **último** sub-paso conocido, que puede quedar de una etapa anterior) |
| `GET /api/proyectos/{id}/renders` | `[{nombre,url}]` por mtime desc | |
| `POST /api/proyectos/{id}/etapas/{guion,segmentar,audio,imagenes,ensamblar}` | `{lanzado:true}` (200, aunque el docstring diga 202) | `409` si ya hay una etapa corriendo |
| `POST /api/proyectos/{id}/correr-automatico` | `{lanzado:true}` | |
| `POST /api/proyectos/{id}/cancelar` | `{ok:true}` | `400` si nunca se lanzó nada |
| `POST /api/proyectos/{id}/guion/aprobar` | `{version}` -> `{estado}` | `400` si versión inexistente o transición inválida (síncrono) |
| `PATCH /api/proyectos/{id}/nodos/{nodo}` | `{texto_narracion?, prompt_imagen?}` | |
| `POST /api/proyectos/{id}/nodos` | `{texto_narracion, prompt_imagen, despues_de?}` -> `{id}` | |
| `DELETE /api/proyectos/{id}/nodos/{nodo}` | `{ok}` | |
| `POST /api/proyectos/{id}/nodos/reordenar` | `{orden:[ids]}` (permutación exacta) | `400` si no coincide |
| `POST /api/proyectos/{id}/nodos/{nodo}/regenerar-imagen` | `{lanzado:true}` | usa hilo + progreso |
| `POST /api/proyectos/{id}/nodos/{nodo}/regenerar-audio` | `{lanzado:true}` | usa hilo + progreso |

Progreso: **polling, sin SSE ni WebSocket** (decisión explícita en el docstring; un hilo + polling a 1.2 s desde el front). Registro **en memoria** por proyecto (`_progreso_por_proyecto` + `Lock`), que se pierde al reiniciar; un `threading.Event` por proyecto para cancelar. Observaciones: el trabajo no se re-adjunta tras recargar la página si el servidor sigue corriendo salvo que el usuario dispare otra acción (el front solo hace polling tras `dispararEtapa`); `GET /progreso` no distingue trabajos distintos con el mismo proyecto.

Notas de calidad detectadas (para no heredarlas): `frontend/js/app.js` **no envía** `incluir_subtitulos` ni `partes_video` al crear (existen en el modal y en el PATCH); `max_iteraciones` por defecto 15 en el formulario vs 5 en el dominio; los endpoints de edición de nodos y regeneración no validan el estado ni si hay un trabajo en curso (solo `_lanzar_en_hilo` lo hace para las regeneraciones); `ValidacionEsquemaError` nunca se lanza (el JSON del LLM no se valida contra un esquema).

---

## 4. Frontend (HTML + JS vanilla + Bootstrap local, sin build)

Archivos: `frontend/index.html`, `frontend/proyecto.html`, `frontend/js/app.js` (189 líneas), `frontend/js/proyecto.js` (637 líneas), `frontend/css/estilos.css`. Bootstrap 5 en `/vendor` (carrusel, modal, progress). Sin framework.

### 4.1 Pantalla "Proyectos" (`index.html` + `app.js`)
- Lista de proyectos (`GET /api/proyectos`): nombre, `actualizado_en`, badge de estado con color (BORRADOR gris; intermedios azul claro; ENSAMBLADO azul; EDITADO verde), botón Borrar (con `confirm`).
- Badge de salud del backend (`GET /api/salud`).
- Modal "Nuevo proyecto": nombre, idea/prompt, duración (min + seg), estilo (stickman/realista/anime/animacion/abstracto), motor de imagen (sdxl/flux), slider de nodos 8-60 (def. 20), slider de umbral 5-10 paso 0.1 (def. 8), máx. reescrituras (def. 15), checkboxes de tonos y de restricciones (cargados de los dos catálogos; el `title` es la descripción), restricciones libres, subtítulos (no se envía), partes (no se envía). Al crear redirige a `/proyecto.html?id=<id>`.

### 4.2 Pantalla del proyecto: vista de estado del pipeline + editor (`proyecto.html` + `proyecto.js`)
Datos consumidos: `GET /api/proyectos/{id}` (proyecto completo), `GET .../progreso`, `GET .../renders`, catálogos de tonos/restricciones y los archivos `/media/...`.

**Cabecera**: nombre, subtítulo (`prompt`, duración, preset, nodos objetivo, umbral, tonos), badge del `estado`; botones "Correr todo automático" (habilitado solo en `BORRADOR`), "Editar detalles", "Borrar proyecto".

**Vista de estado del pipeline** = una pila de tarjetas, una por etapa; el botón de cada etapa se habilita según `estado` (usa `ORDEN_ESTADOS`, que duplica el orden del dominio) y se deshabilita mientras `estaCorriendo`:

| Tarjeta | Botón | Habilitado cuando |
|---|---|---|
| Guion | Generar guion | no hay versiones |
| Segmentación | Segmentar (muestra "N nodos generados") | `GUION_APROBADO` |
| Audio | Generar audio | `SEGMENTADO` |
| Imágenes | Generar imágenes | `AUDIO_LISTO` |
| Ensamblado | Renderizar video | estado >= `IMAGENES_LISTAS` (repetible) |

- **Guion**: carrusel de versiones (por defecto la última), con score y comentarios del crítico, insignia "mejor score" (si hay >1 versión con feedback), insignia "aprobada", aviso si score < umbral y botón "Aprobar esta versión" (solo en `GUION_GENERADO`; `confirm` si está bajo umbral).
- **Panel de progreso en vivo** (aparece al disparar una etapa): spinner, botón Cancelar, barra de % (solo si hay `porcentaje`), log monoespaciado con `[etapa] mensaje [i/n]` (se re-pinta entero en cada poll, scroll al final). Al terminar (`corriendo=false`) oculta el panel, muestra `error` si lo hay y recarga el proyecto.
- **Video**: todos los archivos de la última versión `video_vN` (ordenados por parte) en `<video controls>`, y cuántas versiones anteriores existen.

**Editor de timeline** (visible si hay nodos): tira horizontal de miniaturas (`/media/proyectos/{id}/imagenes/{nodo}.png?t=...`, etiqueta = duración real o id) con salto directo, y carrusel de un nodo a la vez (sin autoavance ni teclado):
- Tarjeta de nodo (`<template id="plantilla-nodo">`): id, mover izquierda/derecha, borrar; imagen + "Regenerar imagen"; textarea de narración; textarea de prompt de imagen (inglés); "Guardar cambios"; `<audio>` (`/media/.../audio/{id}.wav`) + "Regenerar audio"; "+ agregar nodo después de este" (usa `prompt()` nativo).
- Tras cada acción se llama `cargarProyecto()` (re-render completo y `?t=Date.now()` anti-caché de imágenes/audio).

**Editar detalles**: panel con los mismos campos del alta (+ subtítulos y partes) -> `PATCH`. El motor de imagen se infiere buscando "flux" en `estilo.workflow_comfyui`.

Lo que el front **no** hace: no muestra personajes ni `segmentos_alineados`, ni `duracion_real` total, ni el aviso de desviación como elemento propio (solo en el log), ni permite elegir la voz o subir una muestra de voz, ni reanuda el polling al recargar con un trabajo en curso.

---

## 5. TTS: Kokoro vs Chatterbox y clonación de voz

| | Kokoro (`kokoro_adapter.py`) | Chatterbox Multilingual (`chatterbox_adapter.py`) |
|---|---|---|
| Estado | **Descartado** para español ("voz robótica y cortada", fallback de espeak-ng sobre un modelo entrenado casi todo en inglés, <100 h) | **Motor real** del pipeline (único cableado en `api.py`) |
| Clonación de voz | **No**. Solo voces predefinidas por nombre (`ef_dora` fem., `em_*` masc.), `voices-v1.0.bin` | **Sí**, zero-shot con un clip de referencia (`audio_prompt_path`) |
| Tamaño/VRAM | Kokoro-82M, ONNX (`kokoro-onnx`), ligero, corre en CPU | ~6 GB VRAM (GPU); CPU "mucho más lento" |
| Idiomas | es con espeak-ng (necesario) | 23+ idiomas nativos, `language_id="es"` |
| Ajustes | `speed`, `voice` | `cfg_weight` (0.3 calibrado), `exaggeration` |

**Duración de muestra de voz que exige o recomienda el código** (no hay documentación aparte):
- `config.py`: "ruta a un .wav/.mp3 de referencia **(5-20 s)**".
- `chatterbox_adapter.py`: "Chatterbox recomienda oficialmente **5-20 s** (algunas fuentes toleran hasta **30 s**)"; tope duro `limite_referencia_seg = 20.0` (recorta a los primeros 20 s y cachea); un clip de 1+ minuto **no mejora** la clonación y causó eco/artefactos en uso real (2026-08).
- `scripts/probar_tts.py`: `--voz-referencia` "un .wav de 5-20s".
- No existe ningún mínimo exigido en código (no valida el límite inferior); el recomendado es 5 s.

**Sobre el modelo "ligero que clona voces desde ~30 s" que recuerda el usuario: no es ninguno de los dos.** Kokoro no clona; Chatterbox clona con 5-20 s (30 s sería su máximo tolerado, no un mínimo) y no es ligero (~6 GB VRAM, PyTorch). Hay que **buscar otro** y evaluarlo con una muestra real. Candidatos a investigar (no verificado en este análisis, requiere comprobar licencia, soporte de español y facilidad de uso desde Rust):
- **Pocket TTS** (Kyutai, ~100M params, pensado para CPU, clonación con muestra corta; existen ports a Rust/candle) - el más cercano a "ligero".
- **F5-TTS** (clonación con referencia de ~10-15 s; licencia del modelo preentrenado CC-BY-NC, a revisar) y **XTTS-v2** (Coqui, 6-30 s recomendados, español nativo; licencia CPML no comercial).
- **OpenVoice v2** (MIT, clonador de tono sobre un TTS base) y **Fish-Speech/OpenAudio**.
- Variantes **ONNX de Chatterbox** y **Kokoro-ONNX** si se quiere inferencia desde Rust con `ort` sin Python.
Recomendación: definir un puerto `TtsPort` con `sintetizar(texto, voz: VozRef)` y `VozRef = Predefinida(nombre) | Clonada{ruta_muestra}`; validar en el adaptador un rango por motor (p. ej. 5-30 s) con mensaje claro; guardar la muestra por proyecto (o por "voz" reutilizable) en vez de la ruta global `voces/esp.mp3`.

---

## 6. Migración a Rust

### 6.1 Arquitectura objetivo
Backend Rust hexagonal (workspace de crates: `ferimenty-dominio`, `ferimenty-aplicacion` (orquestador + puertos), `ferimenty-adaptadores-*`, `ferimenty-api` con `axum`), persistencia MongoDB, front estático HTML/CSS/JS sin framework. Tokio para concurrencia (tareas en vez de hilos), `tokio_util::sync::CancellationToken` en lugar de `threading.Event`, `thiserror` para errores, `serde` para (de)serialización.

### 6.2 Qué se porta tal cual
| Pieza Python | Destino Rust | Notas |
|---|---|---|
| `dominio/entidades.py` | structs `serde` en `dominio` | `datetime` -> `chrono::DateTime<Utc>`; ids como `String`. Convertir `ruta_imagen`/`ruta_audio` a rutas relativas al proyecto (el original guarda absolutas). |
| `dominio/estados.py` | `enum EstadoPipeline` + `fn validar_transicion` con `matches!` | Mantener tabla idéntica; considerar añadir transiciones de retroceso (re-segmentar, regenerar guion) que el original no tenía. |
| `dominio/excepciones.py` | `enum FerimentyError` | |
| `presets_estilo.py`, `presets_tono_guion.py` | datos estáticos (`&'static [(&str, ...)]`) o JSON/TOML embebido | Conservar slugs y textos; reinterpretar presets de estilo (ver 6.3). |
| Prompts de sistema | archivos embebidos con `include_str!` | Escritor y crítico tal cual; el segmentador se rediseña (6.3). |
| `puertos/*.py` | `trait` async (`async_trait` o `impl Future`) | Hacer explícito el ciclo de vida de modelos y la cancelación (`CancellationToken`) en las firmas. |
| `orquestador.py` | `ferimenty-aplicacion::Orquestador` | Misma lógica: umbral determinístico sobre `score`, mejor versión, guardado parcial al cancelar, aviso de ±15 % de duración, agrupación en partes por duración acumulada, siguiente estado `ENSAMBLADO`/`EDITADO`. |
| `FileSystemRepository` | `RepositorioProyectos` sobre **MongoDB** | Ver 6.4. Los binarios (wav/png/mp4) siguen en disco bajo `proyectos/<id>/...` (o GridFS si se quiere portable); solo cambia dónde vive el JSON. |
| `GestorDeRecursosGPU` | `tokio::sync::Mutex`/`Semaphore(1)` con `try_lock` -> `RecursoGpuOcupado` | Implementar de verdad `vram_libre_mb` (nvidia-smi o NVML) y `forzar_limpieza`. Con Ollama + TTS local sigue siendo necesario descargar modelos entre etapas. |
| `FFmpegAdapter` | `tokio::process::Command` | Misma estrategia clip por nodo + concat `-c copy`; **añadir reutilización real de clips** con caché por hash (imagen+audio+subtítulos), parametrizar resolución/fps, agrupar subtítulos por frase, verificar versión de ffmpeg. |
| `api.py` | `axum` Router | Mismos endpoints (§3.4). Sustituir polling por **SSE** (`GET /api/proyectos/{id}/eventos`) manteniendo `GET /progreso` como respaldo; persistir los eventos (capped collection) para sobrevivir a reinicios y reenganchar la UI. Servir estáticos con `tower-http::ServeDir` y `/media` igual. |
| `config.py` | `figment`/`envy` con prefijo `FERIMENTY_` | |
| Frontend | HTML/CSS/JS sin dependencia (Bootstrap opcional vendorizado) | Reutilizar estructura de pantallas (§4). El kit de marca está en `_referencia/marca/` (Zeedatik): evaluar si aplica a Ferimenty. |
| `OllamaAdapter` (cliente) | `reqwest` + `futures::Stream` (NDJSON) | Streaming con comprobación de cancelación por línea; `think`, `num_ctx`, `keep_alive:0`. |

### 6.3 Qué se reemplaza

| Original | Reemplazo en Ferimenty | Detalle de diseño |
|---|---|---|
| ComfyUI + SDXL/Flux (`GeneradorDeImagenPort`, `workflows/*`, `comfyui_adapter.py`, LoRA, seeds, CLIP weights) | **Generación de escenas como código HTML por LLM**, renderizadas a video con **Hyperframes** (HTML -> video) | Nuevo puerto `GeneradorDeEscenaPort { generar(nodo, estilo, personajes, contexto) -> EscenaHtml }` y `RenderEscenaPort`/`RenderPort` que consume HTML. Cada nodo = una escena HTML con animación (GSAP/CSS) de duración = `duracion_real_seg`. El estilo deja de ser prefijo CLIP y pasa a ser **dirección de arte** (paleta, tipografía, formas, movimiento) que se inyecta al system prompt. `PersonajeVisual.descripcion_visual` se convierte en especificación de **componente/SVG reutilizable** (mismo snippet en todas las escenas = consistencia). `expresion_por_personaje` -> variante/estado del componente. El campo `prompt_imagen` se renombra a algo como `directiva_visual`. Eliminar `motor_imagen`, `workflow_comfyui`, `lora`, `seed` (o reutilizar `seed` para el muestreo del LLM). La regeneración de un nodo = regenerar su HTML (temperatura/seed nueva) y re-renderizar solo ese clip. Validar el HTML (parseo, que no cargue recursos externos, límites de tamaño) antes de renderizar. Consultar las skills `hyperframes`/`hyperframes-cli` para el contrato de render y los comandos reales. |
| Guion/crítico/segmentador sobre `qwen3:14b` | **Ollama** con dos perfiles: **modo rápido** `qwen3:4b-instruct-2507-q4_K_M` y **modo razonamiento** `qwen3:4b-thinking-2507-q4_K_M` con **tope de razonamiento** | Perfil configurable por rol (escritor/crítico/segmentador/escenas) y por proyecto. Notas: la variante `instruct-2507` no razona (el flag `think` es irrelevante); la `thinking-2507` siempre razona y Ollama no ofrece un presupuesto nativo, así que el tope se implementa en el adaptador: (a) `options.num_predict` global, y (b) conteo de tokens del campo `thinking` en el stream; al superar el tope se corta el stream y se relanza la petición en modo rápido (instruct) pasando el razonamiento parcial como contexto, o se pide cerrar. Con modelos de 4B, **sí hace falta** lo que el original dejó en TODO: validación con esquema (`ValidacionEsquemaError`), reintento con el error como feedback (máx. 3), y comprobar que el nº de nodos esté en `[min,max]`. Bajar `num_ctx` por defecto (con 4B cabe más contexto en VRAM, pero conviene medirlo). El crítico es candidato a modo rápido; escritor y escenas a modo razonamiento. |
| `ChatterboxAdapter` / `KokoroAdapter` | `TtsPort` con clonación (§5) | Decidir modelo tras prueba con muestra real. Mantener: silencio ffmpeg para nodos sin texto, recorte de referencia a un máximo, descarga de VRAM. Exponer en la UI subida de muestra de voz (no existe hoy). |
| `StableTsAdapter` / `WhisperXAdapter` | `AlineadorPort` desacoplado (ver 6.5) | |
| Python `threading` + dict en memoria | `tokio::spawn` + `CancellationToken` + eventos en Mongo/SSE | |

### 6.4 Persistencia en MongoDB (propuesta)
- Colección `proyectos`: el documento actual de `proyecto.json` casi sin cambios (`_id` = slug; `guion.versiones` y `timeline.nodos` embebidos; `estado` como string). Índices: `actualizado_en` desc, `estado`.
- Colección `eventos_progreso` (capped o TTL): `{proyecto_id, trabajo_id, etapa, mensaje, paso_actual, paso_total, hora}` + documento `trabajos` `{proyecto_id, etapa, estado: corriendo|ok|error|cancelado, error}` que sustituye al `_progreso_por_proyecto` en memoria y permite el candado "una etapa por proyecto" de forma atómica (`findOneAndUpdate`).
- Opcional: `voces` (muestras de referencia reutilizables, ruta + duración + hash) y `escenas` (HTML versionado por nodo, para deshacer/regenerar).
- Los espejos `guion/vN.json`, `estilo/config.json` y `audio/timestamps.json` dejan de ser necesarios (están en el documento).
- Asegurar escritura **por campo/etapa** (`$set` de `timeline.nodos.$[n]`) en vez de reescribir el documento entero: en el original, el hilo de la etapa y las ediciones del usuario pisan el mismo `proyecto.json` (carrera de lectura-modificación-escritura, p. ej. editar un nodo mientras corre un lote).

### 6.5 Piezas Python sin equivalente directo en Rust

| Pieza | Problema | Alternativas detrás de `AlineadorPort` |
|---|---|---|
| `stable-ts` (alineación forzada con Whisper) | Depende de PyTorch/Whisper; repo archivado | 1) **`whisper-rs`** (bindings de whisper.cpp) con timestamps por palabra + alineación posterior del texto conocido contra la transcripción (Needleman-Wunsch/DTW sobre palabras normalizadas). 2) **Sidecar HTTP** (microservicio Python mínimo con stable-ts/WhisperX/`ctc-forced-aligner`) detrás del mismo trait: aislamiento total, coste de mantener Python. 3) **Aligner CTC con ONNX** (`ort`, wav2vec2/MMS multilingüe) para alineación forzada real del texto conocido. 4) **Estimación proporcional** (reparto del tiempo del nodo por nº de caracteres/sílabas entre las pausas detectadas con `ffmpeg silencedetect`) como *fallback* sin ML, suficiente para subtítulos básicos. Como el TTS ya conoce el texto, si el motor expone duraciones por token/frase, se puede **prescindir del alineador**. |
| `chatterbox-tts` / PyTorch | Sin crate maduro | Sidecar HTTP/gRPC con el modelo elegido, o ONNX via `ort`, o `candle` si el modelo tiene port (Pocket TTS/Kokoro). |
| `soundfile`, `librosa` | Utilidades de audio | `hound` (WAV), `symphonia` (decodificar mp3), `rubato` (resample); recorte de referencia con `hound`/ffmpeg. |
| Whisper/torch para VRAM (`torch.cuda.empty_cache`) | Limpieza de VRAM | Si todo corre en procesos hijo/sidecars: **terminar el proceso** libera la VRAM de forma fiable; Ollama: `keep_alive:0`. |
| FastAPI/pydantic (validación) | | `axum` + `serde` + `validator`; la validación del esquema JSON del LLM con `schemars`/`jsonschema`. |
| `numpy` | | Solo se usaba para audio; no necesario. |

Principio: todo componente de IA que no sea nativo se enchufa detrás de un trait con (a) adaptador in-process cuando exista crate, o (b) adaptador **sidecar** por HTTP/stdio con healthcheck y descarga explícita, seleccionable por configuración.

### 6.6 Orden de implementación sugerido
1. Dominio + máquina de estados + presets + tests (portar la tabla de transiciones y los catálogos).
2. Puertos + orquestador con adaptadores *fake* (para probar cancelación, umbral, partes).
3. Repositorio MongoDB + API axum + SSE + front de listado/proyecto.
4. Adaptador Ollama (modos rápido/razonamiento, validación y reintentos del JSON).
5. TTS con clonación + alineador (empezar por el *fallback* proporcional).
6. Generación de escenas HTML + render Hyperframes + FFmpeg para concat/audio/subtítulos.
7. Editor con regeneración por nodo y caché de clips.

---

## 7. Diagramas

### 7.1 Flujo del pipeline (original y destino)

```mermaid
flowchart TD
    U([Usuario]) -->|idea, duración, estilo, tonos, restricciones| C[Crear proyecto - BORRADOR]
    C --> G[Etapa 1: generar guion]
    subgraph CICLO[Ciclo escritor - crítico, LLM Ollama]
        G --> W[Escritor genera/reescribe versión N]
        W --> K[Crítico evalúa: score 0-10]
        K -->|score >= umbral| OK[Versión aprobable]
        K -->|score < umbral e iter < max| W
        K -->|iter = max| BEST[Se avisa la mejor versión]
        K -->|cancelado| STOP1[Se detiene tras evaluar lo escrito]
    end
    OK --> GG[GUION_GENERADO]
    BEST --> GG
    STOP1 --> GG
    GG -->|checkpoint humano: aprobar versión| GA[GUION_APROBADO]
    GG -.->|correr automático y score ok| GA
    GA --> S[Etapa 2: segmentar - personajes + nodos 0.1..0.N]
    S --> SEG[SEGMENTADO]
    SEG --> T[Etapa 3: TTS por nodo - voz clonada]
    T --> AL[Etapa 3b: alineación forzada por palabra]
    AL --> AU[AUDIO_LISTO]
    AU --> I["Etapa 4: escena por nodo (original: ComfyUI PNG / Ferimenty: HTML por LLM)"]
    I --> IM[IMAGENES_LISTAS]
    IM --> R["Etapa 5: render (original: FFmpeg / Ferimenty: Hyperframes + FFmpeg)"]
    R --> EN[ENSAMBLADO]
    EN --> ED{Editor de timeline}
    ED -->|editar texto/prompt, reordenar, agregar, borrar| ED
    ED -->|regenerar imagen/escena de un nodo| I1[Regenerar nodo]
    ED -->|regenerar audio de un nodo| T1[Re-TTS + realinear nodo]
    I1 --> ED
    T1 --> ED
    ED -->|re-renderizar| R2[Render] --> EDI[EDITADO]
    EDI --> ED
```

### 7.2 Máquina de estados

```mermaid
stateDiagram-v2
    [*] --> BORRADOR
    BORRADOR --> GUION_GENERADO: generar_guion (ciclo escritor-crítico)
    GUION_GENERADO --> GUION_GENERADO: nueva iteración (permitido, sin uso)
    GUION_GENERADO --> GUION_APROBADO: aprobar_guion (humano)
    GUION_APROBADO --> SEGMENTADO: segmentar
    SEGMENTADO --> AUDIO_LISTO: TTS + alineación completos
    AUDIO_LISTO --> IMAGENES_LISTAS: imagen/escena de todos los nodos
    IMAGENES_LISTAS --> ENSAMBLADO: primer render
    ENSAMBLADO --> EDITADO: re-render tras editar
    EDITADO --> EDITADO: nuevos re-renders
    note right of SEGMENTADO
        Cancelar o fallar una etapa NO cambia el estado.
        Regenerar un nodo NO cambia el estado.
        Sin retrocesos en el original.
    end note
```

### 7.3 Puertos y adaptadores (destino Ferimenty)

```mermaid
flowchart LR
    subgraph ENTRADA[Adaptadores de entrada]
        WEB[Front HTML/CSS/JS] -->|HTTP + SSE| API[axum API REST]
        CLI[CLI de pruebas]
    end
    subgraph NUCLEO[Núcleo]
        API --> ORQ[Orquestador / casos de uso]
        CLI --> ORQ
        ORQ --> DOM[Dominio: Proyecto, Guion, Nodo, Estado, Presets]
    end
    subgraph PUERTOS[Puertos - traits]
        P1[GeneradorDeGuionPort]
        P2[CriticoPort]
        P3[SegmentadorPort]
        P4[GeneradorDeEscenaPort]
        P5[TtsPort]
        P6[AlineadorPort]
        P7[RenderPort]
        P8[RepositorioProyectosPort]
        P9[GestorRecursosGpuPort]
        P10[ProgresoPort / eventos]
    end
    ORQ --> P1 & P2 & P3 & P4 & P5 & P6 & P7 & P8 & P9 & P10
    subgraph SALIDA[Adaptadores de salida]
        P1 & P2 & P3 & P4 --> OLL[Ollama: qwen3 4b instruct / thinking con tope]
        P5 --> TTS[TTS con clonación - por decidir, in-process u ONNX/sidecar]
        P6 --> ALN[Alineador: whisper-rs / CTC ONNX / sidecar / proporcional]
        P7 --> HF[Hyperframes HTML a video]
        P7 --> FF[FFmpeg: clips, concat, subtítulos, audio]
        P8 --> MDB[(MongoDB)]
        P8 --> FS[(Disco: wav, mp4, html)]
        P9 --> GPU[Mutex GPU + nvidia-smi/NVML]
        P10 --> EV[(Mongo: eventos_progreso + SSE)]
    end
```

Diagrama del estado actual (Python), para referencia:

```mermaid
flowchart LR
    FE[frontend JS] -->|polling 1.2s| API[FastAPI api.py] --> ORQ[Orquestador]
    ORQ --> GUI[OllamaAdapter - guion/crítico/segmentador]
    ORQ --> TTS[ChatterboxAdapter / KokoroAdapter]
    ORQ --> ALN[StableTsAdapter / WhisperXAdapter stub]
    ORQ --> IMG[ComfyUIAdapter - SDXL / Flux por workflow JSON]
    ORQ --> REN[FFmpegAdapter]
    ORQ --> REP[FileSystemRepository - proyecto.json]
    ORQ --> GPU[GestorDeRecursosGPU - lock no bloqueante]
```

---

## 8. Riesgos y decisiones abiertas (para el diseño de Ferimenty)
1. **Modelo TTS con clonación**: no está decidido; hay que probar candidatos con una muestra real de ~30 s (§5).
2. **Calidad del HTML generado por un LLM de 4B**: es el mayor riesgo del cambio. Mitigar con plantillas/componentes del sistema de diseño (la propia librería de bloques de Hyperframes), salida estructurada, validación y reintentos, y un conjunto reducido de "escenas tipo" que el LLM parametriza en lugar de escribir HTML libre.
3. **Tope de razonamiento** en `thinking-2507`: implementación propia (§6.3); medir latencia y VRAM de ambos modelos.
4. **Alineación sin Python**: decidir entre `whisper-rs`+alineación de texto conocido, sidecar o fallback proporcional (§6.5).
5. **Duración vs. palabras**: unificar la constante palabras/seg (el original mezcla 2.0 y 2.5) y medirla contra el TTS elegido; usar la duración real del audio como fuente de verdad para la duración de cada escena.
6. **Concurrencia**: Mongo atómico para "una etapa por proyecto" y escrituras parciales; evitar los lost-updates del original.
7. **Retrocesos de estado**: decidir si el nuevo producto permite regenerar guion/segmentación (el original no).
8. **Seguridad**: `/media` público y CORS inexistentes son aceptables solo en local; si Ferimenty se expone, añadir autenticación y validar `proyecto_id` (path traversal) y el HTML generado (sin scripts/recursos externos fuera de lo permitido).
