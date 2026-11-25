# Avisos de terceros

Ferimenty distribuye los componentes siguientes junto con el binario. Licencias verificadas contra el paquete publicado el 2026-11-24.

## Tabler Icons (biblioteca de símbolos, contrato v13)

- Qué se distribuye: trazados SVG de unos 800 iconos de `@tabler/icons` 3.53.0 (estilo `outline`) en `crates/ferimenty-playbook/assets/library/iconos.json`. Cada trazado pasa por el saneador estricto y el adaptador de estilo de `crates/ferimenty-playbook/src/icons.rs` antes de dibujarse; el glosario en español y los embeddings son obra de Ferimenty.
- Autor y fuente: Paweł Kuna, <https://tabler.io/icons> (paquete npm `@tabler/icons`).
- Licencia: MIT, compatible con la distribución comercial y sin obligación de licenciar Ferimenty bajo copyleft. Texto íntegro en `crates/ferimenty-playbook/assets/library/TABLER-LICENSE` y abajo. La atribución también se muestra en la ayuda de la app (pestaña Acerca de).

```
MIT License

Copyright (c) 2020-2026 Paweł Kuna

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Embeddings de la biblioteca

`crates/ferimenty-playbook/assets/library/embeddings.bin` contiene un vector de 768 números (enteros de 8 bits) por símbolo, calculado una sola vez con `nomic-embed-text` (Nomic AI, licencia Apache-2.0, verificada con `ollama show nomic-embed-text --license` el 2026-11-24) sobre las palabras clave en español. El modelo no se distribuye; en ejecución solo se usa, si Ollama está activo, para vectorizar una consulta corta.

## Alternativas evaluadas y descartadas (2026-11-24)

| Biblioteca | Licencia | Decisión |
| --- | --- | --- |
| Tabler Icons | MIT | Elegida: trazo monocromo, sin obligación más allá del aviso de copyright |
| Noto Emoji (fuente monocroma) | SIL OFL 1.1 (paquete `@fontsource-variable/noto-emoji` 5.3.2); las imágenes en color del repositorio de Google están bajo Apache-2.0 | Descartada por ahora: extraer contornos de la fuente es un uso dudoso de la OFL y las imágenes en color no encajan con la paleta |
| Twemoji | CC-BY 4.0 (gráficos) | Posible con atribución; no se usó para no mezclar dos estilos |
| OpenMoji | CC BY-SA 4.0 | Descartada: la cláusula de compartir igual obliga a licenciar derivados bajo la misma licencia |
