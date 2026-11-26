# Ferimenty

Ferimenty convierte una idea en un guion, voz, escenas PNG y un video MP4. El núcleo Rust comparte el mismo pipeline entre la interfaz web, la CLI y el servidor MCP (32 herramientas). Contrato vigente: v14 (`ferimenty version` lo imprime).

Para abrir el núcleo local en modo de prueba, clona el repositorio, entra en su raíz y ejecuta:

```sh
cargo run --locked -p ferimenty -- serve --profile fake
```

Abre `http://127.0.0.1:8787`. El perfil `fake` usa adaptadores deterministas y genera archivos de prueba. Los perfiles embebidos son `fake`, `media` (Chromium y FFmpeg reales con guion y voz simulados), `media-voz` (además, voz Qwen3-TTS real) y `dev-mac` (Ollama, voz Qwen3-TTS con respaldo `say`, Chromium y FFmpeg); `--profile` también acepta la ruta de un TOML de [`deploy/profiles/`](deploy/profiles/dev-mac.toml). En una Mac con Apple Silicon, `deploy/macos/build-app.sh` construye `Ferimenty.app`, que abre el front en una ventana propia.

Comprobación completa local: `scripts/ci.sh` (formato, Clippy, pruebas, licencias, arquitectura, seguridad de entradas, enlaces de la documentación y recorridos con el perfil `fake`).

- [Registro de continuidad](docs/continuidad.md) (empieza por su bloque «Estado actual»)
- [Distribución web y aplicación para Mac](docs/distribucion.md)
- [Construcción y arranque de Ferimenty.app](deploy/macos/README.md)
- [Guía de instalación sin firma (macOS y Windows)](docs/guia-instalacion-sin-firma.md)
- [Arranque Docker privado y pruebas de medios Linux](docs/16-docker-vps.md)
- [Configuración de Claude Desktop y otros clientes MCP](deploy/mcp/README.md)
- [Índice de arquitectura, construcción y decisiones](docs/README.md)
- [Avisos de terceros y licencias](THIRD-PARTY-NOTICES.md)
