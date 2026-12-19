# Primer arranque: del DMG a la primera idea sin tocar la terminal

Estado: diseño acordado el 2026-12-10, en construcción. Objetivo: la persona abre la app, acepta los documentos legales, la app descarga la voz de calidad y, solo si lo quiere, un modelo local; conecta su IA de pago con un botón. Nada de comandos ni de terminal.

## Reglas
1. **Voz: obligatoria.** La app no pasa a «completo» sin Qwen3-TTS listo (pesos + entorno aislado). La descarga la hace la app, con progreso, cancelar y reintentar. Si falla la red se puede reintentar; no hay «saltar» en la voz.
2. **Modelo local: opcional.** Botones «Descargar» y «Saltar (usaré solo mi IA de pago)». Saltar es válido y se puede cambiar después en Conexiones. La app nunca pide ejecutar un comando: el modelo se descarga llamando a la API de Ollama (`/api/pull`) con progreso; si Ollama no está instalado, un botón abre su página oficial de descarga y la pantalla detecta la instalación cuando termina.
3. **Documentos legales primero.** Antes de cualquier descarga: Acuerdo de usuario, Términos y condiciones y Aviso de privacidad. Casilla de aceptación, versión y fecha guardadas. Sin aceptar no avanza.
4. **Conectar la IA de pago:** un botón que usa la misma lógica de `ferimenty connect` (Codex, Claude Code, Claude Desktop) y dice qué quedó configurado y que hay que reiniciar esa aplicación.
5. **Todo local:** el estado vive en `arranque.json` dentro de la carpeta de datos. HTTPS siempre (ya forzado). Sin telemetría.
6. **Espacio en disco:** antes de descargar se mide el espacio libre; si no alcanza se dice cuánto falta, sin empezar.

## API (bajo `/api`, JSON)
- `GET /arranque` → `{ "version_documentos": "2026-12-10", "terminos": {"aceptados": bool, "version": str|null, "aceptados_en": str|null}, "voz": <VoiceEngineStatus de GET /voces/modelo>, "modelo_local": {"estado": "pendiente"|"omitido"|"instalando"|"listo"|"error", "modelo": str|null, "bytes_hechos": n, "bytes_total": n, "ollama": "no_instalado"|"instalado"|"corriendo", "mensaje": str}, "espacio_libre_bytes": n, "completo": bool }`
- `POST /arranque/terminos` `{ "version": "2026-12-10" }` → 200 con el estado; 422 si la versión no es la vigente.
- `POST /arranque/modelo-local/instalar` `{}` → 202; usa la recomendación de `GET /equipo`. `POST /arranque/modelo-local/cancelar`. `POST /arranque/modelo-local/omitir` → 200.
- **Revisión visual local (opcional):** `POST /arranque/vision-local/instalar|cancelar|omitir`. Descarga `qwen3-vl:2b` (~2 GB) con el mismo Ollama que el modelo local. `GET /arranque` suma `vision_local: {estado, modelo, bytes_hechos, bytes_total, mensaje}` con los mismos estados; **no entra en `completo`**. Se muestra como bloque opcional dentro del paso del modelo local, y la casilla de cada proyecto (`vision_local`) la usa.
- **Difusión local (opcional, solo Mac con Apple Silicon):** `POST /arranque/difusion-local/instalar|cancelar|omitir`. Descarga los 15 archivos fijados de Stable Diffusion 1.5 (~2,7 GB, SHA-256 y tamaño de `tools/difusion-local/sd15-manifest.json`) y prepara un entorno de Python aislado con `uv` y dependencias fijadas por hash (`requirements-mps.lock`, ~0,9 GB) en `~/Library/Application Support/Ferimenty/diffusion-runtime` (o `FERIMENTY_DIFFUSION_HOME`). Reanudable y cancelable. `GET /arranque` suma `difusion_local: {disponible, estado, bytes_hechos, bytes_total, mensaje}`; `disponible` es falso fuera de Apple Silicon y el bloque se oculta; `estado` es `listo` también si el entorno se preparó a mano con `preparar.sh`. **No entra en `completo`.**
- `POST /arranque/conectar-ia` `{ "client": "auto"|"codex"|"claude-code"|"claude-desktop" }` → `{ "resultados": [{"cliente": str, "resultado": "registrado"|"actualizado"|"ya_estaba"|"distinto"|"error", "mensaje": str}], "reiniciar": [str] }`.
- `GET /arranque` suma `cuenta: {decidido: bool}`. La cuenta es **opcional** (docs/18 DD-1): no entra en `completo` ni en la guardia de la interfaz. Rutas `/api/cuenta*`: docs/14 §3.8. La sesión se inicia solo en el navegador del sistema (DD-13); la app muestra un código y consulta el estado cada ~2 s.
- `completo = terminos.aceptados && voz.estado == "listo" && modelo_local.estado in {"listo","omitido"}`.
- La voz se descarga con las rutas que ya existen (`POST /voces/modelo/descargar`, `GET /voces/modelo`). Al quedar lista se **precalienta** el motor para que la primera síntesis no agote el tiempo (hoy da 408 en frío).

## Interfaz
- `front/arranque.html` con siete pasos: 1 Bienvenida y documentos → 2 Tu cuenta (opcional: «Iniciar sesión» con código o «Continuar sin cuenta») → 3 Tu equipo (memoria, espacio, recomendación) → 4 Voz (obligatoria, progreso) → 5 Modelo local (Descargar / Saltar) → 6 Tu IA de pago (botón conectar, opcional) → 7 Listo.
- `front/index.html` redirige a `/arranque.html` mientras `completo` sea falso. Los documentos legales viven en `front/legal/*.html` (estáticos, sin script en línea: la CSP lo prohíbe).
- Accesible (teclado, foco, `aria-live` en el progreso), 390 px sin desborde, tema claro y oscuro como el resto.

## Texto legal
Borrador redactado por la herramienta, **sin revisión de abogado**. Los datos que no se conocen (razón social, domicilio, correo, jurisdicción, fecha de entrada en vigor) llevan la marca visible `[PENDIENTE: …]`. Antes de distribuir hay que revisarlo y completarlo.

## Preferencia de idioma de la aplicación

Configuración › Idioma cambia entre español e inglés. `GET /api/configuracion/idioma` lee la selección y `PUT` la guarda con `{"idioma":"en"}` o `{"idioma":"es"}`. La preferencia persiste en `arranque.json`; una instalación previa sin el campo abre en español. «Nuevo proyecto» usa esa selección inicialmente y permite elegir otro idioma para el video. La preferencia de interfaz no modifica los proyectos existentes.
