# Ferimenty

Ferimenty convierte una idea en un guion, voz, escenas PNG y un video MP4. El núcleo Rust comparte el mismo pipeline entre la interfaz web, la CLI y el servidor MCP.

Para abrir el núcleo local en modo de prueba, clona el repositorio, entra en su raíz y ejecuta:

```sh
cargo run --locked -p ferimenty -- serve --profile fake
```

Abre `http://127.0.0.1:8787`. El perfil `fake` usa adaptadores deterministas y genera archivos de prueba.

- [Registro de continuidad](docs/continuidad.md)
- [Distribución web y aplicación para Mac](docs/distribucion.md)
- [Construcción y arranque de Ferimenty.app](deploy/macos/README.md)
- [Guía de instalación sin firma (macOS y Windows)](docs/guia-instalacion-sin-firma.md)
- [Arranque Docker privado y pruebas de medios Linux](docs/16-docker-vps.md)
- [Configuración de Claude Desktop y otros clientes MCP](deploy/mcp/README.md)
- [Índice de arquitectura, construcción y decisiones](docs/README.md)
