# Notas de N7 (servidor MCP, slice K)

## Versión de protocolo y SDK [VERIFICAR] -> verificado
- SDK: `rmcp` 3.11.0 (Apache-2.0), fijado en `Cargo.lock`. Su `ProtocolVersion::LATEST` es **2026-07-28**; soporta además 2025-11-25, 2025-06-18, 2025-03-26 y 2024-11-05.
- Prueba real (`node scripts/mcp-smoke.mjs --profile fake`): `server/discover` anuncia 2026-07-28 y las peticiones llevan metadatos `_meta` sin `initialize` ni sesión. `--legacy` hace `initialize` con 2025-11-25 y completa el mismo flujo (en esa revisión `structuredContent` solo admite objetos: las listas se envuelven en `{scenes}`/`{voices}`).
- `npx -y @modelcontextprotocol/inspector --cli <ferimenty> mcp --profile fake --method tools/list` (inspector 2.15.0) lista las 24 herramientas. No se vio qué revisión negocia el inspector (solo imprime el resultado).
- Transporte HTTP streamable: `http_router` (axum + `StreamableHttpService`, sin sesiones, respuesta JSON, token de portador, `Host`/`Origin`, solo loopback). Test en `transport.rs`. **Pendiente**: montarlo en `ferimenty serve --mcp-http` (N5, slice A/I) y aplicar la regla TLS de docs/11 §6.2 antes de exponerlo fuera de loopback.

## Desviaciones de propiedad (a revisar por A; ver CAMBIO-3)
El commit `feat(mcp)` tocó, además de `crates/ferimenty-adapter-mcp/`: `ferimenty-ports` (`cancel_job`, `submit_scene_spec_with_level`, `capture_scene_with_report`), `ferimenty-app` (transición AUDIO_LISTO -> IMAGENES_LISTAS con PNG vigentes, captura full), prompts MCP y `src/lib.rs` del playbook, `arch.rs`/docs/14 §1.1 (dependencias externas del adaptador), `crates/ferimenty/src/main.rs` (subcomando `mcp`) y `scripts/mcp-smoke.mjs`. Se hizo para poder cerrar el flujo extremo a extremo; A decide si lo acepta tal cual o lo reparte a F/C/G.
