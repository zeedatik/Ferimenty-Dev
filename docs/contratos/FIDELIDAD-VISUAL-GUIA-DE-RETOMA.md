# Fidelidad visual: guía de retoma para otro LLM o persona

Estado: **vivo**. Escrito el 2026-11-25 sobre `main` en contrato v14. Resume el problema, la arquitectura real, la evidencia medida, el plan de mejora basado en el modelo de memoria extendido y la ruta hacia un ajuste fino (fine-tuning) del LLM visual. Está pensado para que alguien (humano o LLM) que llega sin contexto pueda continuar sin releer toda la sesión.

> Regla de honestidad de este documento: cada cifra dice de dónde sale y con cuánto ruido. Las mediciones son de **una corrida por configuración** con Qwen3-4B en una Mac M1 de 8 GB, salvo que se indique otra cosa. No son estadísticamente significativas: sirven para decidir dirección, no para publicar tasas.

## 1. Qué pide el dueño (requisitos de producto)

Ferimenty convierte una idea en guion, voz, escenas (imágenes estáticas generadas con código) y un video MP4. El dueño lo resume así:

1. **Fidelidad:** lo narrado y lo dibujado deben ser congruentes. Si se narra «se acerca un carro», debe salir un carro. Si se narra «las defensas se preparan para combatir», deben verse defensas con aspecto de combate, no el mismo personaje inicial.
2. **No más células por defecto.** El propósito es narrar historias «como de película con personas», y también otros tipos de video: explicadores tipográficos con pictogramas, pixel art, ilustración plana con un personaje arquetipo, animales, mascotas, vehículos, edificios. Hay que poder elegir el estilo y los protagonistas **al crear el proyecto**.
3. **El LLM local sabe cómo son las cosas**, y esa es la ventaja frente a un modelo de imágenes que las genera mal. La idea es que el LLM **escriba el dibujo como código (SVG/HTML)**, de forma controlada y consistente.
4. **Consistencia:** el mismo personaje, vehículo o lugar se ve igual en todas las escenas. Imágenes estáticas que acompañen lo narrado, no animación fluida: «no 20 imágenes en 2 s, sino 1 imagen cada 2 s», según configure el usuario.
5. **Control de la cantidad de escenas:** el número que elige el usuario debe respetarse exacto (ni más ni menos), también para historias cortas.
6. **Calidad antes que velocidad** en la autoría de escenas, pero medida y reportada.
7. Referencias visuales que el dueño quiere poder producir (hojas de fotogramas en `pruebas/referencias/`, copia local):
   - `ref1-tipografico-pictogramas.png`: fondo oscuro, siglas animadas, siluetas de color por rol que se revelan una a una, subtítulos con resalte por palabra.
   - `ref2-pixel-art-ciudad.png`: ciudad nocturna persistente en pixel art, personajes, ventana de navegador, estado que cambia entre escenas (barra de defensas 100 % a 69 %).
   - `ref3-plano-personaje-arquetipo.png`: ilustración plana con un personaje arquetipo de cuerpo entero (cavernícola) sobre una ciudad, con objetos que entran (cohete), llamadas con línea y etiqueta, y una barra de progreso.
   - Lo común: **un mundo persistente** (personaje, fondo, estilo) en el que cambian elementos y estados, no una imagen aislada por escena.

## 2. Arquitectura actual del pipeline (qué existe hoy)

Rust hexagonal (puertos y adaptadores). Las imágenes se generan así: el LLM no dibuja píxeles; devuelve **JSON** que Rust valida y compila a HTML/CSS/SVG estático, y Chromium captura el PNG. FFmpeg ensambla el video.

Etapas (archivos en `crates/ferimenty-app/src/stages/`): `script.rs` (guion) → memoria de historia → `segment.rs` (segmentación en beats) → `scenes.rs` (escenas) → `voice.rs` (voz) → `assemble.rs` (ensamblado).

Etapa de escenas (modo `two_stage`, contrato v7, predeterminado de proyectos nuevos):

1. **Brief determinista** (`SceneBrief`, `crates/ferimenty-playbook/src/brief.rs`): beat, memoria aprobada, estilo, tono, lienzo y catálogo. Sin LLM.
2. **Director de escena** (LLM, prompt `director_escena.md`): devuelve la *dirección* con `visual_action` (contrato v10: sujeto, verbo, metáfora, forma de la información, lugar, momento, plano y una línea editable).
3. **Autor de escena** (LLM, `autor_escena_dos_etapas.md`): devuelve la `SceneSpec` (JSON) dentro del catálogo.
4. **Rust**: valida (`crates/ferimenty-scene/src/validate.rs`), `autofix`, composición v12 (`composition.rs`: héroe ≥40 % del alto, planos, suelo, plantillas de información), cobertura narración→elementos con un reintento («falta: …») y composición determinista de lo que falte, continuidad entre escenas (`continuity.rs`), respaldo (`fallback.rs`).
5. **Compilación** a HTML/SVG (`compile.rs`, con CSP y escapes por seguridad: ver `SEGURIDAD-ENTRADAS.md`) y captura PNG con Chromium.

Roles de LLM (`role_limits` en el perfil): `script_writer`, `critic`, `segmenter`, `memory_extractor`, `scene_director`, `scene_author`, `scene_fixer`. Modelo: **Qwen3-4B instruct** (`qwen3:4b-instruct-2507-q4_K_M`) vía Ollama; un solo recurso pesado por turno (el LLM se descarga, verificado por `/api/ps`, antes de abrir Chromium o cargar la voz).

Recursos visuales disponibles hoy: catálogo propio (personajes tipo mascota/cuerpo, 7 atuendos, 7 poses de acción, 8 expresiones aprox., 6 fondos, 10 a 12 props, plantillas de información `N de cada M`, pasos, datos), y la **biblioteca de 821 iconos Tabler** (MIT) con glosario en español y saneador estricto (`tools/biblioteca/`, `crates/ferimenty-playbook/src/icons.rs`).

Historia de contratos relevantes (cada uno tiene su `docs/contratos/CAMBIO-N.md`): v7 dos etapas, v8 esfuerzo del guion y memoria enriquecida, v9 edición por escena, v10 `visual_action` y catálogo ampliado, v11 motor de render animado opcional, v12 composición, v13 biblioteca de símbolos y reintento por cobertura, v14 voz Qwen3-TTS. v15 (densidad de escenas) y v16 (estilos y entidades) están en diseño o implementación en ramas.

## 3. El modelo de memoria que ya existe (y su límite)

`docs/contratos/MEMORIA-HISTORIA.md` y `StoryContinuity` (`crates/ferimenty-domain/src/model/script.rs`): protagonista, personajes, lugares (luz, hora, clima, colores, objetos), objetos recurrentes, tono y motivos. Se extrae del guion con un LLM (prompt `extractor_memoria.md`), se guarda en SQLite atado a la **versión de guion aprobada** y el `SceneBrief` la toma.

Límites (verificados leyendo el código):

1. Los personajes se mapean solo a **símbolos del catálogo cerrado** (`cuerpo`, `sabio`…). No existe un tipo de entidad para vehículo, edificio, animal o criatura.
2. El aspecto es **texto libre**. «Mujer joven con abrigo rojo» no se convierte en parámetros visuales (edad, piel, pelo, ropa), así que el dibujo no puede reflejarlo.
3. No hay **estado por escena**: nadie dice quién aparece, dónde y en qué estado en cada beat; cada escena lo adivina.
4. No hay **dibujos asociados** a las entidades: se describen con palabras, pero nadie dibuja ni guarda una vez su aspecto para reutilizarlo.
5. El extractor depende de un 4B. En una corrida real falló por una contradicción interna (se corrigió, commit `b68d2c1`: un guion sin lugar nombrado ya no invalida toda la memoria).

## 4. Evidencia medida

Entorno: MacBook Air M1 8 GB, macOS arm64, Qwen3-4B instruct, perfil `dev-mac`. Una corrida por configuración. Tiempos con la máquina cargada en algunas líneas base (load average 11 a 23), por eso **no se atribuyen mejoras de tiempo a una versión**.

| Versión | Conjunto | Cobertura | Válidas al 1.er intento | Tiempo | Notas |
|---|---|---|---|---|---|
| v9 (base) | 10 de ajuste | 16/38 | 3/10 | 706 s | catálogo cerrado; 18/36 en la ronda 4 con `cobertura.py` |
| v10 | 10 de ajuste | 24/38 | 8/10 | 713 s | `visual_action`, atuendos, poses, fondos, props; tokens 8585 a 4630 |
| v12 | 10 de ajuste | 20/38 | 5/10 | 507 s | héroe 45 a 74 % del alto, planos y plantillas; `cobertura.py` aún no veía plantillas |
| v12 (evaluador corregido) | 10 de ajuste | 22/38 | 7/10 | 813 s | línea base de la v13 |
| v13 | 10 de ajuste | 27/38 | 4/10 | 715 s | el reintento por cobertura cuenta como 2.º intento |
| v12 | 12 *held-out* | 12/41 (29 %) | 9/12 | 855 s | 20 elementos «no representables» |
| v13 | 12 *held-out* | 25/41 (61 %) | 7/12 | 653 s | 1 «no representable» |

Hallazgos cualitativos (miradas a mano de las hojas de contacto):

- La v10 hizo visibles atuendos y poses (caso de las células con casco). La v12 dio héroes grandes, expresiones y plantillas de información («9 de cada 10», «tres pasos»).
- La v13 amplió lo dibujable, pero los objetos salen como **pegatinas circulares pequeñas** junto al personaje, no integrados en una escena. «Tres carabelas cruzan el océano» muestra un mapa y una brújula, no barcos sobre agua. «Baja la harina» no muestra nada. Se ven iconos que tapan la cara del héroe y falsos positivos por alias («cuenta» da una calculadora).
- Persisten errores de ortografía en títulos que el modelo escribe («DBL», «EXPOSE FOTOS») y concordancias malas.
- Los embeddings de recuperación de símbolos (`nomic-embed-text`) **no mejoraron** la búsqueda léxica en 96 consultas de ajuste (léxica 90 aciertos; el embedding falló 3 a 7 que el léxico resolvía). Quedan apagados (`FERIMENTY_SYMBOL_EMBEDDINGS=1` los enciende). Un modelo de embeddings que entienda español es un pendiente.
- La pasada de crítica del director con LLM costó +83 % de tiempo y no mejoró cobertura: queda apagada (`FERIMENTY_SCENE_DIRECTION_REVIEW=1`).
- Datos antiguos: Qwen3-4B tarda unos 56 s de LLM por escena en `two_stage` (440 tokens generados, 3366 de prompt); `single` falló 0/6 por un límite de 160 caracteres de `direction.composition`, no por la calidad de la imagen. TwIL-8B (otro modelo) fue entre 6 y 20 veces más lento y llegó a 5,4 GB de swap en esta Mac.

Evidencia en disco (en la carpeta local de pruebas): `pruebas/fidelidad/` (`base-v9`, `v10-final`, `v10-revision`, `v11`, `v13` con las hojas `hoja-*.png`), y datos crudos en `bench/fidelidad/resultados/`.

## 5. Diagnóstico: por qué lo dibujado no sigue a lo narrado

1. **Catálogo cerrado.** Lo que no está, no se dibuja. En la v12, 20 de 41 elementos de las narraciones nuevas eran «no representables».
2. **Pegatinas en vez de escenas.** Los elementos se colocan en *slots* alrededor de un personaje; no hay escena (fondo, escala, relación espacial).
3. **Información que se pierde entre etapas.** Segmentador → director (campos libres con límites de largo) → autor → `autofix` (que antes borraba lo desconocido en silencio; hoy se registra `catalog_gap`).
4. **Validadores de forma, no de sentido.** La cobertura narración→elementos es barata y por palabras; no entiende metáfora ni acción.
5. **Sin entidades persistentes.** Nada garantiza que «el carro» del beat 3 sea el mismo del beat 5.
6. **Un 4B elige de una lista.** Funciona para elegir, mal para razonar relaciones espaciales o escribir texto sin faltas.
7. **Personajes con una sola estética** (figuras tipo mascota): el producto necesita estilos distintos.

## 6. Propuesta: memoria extendida como fuente única de verdad

(El detalle fino y las pruebas de viabilidad con Qwen real están en `docs/contratos/ESTILOS-Y-ENTIDADES.md` cuando el agente de diseño lo integre; esta sección fija la idea para quien lea solo este documento.)

### 6.1 Entidades con descripción visual estructurada

Ampliar la memoria de forma **aditiva** (contrato nuevo, proyectos antiguos siguen abriendo):

```json
{
  "entities": [
    {"id": "e1", "kind": "persona", "name": "Marta",
     "visual": {"edad": "adulta", "piel": "media", "pelo": "negro-corto",
                "ropa": "abrigo-rojo", "accesorios": ["maleta"], "complexion": "delgada"}},
    {"id": "e2", "kind": "vehiculo", "name": "el tren",
     "visual": {"tipo": "tren-pasajeros", "color": "gris", "rasgos": ["luces-encendidas"]}},
    {"id": "e3", "kind": "lugar", "name": "la estación",
     "visual": {"tipo": "estacion-tren", "hora": "noche", "clima": "lluvia"}}
  ]
}
```

`kind`: persona, animal, vehículo, edificio, lugar, objeto, criatura. El extractor llena esta estructura a partir del guion aprobado (con respaldo determinista a sustantivos de la narración si el 4B falla). El usuario puede **editarla antes de generar imágenes** (pantalla de entidades con vista previa).

### 6.2 Registro de entidades por proyecto (una entidad, un dibujo)

Cada entidad se resuelve **una vez** (catálogo del paquete de estilo → biblioteca de símbolos → generación por LLM como SVG saneado), se guarda con id estable, miniatura y hash, y se **reutiliza** en todas las escenas. Se puede regenerar o reemplazar desde el editor v9. Las poses y expresiones se logran con un esqueleto o transformaciones, no redibujando. Si el dibujo es SVG de un LLM, es **entrada no confiable**: saneador, CSP y pruebas hostiles (ENT-3).

### 6.3 Plan por beat producido por el segmentador

El segmentador (hoy solo parte el guion en beats) debe devolver, por beat, un plan **cerrado y corto**:

```json
{"beat_id": "b05", "lugar": "e3",
 "entidades": [{"id": "e1", "estado": "de-pie", "posicion": "izquierda", "escala": 1.0},
               {"id": "e2", "estado": "llegando", "posicion": "fondo-derecha", "escala": 0.5}],
 "accion": {"sujeto": "e2", "verbo": "llegar", "objeto": null},
 "forma_informacion": "ninguna", "plano": "general"}
```

«Se acerca un carro» es la misma entidad con otra escala y posición en beats consecutivos (planos 1 a 3). El director de escena **parte de este plan**, no adivina, y la cobertura se valida contra la lista de entidades del beat y contra la memoria.

### 6.4 Paquetes de estilo elegibles al crear el proyecto

Un paquete define paleta, trazo, tipografía, fondos, esqueleto de personaje, plantillas de plano, reglas BANNED y presets de animación, **como datos** (extensible sin recompilar). Iniciales: mascotas/células con accesorios (actual), personas (ilustración plana diversa), pixel art 8-bit (ref 2), tipográfico con pictogramas (ref 1), ilustración plana con personaje arquetipo (ref 3) y «libre» (el LLM dibuja cada elemento). La elección por defecto según la idea es una heurística explicable y siempre editable.

### 6.5 Control de la cantidad de escenas

Hoy: `nodos_objetivo` (8 a 60) llega al segmentador como **máximo** y el validador acepta N−2..N. En desarrollo (`feat/densidad-escenas`, contrato v15): modos por cantidad exacta (3 a 60), por ritmo («una imagen cada 2, 3, 4, 6 u 8 s») y automático, con reintento puntual y ajuste determinista en código sin tocar el texto del guion.

## 7. Cómo optimizar la forma en que el LLM describe las escenas

Principios, ordenados por impacto esperado (todos probados parcialmente en v10 a v13; los marcados * no):

1. **Que el LLM decida semántica y Rust la geometría.** El 4B elige entidad, acción, metáfora y plano; Rust fija tamaños, posiciones y escalas con números (héroe ≥40 % del alto, un solo movimiento héroe por escena, algo nuevo cada 2 a 4 s). Método tomado de la skill HyperFrames: «cada adjetivo es un número».
2. **Salidas cerradas y cortas.** Enumeraciones por campo, 100 a 150 tokens por llamada en vez de 440. Menos tokens = menos errores y menos tiempo.
3. **Decodificación restringida por esquema JSON** (*): usar el formato estructurado de Ollama (`format` con JSON Schema) por rol para que el JSON sea válido por construcción y los campos sean enumeraciones del catálogo/entidades. Elimina una clase entera de reintentos.
4. **Ejemplos variados de pocos disparos** (4 a 6, de temas distintos: acción física, abstracto, dinero, emoción, dato `N de cada M`, diálogo) con contexto estable al inicio del prompt para aprovechar la caché de prefijo de Ollama. En la v13 ya hay 6.
5. **Bloque fijo de restricciones absolutas** y lista BANNED en cada prompt (fondo oscuro vacío con cosas pequeñas, todo centrado, tres tarjetas en fila, logo en esquina…).
6. **Orden de campos: razonar antes de responder.** Poner primero un campo breve «qué ve el espectador» antes de la lista de elementos mejora la coherencia en modelos pequeños (*, hipótesis a medir).
7. **Autocrítica determinista, no por LLM.** La pasada de crítica con LLM costó +83 % de tiempo sin mejora medida. Preferir validadores: cobertura narración→entidades, variedad de plano, héroe, cuadrantes vacíos, ortografía.
8. **Reintento único con retroalimentación puntual** («falta: reloj; sujeto: e2») y, si falla, composición determinista del elemento faltante en vez de omitirlo.
9. **Ortografía de títulos con diccionario** (*): verificar cada palabra contra un diccionario español y corregir por distancia de edición o regenerar el título desde la narración.
10. **No pedir aritmética ni conteo al 4B** (el segmentador debe recibir el N ya calculado y Rust ajusta).

## 8. Camino hacia el ajuste fino (fine-tuning)

**Premisa:** el ajuste fino es el último paso, no el primero. Antes hay que (a) fijar el esquema y las entidades (sección 6), (b) activar decodificación restringida y medir, y (c) medir el **techo** con un modelo mayor para saber cuánta brecha hay que cerrar. Si el techo no es mucho mejor que el 4B con buen prompt, el ajuste fino no compensa; si lo es, destilar vale la pena.

### 8.1 Qué ajustar (por orden de valor esperado)

1. **Director de escena**: entrada = beat + memoria + plan del segmentador + catálogo/entidades; salida = `visual_action` y dirección. Es el paso más semántico.
2. **Segmentador con plan por beat** (sección 6.3).
3. **Extractor de memoria** (entidades con descripción visual estructurada).
4. **Dibujo de entidades como SVG** (si la prueba de viabilidad lo respalda): entrada = descripción visual estructurada + paquete de estilo; salida = SVG dentro del contrato (viewBox, paleta, ids semánticos).
5. El autor de escena y el corrector (más mecánicos) solo si el resto no basta.

### 8.2 Datos

- **Formato:** JSONL de conversaciones con el **mismo system prompt de producción** (versionado) y la salida estricta esperada. Cualquier cambio de catálogo, esquema o prompt invalida datos: **versionar** catálogo, esquema y prompt, y registrar la versión en cada ejemplo.
- **Fuentes:**
  1. *Sintéticos con un modelo maestro mayor* (por ejemplo un LLM grande conectado por MCP en el modo «LLM anfitrión», o un Qwen mayor local) sobre narraciones variadas; **solo se conservan** ejemplos que pasen los validadores de Rust y superen un umbral de cobertura (rejection sampling).
  2. *Pares de preferencia (DPO)*: salida válida y completa contra salida inválida o con huecos del 4B base.
  3. *Ediciones reales del usuario* en el editor v9 (qué cambió en el prompt/dirección de una escena): señal muy valiosa, **solo con consentimiento explícito y opt-in**, sin texto de usuario sin anonimizar.
- **Diversidad obligatoria:** historias de personas, explicadores, datos, abstractos; los 3 estilos de referencia; con y sin entidades no catalogadas. Un conjunto de **evaluación aparte** que no se toca (los 12 narraciones *held-out* actuales más uno nuevo de 20 a 30 casos).
- **Tamaño orientativo:** del orden de cientos a pocos miles de ejemplos por rol para LoRA sobre un 4B. Es una estimación, no un dato medido aquí.

### 8.3 Método y recursos

- Modelo base: Qwen3-4B Instruct (Apache-2.0, verificar versión al entrenar).
- Técnica: **LoRA/QLoRA**. En la Mac de 8 GB entrenar un 4B es justo (probar con MLX-LM); lo realista es entrenar en una GPU alquilada o equipo con más memoria y llevar el adaptador cuantizado a Ollama (`Modelfile` con `ADAPTER`) o fusionarlo y reconvertir a GGUF.
- Usar el adaptador **como perfil opcional** (`scene_model`/rol), con el modelo base como respaldo.

### 8.4 Evaluación y criterios de salida

- Mismos *held-out* y misma métrica que hoy: cobertura corregida (`bench/fidelidad/cobertura.py`), válidas al primer intento, composición (`bench/fidelidad/composicion.py`), tiempo y tokens por escena, y **revisión visual a ciegas** de hojas de contacto (A/B sin etiquetas) con rúbrica: sujeto correcto, acción correcta, objeto reconocible, lugar, coherencia con la escena anterior.
- Criterio mínimo sugerido (a calibrar): mejora ≥ X puntos de cobertura sobre el 4B con buen prompt y decodificación restringida, sin bajar la validez al primer intento, sin aumentar el tiempo por escena más de Y %, y sin regresiones en seguridad (`scripts/check-security.sh`).
- Repetir ≥3 corridas por configuración antes de aceptar (las actuales son de una).

### 8.5 Riesgos y puntos legales

- **Términos de uso de las salidas del modelo maestro:** antes de entrenar con salidas de un LLM de terceros, **verificar sus condiciones** (muchos proveedores restringen usar sus salidas para entrenar modelos competidores). Preferir un maestro de licencia abierta o datos propios si hay duda.
- **Privacidad:** las ediciones de usuarios son datos personales; solo con consentimiento, anonimizadas y con borrado.
- **Deriva:** cambiar el catálogo o el esquema obliga a regenerar datos y reentrenar.
- **Sobreajuste a pocas narraciones:** ya ocurrió en la ronda 4 (el 6/6 final se ajustó sobre la misma muestra); por eso existe el conjunto *held-out*.
- **Licencias de modelos y recursos:** ver `THIRD-PARTY-NOTICES.md`.

## 9. Mapa de código, prompts y herramientas

| Qué | Dónde |
|---|---|
| Prompts de roles | `crates/ferimenty-playbook/assets/prompts/` (`segmentador.md`, `director_escena.md`, `autor_escena_dos_etapas.md`, `extractor_memoria.md`, `corrector.md`, `escritor_*.md`, `critico_*.md`) |
| Brief, dirección, fidelidad, iconos | `crates/ferimenty-playbook/src/{brief,fidelity,icons,catalog,style}.rs` |
| Compilación, composición, validación, respaldo | `crates/ferimenty-scene/src/{compile,composition,validate,autofix,fallback,continuity,info,layout,svg}.rs` |
| Etapas | `crates/ferimenty-app/src/stages/{segment,scenes,voice,assemble,narration,script}.rs` |
| Memoria | `crates/ferimenty-domain/src/model/script.rs`, `logic/memory_checks.rs`, `crates/ferimenty-app/src/memory.rs`, `docs/contratos/MEMORIA-HISTORIA.md` |
| Biblioteca de símbolos | `tools/biblioteca/{construir,calibrar}.py`, `glosario-es.txt`, `THIRD-PARTY-NOTICES.md` |
| Banco de medición | `bench/fidelidad/{run_fidelidad,cobertura,composicion,resumen}.py`, `narraciones.json` (10 de ajuste), `narraciones-heldout.json` (12) |
| Contratos y diseño | `docs/contratos/{ESCENAS-DOS-ETAPAS,ESCENAS-FIDELIDAD,CAMBIO-10..14,MCP-LLM-ANFITRION,SEGURIDAD-ENTRADAS}.md` |
| Registro vivo | `docs/continuidad.md` («Estado actual» al inicio) |
| Método HyperFrames (solo lectura, no ejecutar su CLI ni telemetría) | `~/.claude/skills/hyperframes/references/{spec,story,storyboard,motion}.md`, `types/{explainer,character,data}.md` |

Para reproducir mediciones: `bench/fidelidad/run_fidelidad.py` y `resumen.py` (consulta `--help`; necesitan `ollama serve` con `qwen3:4b-instruct-2507-q4_K_M`, nada más cargado, y compilar antes de medir). Conviene usar un `CARGO_TARGET_DIR` propio si hay otros agentes compilando: mezclar `target/` entre árboles ya causó errores de compilación falsos.

## 10. Trabajo en curso y decisiones

En ramas al momento de escribir (verifica con `git branch -a` y `docs/continuidad.md`):

- `docs/estilos-y-entidades`: diseño de paquetes de estilo y registro de entidades con prueba de viabilidad (¿puede Qwen3-4B dibujar un carro, un edificio, un perro o una persona como SVG reconocible? estrategias SVG libre contra plantilla paramétrica), que incorpora la memoria como fuente única (sección 6).
- `feat/densidad-escenas` (contrato v15): cantidad exacta, ritmo y automático.
- `exp/qwen-8b-escenas`: experimento de un modelo mayor para escenas (4B contra 8B en una muestra corta); **detenido**, se retomará aplicado al dibujo de entidades.
- Diseño sin implementar: modo «LLM anfitrión» por MCP (`MCP-LLM-ANFITRION.md`), donde un LLM grande de suscripción ejecuta cada rol; es también la vía para obtener calidad alta sin cargar la Mac.

Decisiones del dueño ya tomadas: `visual_action` como contrato y prompt de imagen editable; orden de contratos (editor v9, fidelidad, anfitrión); mismo modelo Qwen3-4B por ahora; calidad antes que velocidad en escenas; no más células por defecto; estilos elegibles al crear el proyecto.

Decisiones abiertas: lista y orden de los paquetes de estilo; estrategia de dibujo de entidades (libre o paramétrica) según la prueba; si se activa el modo anfitrión para todos los roles; en modo anfitrión, `single` o `two_stage` y si el crítico va en contexto limpio; si se invierte en recuperación semántica con embeddings en español; si se persigue el ajuste fino y con qué maestro.

## 11. Límites de la evidencia (léelo antes de concluir nada)

- Una corrida por configuración; ruido grande, especialmente en tiempos (máquina con carga distinta entre corridas).
- Los conjuntos de evaluación son pequeños (10 y 12 narraciones, 38 a 41 elementos); el conjunto de 10 se usó para ajustar durante varias versiones (riesgo de sobreajuste); el de 12 se congeló antes de medir la v13.
- `cobertura.py` mide ids de personaje/props/plantillas, no «parecido» ni calidad estética; la valoración visual de este documento es **humana y subjetiva** (hojas de contacto miradas por el orquestador).
- No se ha medido un modelo mayor para escenas ni un ajuste fino. Todo lo de la sección 8 es **propuesta**, con estimaciones marcadas como tales.
- No se ha generado un video completo desde la ventana nativa con guion, escenas, voz Qwen y MP4; las partes se probaron por separado y por línea de comandos.

## 12. Prompt de arranque sugerido para otro LLM

> Lee `AGENTS.md`, `docs/continuidad.md` (bloque «Estado actual»), este documento y `docs/contratos/ESTILOS-Y-ENTIDADES.md` si existe. Objetivo: que lo narrado y lo dibujado sean congruentes para cualquier tema y estilo, usando la memoria extendida como fuente de entidades y un plan cerrado por beat. No cambies de modelo sin medirlo; no ejecutes el CLI de HyperFrames; compila con un `CARGO_TARGET_DIR` propio; mide en los conjuntos *held-out* y mira las imágenes. Antes de proponer ajuste fino, demuestra con datos la brecha entre el 4B con decodificación restringida y un modelo mayor.

## 13. Actualización del 2026-12-02: qué cambió y qué mide ahora el trabajo

- **Lo que hizo Codex entre el 26 y el 29 de noviembre** (20 commits y trabajo sin commitear; detalle en [continuidad](../continuidad.md)): el LLM local dibuja elementos fuera del catálogo como capas geométricas validadas por Rust (`SceneIllustrator`, recetas por familia, `@dibujo`), presets visuales (Stickman, Pixel retro…), personas con ropa y pelo en lugar de células, geometría de recorridos y obstáculos, y continuidad de audio. Es un enfoque distinto del de plantillas paramétricas de [ESTILOS-Y-ENTIDADES](ESTILOS-Y-ENTIDADES.md): conviene combinarlos (plantilla por clase cuando existe; capas libres solo cuando no).
- **Verificación independiente (2026-12-01):** con sujetos nuevos, el sistema **no** los representa: el pulpo, el robot y el astronauta se sustituyen por personas, se rellenan con iconos sin relación o el plano queda vacío, aunque el propio sistema marca el hueco (`catalog_gap`, `local_drawing_unavailable`). Las pruebas automáticas pasan (151 de 151 en los crates de escenas), pero se diseñaron sobre los mismos casos. Detalle y evidencia en el [protocolo de iteración](FIDELIDAD-PROTOCOLO-DE-ITERACION.md) §2.
- **Cambia la prioridad:** primero un **respaldo honesto** (nunca una persona ni un icono ajeno; nunca un cuadro vacío), después el sujeto principal obligatorio y las plantillas por clase. La sección 7 de esta guía sigue vigente; el orden de la sección 8 se reemplaza por el catálogo de intervenciones del protocolo.
- **Cómo se itera ahora:** con el [protocolo](FIDELIDAD-PROTOCOLO-DE-ITERACION.md): conjuntos nuevos que no se usan para ajustar, taxonomía de fallos F1 a F10, métricas automáticas y rúbrica ciega, una variable por vuelta, ≥3 corridas, al menos dos modelos locales, registro de cada vuelta.
- **Meta declarada por el dueño:** una época de iteración constante hasta poder ayudar a **cualquier** LLM local a generar bien las imágenes. Por eso el protocolo incluye niveles de capacidad (marcador honesto, plantillas, dibujo libre, LLM mayor) y una matriz de modelos.
