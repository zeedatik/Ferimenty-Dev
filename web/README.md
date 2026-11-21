# Sitio de Ferimenty en desarrollo

El sitio estático genera las páginas desde `web/src/pages/`, los borradores de `docs/legal/` y la guía de instalación. El JavaScript, los estilos, las fuentes y la marca en `web/public/` son fuentes del sitio. El HTML generado, `_headers`, `robots.txt`, `sitemap.xml` y las capturas de prueba se conservan como salida local. La configuración incluye un dominio de ejemplo y el manifiesto de descarga indica que aún no hay una versión publicada.

Desde la raíz del repositorio, con Node.js:

```sh
node web/scripts/build.mjs
node web/tests/links.mjs
node web/tests/csp.mjs
node web/tests/contract.mjs
```

En macOS arm64, Node.js 26.13.0 y una copia de la base `4718603` con estos cambios, el build generó 34 archivos. Pasaron 1.049 comprobaciones de enlaces y 225 comprobaciones del OpenAPI provisional con el mock, que ejercitó 23 operaciones y reportó cuatro rutas propuestas. La comprobación CSP reportó cinco incidencias en los enlaces canónicos del dominio de ejemplo. El servicio Cloud, los pagos reales y el test de interoperabilidad IOP-1 quedan pendientes. [Handoff del contrato](../docs/contratos/HANDOFF-CODEX-CLOUD.md)
