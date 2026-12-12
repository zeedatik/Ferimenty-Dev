# Notas del agente de interfaz de cuenta

## Hecho
- `front/js/nucleo/cuenta.js`: textos de cuota/plan, flujo «Iniciar sesión» (código grande, cuenta regresiva, sondeo cada 2 s, «Abrir de nuevo», estados expirada/error/sin conexión, retomar tras recargar), `botonVerPlanes`.
- Asistente: nuevo paso 2 «Tu cuenta» (7 pasos). `pasoInicial` manda al paso 2 si `arranque.cuenta.decidido` es falso. La guardia no exige cuenta. «Continuar sin cuenta» nunca bloquea (si el servidor falla, sigue igual).
- Configuración: sección «Tu cuenta» arriba (`front/js/pantallas/cuenta-config.js`, segundo módulo de `configuracion.html`; el resto de la pantalla es de `configuracion.js`). Estado, plan, cuota, Iniciar/Cerrar sesión (con confirmación), Administrar, Ver planes.
- Proyectos: cuota corta junto a «Nuevo proyecto» (solo con tope). `quota_exceeded` en `errores.js` + «Ver planes» en el aviso de etapa (`pipeline.js`). Arreglo colateral: el aviso de error al lanzar una etapa se borraba al recargar; ahora se muestra después de `cargar()`.
- Mock: contrato completo de `/api/cuenta*`; flags `--cuenta-sin-conexion`, `--cuenta-expira`, `--cuenta-cuota`; `GET /__mock/cuenta?...` reconfigura en caliente (ver cabecera de `server.mjs`).
- docs/14 §3.8: filas de `/api/cuenta*`. PRIMER-ARRANQUE.md actualizado.
- macOS: `ferimenty://` en `Info.plist`; `Launcher.swift` acepta solo `ferimenty://cuenta-vinculada` exacto (al frente + recarga). Los enlaces https ya salían al navegador del sistema (`createWebViewWith`/`decidePolicyFor` + `openExternally`); no hizo falta cambiarlo. `smoke-app.sh` comprueba el esquema.

## Decisiones
- «Abrir de nuevo» es un enlace `target=_blank rel=noopener` a `url` (https). Tras recargar, `GET /api/cuenta/vincular` no trae `url`: se reconstruye con `origen` si tiene forma de dominio o https; si no, no hay enlace.
- Error de red o 5xx al vincular se trata como «sin conexión» (mensaje amable); otros errores, mensaje genérico con reintento.
- `quota_exceeded` se identifica por `code`, cualquiera sea el estado HTTP (el mock usa 429).

## No verificado
- Nada probado contra el backend Rust real ni con la web real (el redirect a `ferimenty://cuenta-vinculada`).
- El manejador de `ferimenty://` compila y el smoke pasa, pero no se probó en una ventana real (`open ferimenty://cuenta-vinculada`) ni que macOS registre el esquema tras instalar.
- Lectores de pantalla no probados (solo roles/aria revisados en código).
- El código vencido real depende de `expira_en` del servidor (reloj local).
- `shots.mjs` contra el mock: 2 fallos que no son de cuenta: «estado del sistema visible» (carrera de carga) y un 422 en consola de `/api/arranque/conectar-ia` (mock). El mock tampoco implementa `/api/configuracion/*` ni `/api/estilos*` de `main`, por eso Configuración muestra «Reintentar» en esas secciones en las capturas.
- No se corrió `cargo test` (no se tocó Rust).

## Pendiente
- Cuando exista el backend: probar el flujo completo y el estado `sin_conexion` real.
- Mostrar la cuota restante también en la vista de proyecto, si se desea.
