# Instrucciones para la siguiente IA (traspaso del 2026-11-26)

Actualización del traspaso: se incorporó el [dibujo local por plano](contratos/ESCENAS-FIDELIDAD.md#dibujo-local-de-elementos-fuera-del-catálogo). El modelo genera capas de formas geométricas cuando falta arte, y Rust valida y coloca el resultado. El detalle de la prueba y las limitaciones están en el [registro de continuidad](continuidad.md).

La [prueba de encuadres con narraciones nuevas](continuidad.md#encuadres-con-narraciones-nuevas-2026-11-27) compara la dirección y los PNG del modelo local. Revisa esos resultados al cambiar el prompt, el catálogo o el dibujante, y agrega escenas nuevas al evaluar una regla general.


Este documento es el punto de entrada para quien retome Ferimenty después de esta sesión. La IA que lo escribe agotó su cuota semanal: **no hay nadie más en la sesión actual para aclarar dudas**, así que aquí está lo decidido, lo pendiente, el orden recomendado y las reglas de trabajo aprendidas por las malas.

Léelo en este orden: `AGENTS.md` → este documento → `docs/continuidad.md` (bloque «Estado actual» al inicio) → `docs/contratos/FIDELIDAD-VISUAL-GUIA-DE-RETOMA.md` → `docs/contratos/ESTILOS-Y-ENTIDADES.md`.

## 1. Estado en una página

- Repositorio: `/Users/luis/Documents/Ferimenti-Dev`, rama `main`, **contrato v15** (`CONTRACT_VERSION` en `crates/ferimenty-domain/src/lib.rs`). Último commit al escribir esto: el merge del diseño de estilos y entidades (`0f46408`) más el commit de este documento.
- Remoto: `origin` (`https://github.com/zeedatik/Ferimenti-Dev.git`). Lo último subido fue `7f01a89`. **Hay commits locales sin subir** (guía de retoma de fidelidad, densidad de escenas v15, diseño de estilos y entidades, este documento). Subir con `git push origin main` **solo si el dueño lo pide o ya lo autorizó en la sesión**; verifica antes la CI (sección 5).
- Integrado en `main`: Stripe en modo test y adaptador Mongo; imagen Docker; ventana nativa de macOS y preview de voces; editor por escena (v9) con prompt de imagen editable; fidelidad v10 a v13 (`visual_action`, atuendos, poses, fondos, props, composición con héroe grande, biblioteca de 821 iconos Tabler, reintento por cobertura); motor de render animado opcional (v11); seguridad de entradas (ENT-1 a ENT-3); voz Qwen3-TTS con voces incluidas y clonación con consentimiento (v14); densidad de escenas por cantidad, ritmo o automático (v15); documentación conciliada.
- Última CI completa (`scripts/ci.sh`) con `ci.sh OK`: sobre `a19e71e`. Después se fusionó documentación, densidad (probada en su rama: `cargo test` 644 pasadas) y diseño. **Repite la CI completa sobre el `main` actual antes de subir.**
- Bundle de la app. La compilación release v15 de `target/macos/Ferimenty.app` incluye la autoría contextual, la prioridad del foco y las referencias de continuidad para sujetos recurrentes. El paquete de `9517275` quedó en `target/macos/Ferimenty-anterior-9517275.app`. [Verificación del bundle](../deploy/macos/README.md#continuidad-visual-en-el-bundle-v15-2026-11-27).

## 2. Decisiones del dueño ya tomadas (no las reabras sin motivo)

- Producto: historias «como de película» con **personas**; también explicadores tipográficos, pixel art, ilustración plana con personaje arquetipo, animales, vehículos, edificios. **Las células ya no son el protagonista por defecto.**
- Al crear el proyecto el usuario elige **paquete de estilo** (sección 3). Estilo predeterminado cuando la idea no da señales: **`personas`** (siempre editable).
- Entidad sin plantilla (camión de bomberos, dragón): **cascada con aviso de calidad**: catálogo del paquete → biblioteca de símbolos → plantilla paramétrica → como último recurso SVG libre del 4B con **aviso visible en el editor** → hueco explícito que el usuario puede rellenar o regenerar.
- `visual_action` es contrato y prompt de imagen editable por escena. Mismo modelo Qwen3-4B por ahora; **calidad antes que velocidad** en escenas, pero medida.
- La memoria de historia (SQLite) es la **fuente única de las entidades** (personajes, animales, vehículos, edificios, lugares, objetos) con descripción visual **estructurada**; cada entidad se dibuja **una vez** y se reutiliza en todas las escenas.
- La cantidad de escenas elegida por el usuario se respeta exacta (v15).
- La clonación de voz es responsabilidad del usuario (texto legal ya alineado; revisión de abogado pendiente).
- Orden de contratos acordado: editor v9, fidelidad, anfitrión; ahora **v16 = estilos y entidades**.
- Primeros paquetes a implementar: el dueño **no eligió** (respondió que se dejara por escrito). **Propuesta provisional: `personas` + `mascotas`** (primera entrega); `pixel`, `tipografico` y `arquetipo` después, en el orden que el dueño prefiera. Confírmalo con el dueño si puedes; si no, sigue la propuesta.

## 3. Qué hacer a continuación (orden recomendado)

Fuente de verdad del plan: `docs/contratos/ESTILOS-Y-ENTIDADES.md` §9 (rebanadas E1 a E11, ≈ 64 días-persona sin medir; la primera entrega útil, E1 a E5b y E7, ≈ 34). Resumen y orden:

1. **E1** `sanitize_entity` en Rust (porte de `bench/entidades/sanear.py`), límites y pruebas **ENT-4** dentro de `scripts/check-security.sh`.
2. **E2** contrato **v16** (aditivo, `serde(default)`, migración al leer): `Project.style_pack`, `StoryContinuity.entities` con descripción visual estructurada, `Beat.place/staging`, `SceneSpec.entities/…`. Proyectos v4 a v15 deben abrir sin migrar a mano.
3. **E3** cargador de paquetes por **datos** (sin recompilar), `GET /style-packs`, selector con vista previa en la creación del proyecto, paquetes `mascotas` (migrado, mismos hashes que hoy) y `personas`.
4. **E4** plantillas paramétricas en Rust (las 12 de `bench/entidades/plantillas.py`, en 3 estilos) y resolutor por catálogo y léxico. Resultado medido: el 4B elige plantilla y parámetros en JSON (≈ 35 tokens, ≈ 4,6 s) y el código dibuja; 42/42 válidas y 41 reconocibles frente a 32/42 válidas y solo 2 reconocibles con SVG libre (≈ 107 s, ≈ 1140 tokens). Es la ruta principal.
5. **E4b** extractor de memoria ampliado (entidades estructuradas, respaldo determinista, `user_edited` no se pisa). **E4c** segmentación con `staging` por beat (quién, dónde, estado; «se acerca un carro» = misma entidad con otra escala en beats consecutivos).
6. **E5** registro de entidades (clave = id de memoria, una entidad un dibujo, hash y revisiones en SQLite con la versión del guion). **E5b** cobertura contra la memoria.
7. **E7** mundo persistente y estado entre escenas (barra 100 % a 69 %, fondo idéntico byte a byte). **E6** pantalla de entidades antes de generar imágenes (obligatoria u opcional: propuesta, visible con «usar tal cual» a un clic).
8. Después: **E8** animación (con el motor v11), paquetes **E9a/b/c** (tipográfico ref 1, pixel ref 2, arquetipo ref 3 de `pruebas/referencias/`), **E10** selección sugerida y explicada, **E11** modo anfitrión (`entity.submit_svg`).

Mejoras relacionadas que quedaron anotadas (no son parte de E1 a E11):

- **Salida estructurada con JSON Schema** (decodificación restringida de Ollama) por rol, empezando por el segmentador: con ≈ 8 palabras por beat el 4B rompió el JSON (`"concept",` en vez de `"concepto": "…"`) en N=10 y ritmo 3 s.
- Ortografía de los títulos con diccionario español (`DBL`, `EXPOSE FOTOS` salieron mal).
- Falsos positivos de la biblioteca por alias (`cuenta` → calculadora): exigir coincidencia exacta del término principal.
- N10 (`cta-end`) sin composición, título repetido con subtítulo, plantilla de comparación sin caso.
- «Dividir» y «unir» escena en el editor (cambian N), editar `densidad` de un proyecto existente desde la interfaz, ritmo con la duración real del guion, justificación del modo automático.
- Guion v8: longitud 114 a 123 palabras frente a la banda 69 a 93, protagonista sin nombre; prompt dice «2.0 palabras por segundo» y el código usa 2.7.
- Experimento de **modelo mayor** (rama `exp/qwen-8b-escenas`, detenida): en Ollama no hay 8B en el catálogo usado; el experimento queda por hacer para el **dibujo de entidades** y la dirección. Primero la decisión de la guía de retoma (techo con modelo grande antes de plantear fine-tuning).
- Ajuste fino: solo después de entidades, decodificación restringida y medir el techo (ver guía de retoma §8).

## 4. Reglas de trabajo (aprendidas en esta sesión; cumplirlas evita horas perdidas)

**Proyecto (`AGENTS.md`)**: lee `docs/continuidad.md`; con cada cambio relevante actualiza los Markdown afectados y añade a `docs/continuidad.md` la decisión, el resultado probado, el comando para reproducirlo, el perfil/entorno de cada prueba, la evidencia enlazada y los pendientes.

**Compilación y memoria (Mac M1 de 8 GB)**
- Usa **siempre tu propio `CARGO_TARGET_DIR`** fuera del árbol compartido (por ejemplo `export CARGO_TARGET_DIR=$PWD/../.target-xyz`) y `cargo -j2`. Compartir `target/` entre árboles de trabajo provocó errores de compilación falsos (campos que no existían en el código).
- PATH: `export PATH="/opt/homebrew/opt/rustup/bin:/opt/homebrew/opt/ffmpeg-full/bin:$PATH"`.
- Un solo recurso pesado a la vez: no compiles con un modelo cargado en Ollama; no cargues el LLM y Qwen3-TTS a la vez; comprueba con `ollama ps`. Ollama.app arranca solo y su `ollama serve` suele estar activo.
- Docker Desktop necesita al menos 6 GiB y 6 CPU para el stack con Ollama dentro de Docker (se descartó usar el LLM dentro de Docker para la app local). No lo dejes configurado con más memoria si no lo usas.
- Libera disco: los destinos de compilación de cada árbol pesan decenas de GB. Llegó a quedar 3,6 GiB libres. Borra `.claude/worktrees/*`, `.target-*` y los destinos de compilación de scratchpad cuando acabes (las ramas ya están fusionadas).

**Uso de agentes (cuota de 5 horas)**: lanzar dos o tres agentes largos a la vez agotó el límite de 5 horas **muchas veces**. Trabaja **de uno en uno**, con commits pequeños que compilen, para que un corte no pierda trabajo. Los worktrees de agentes se limpian con `git worktree remove --force` cuando sus ramas están fusionadas.

**Seguridad**: SVG/HTML generado por un LLM es entrada **no confiable**: saneador estricto, CSP (`script-src` solo por hash), límites ENT-1 y pruebas hostiles. `scripts/check-security.sh` forma parte de `scripts/ci.sh`. No ejecutes el CLI de HyperFrames ni su telemetría: sus guías en `~/.claude/skills/hyperframes/` son solo método.

**Verificación mínima antes de dar algo por hecho**: `cargo fmt --all -- --check`; `cargo clippy -j2 --workspace --all-targets -- -D warnings`; `cargo test -j2 --locked --workspace`; `cargo deny check`; `scripts/check-security.sh`; `node front/tests/contract.mjs`; `scripts/e2e.sh --profile fake` (y con `--scene-authoring single`, y con `--render-engine animated_html`); `python3 -I scripts/check-doc-links.py`; y `scripts/ci.sh` completo antes de subir. Para mediciones visuales: renderiza los PNG y **míralos** (herramienta de lectura de imágenes), con el conjunto *held-out* `bench/fidelidad/narraciones-heldout.json`.

**Bundle de la app.** Construye en una ruta de staging con `deploy/macos/build-app.sh --out ruta/Ferimenty.app` y comprueba el resultado con `deploy/macos/smoke-app.sh ruta/Ferimenty.app`. Para renovar la instalación habitual, archiva el bundle anterior y coloca el verificado en `target/macos/Ferimenty.app`.

**Honestidad**: las cifras de rendimiento y fidelidad de este proyecto son de una corrida por configuración en una Mac de 8 GB con carga variable. No las presentes como tasas; di el ruido. No afirmes que algo «funciona» si solo pasó con el perfil `fake`.

## 5. Lista de verificaciones pendientes (nadie las ha hecho todavía)

1. **Un video completo desde la ventana de la app** (guion → memoria → segmentación → escenas → voz Qwen → MP4) con Qwen real. Hasta ahora las partes se probaron por separado y por línea de comandos.
2. De la ventana nativa a mano: botón rojo, Cmd+W, guardar el MP4 con el panel, subida de muestra de voz.
3. Voz: prueba **auditiva** humana (naturalidad, acento, parecido del clon), modelo 1,7B, español de España y Argentina, Windows/Linux/Docker, descarga completa cronometrada.
4. `node scripts/tests/host-turn.mjs` falla con el binario v14 («guion demasiado corto o vacío (mínimo 20 palabras)»): sin diagnosticar (puede ser el guion de la fixture o una validación nueva). `scripts/smoke-exportaciones.py` falla sin `--no-subtitle-pixels` con FFmpeg 9.1 (luminancia de glifos 0), también en `static_png`.
5. Preferencias del front: el puerto cambia en cada arranque y `localStorage` no persiste; fijar un puerto o guardar ajustes en el servidor.
6. Windows y Linux nativos (shell `wry`/WebView2, Chromium/FFmpeg, voz): solo diseñados.
7. Cloud y pagos (todo lo que necesita al dueño): E2E real de Stripe (`stripe login` y llaves de prueba; el CLI de Stripe 1.55.14 ya está instalado), PayPal (cuenta Business, sandbox, CT-PP), dominio `ferimenty.com` (DNS, HTTPS, correo), textos legales con abogado (Q26), precios (Q1), custodia de la raíz (Q12).
8. Licencias sin leer en la última conciliación: uv, Ollama, eSpeak NG y Chromium/Brave; falta generar el archivo de avisos por crate de Rust (`cargo-about`).
9. Modo «LLM anfitrión» por MCP (`docs/contratos/MCP-LLM-ANFITRION.md`): diseñado, sin implementar.

## 6. Decisiones del dueño que siguen abiertas

De `docs/contratos/ESTILOS-Y-ENTIDADES.md` §10: lista final de rasgos de persona (tonos de piel, peinados, edades, complexiones; sensibilidad cultural y el arquetipo cavernícola), arte propio o encargado para `pixel` y `arquetipo` y fuentes (OFL), pantalla de entidades obligatoria u opcional, presupuesto de tiempo por entidad con SVG libre, titularidad de los SVG generados (con abogado), y orden entre v16 y el modo anfitrión. Del resto: si se activa el modo anfitrión para todos los roles, `single` o `two_stage` en ese modo y si el crítico va en contexto limpio, y si se persigue el ajuste fino y con qué modelo maestro (verifica los términos de uso de sus salidas antes de entrenar).

## 7. Mapa rápido

| Qué | Dónde |
|---|---|
| Plan de estilos y entidades, rebanadas, decisiones | `docs/contratos/ESTILOS-Y-ENTIDADES.md` |
| Problema visual, evidencia, fine-tuning | `docs/contratos/FIDELIDAD-VISUAL-GUIA-DE-RETOMA.md` |
| Densidad de escenas | `docs/contratos/CAMBIO-15.md`, `bench/densidad/` |
| Prueba de viabilidad de entidades | `bench/entidades/` y hojas en `pruebas/entidades/` (en la carpeta local de pruebas) |
| Banco de fidelidad | `bench/fidelidad/` y hojas en `pruebas/fidelidad/` |
| Referencias visuales del dueño | `pruebas/referencias/` |
| Voz Qwen3-TTS | `docs/contratos/VOZ-QWEN-TTS.md`, `docs/voz-clonacion-diseno.md`, `bench/voz/` |
| Seguridad de entradas | `docs/contratos/SEGURIDAD-ENTRADAS.md`, `scripts/check-security.sh` |
| Modo anfitrión | `docs/contratos/MCP-LLM-ANFITRION.md` |
| Registro vivo | `docs/continuidad.md` |

## 8. Prompt de arranque sugerido

> Lee `AGENTS.md`, `docs/instrucciones-para-la-siguiente-ia.md`, el bloque «Estado actual» de `docs/continuidad.md`, `docs/contratos/FIDELIDAD-VISUAL-GUIA-DE-RETOMA.md` y `docs/contratos/ESTILOS-Y-ENTIDADES.md`. Trabaja de uno en uno, con tu propio `CARGO_TARGET_DIR`, commits pequeños que compilen y los Markdown actualizados con cada cambio. Empieza por E1 y E2 del plan (sanitizador de entidades en Rust y contrato v16 aditivo) y sigue el orden de la sección 3. No subas a `origin` sin que el dueño lo autorice. Antes de cada entrega, corre la verificación mínima de la sección 4 y mira las imágenes que generes.

## 9. Actualización del 2026-12-02 (léela antes que las secciones 1 y 3)

- **Estado real:** el trabajo siguió con Codex después de este traspaso. Hay **20 commits más** (`b84c742` a `08b46be`) y **unos 180 archivos sin commitear** (código de escenas, nube, web, bundle, documentación; incluidas modificaciones de `AGENTS.md`). `CONTRACT_VERSION` sigue en 15. **Haz commit de ese trabajo** (revisándolo por áreas) antes de empezar algo nuevo, y repite la CI completa antes de subir. Nada de eso está en `origin`.
- **Reglas nuevas del repositorio** (`AGENTS.md`): las entregas van a `releases/Mac/`, `releases/Web/` y `releases/Windows/` y las capturas y resultados locales a `pruebas/`.
- **El enfoque cambió respecto a la sección 3:** Codex implementó el dibujo local por capas, presets y personas; las rebanadas E1 a E11 siguen siendo un plan válido, pero ahora hay que **reconciliarlas** con lo ya hecho (registro de entidades, plantillas por clase, estado por beat) en vez de empezar de cero. Léelo en `docs/continuidad.md` (entradas del 26 al 29 de noviembre) y en [ESCENAS-FIDELIDAD](contratos/ESCENAS-FIDELIDAD.md).
- **Prioridad nueva, medida:** la verificación independiente del 2026-12-01 mostró que el sistema no representa sujetos que el LLM no conoce (se sustituyen por personas, iconos sin relación o cuadro vacío). **Empieza por el [protocolo de iteración](contratos/FIDELIDAD-PROTOCOLO-DE-ITERACION.md):** respaldo honesto (F1, F2 y F3), sujeto principal obligatorio, plantillas por clase. Mide siempre con el conjunto de comprobación nueva (`bench/fidelidad/fixtures/ideas-ineditas.json` e `inedito-escenas.json`) y no ajustes mirándolo.
- **Herramientas nuevas:** `scripts/e2e-ideas-inedito.py` (recorrido completo desde la idea con casos del fixture) y los fixtures anteriores. El arnés `bench/fidelidad/run_fidelidad.py` solo ofrece un reparto fijo de cinco personajes y sus contadores de llamadas salen en 0.
- **Meta del dueño:** una época de iteración constante hasta poder ayudar a cualquier LLM local a dibujar bien lo narrado. Prueba siempre con más de un modelo local antes de dar algo por logrado.
