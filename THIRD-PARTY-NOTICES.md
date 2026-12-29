# Avisos de terceros

Estado a 2026-11-25 (contrato v14), revisado contra el código de `main`. Este documento separa cuatro categorías según lo que Ferimenty hace con cada componente. «Verificado» significa que la licencia se leyó en un archivo o en la salida de una herramienta de esta sesión, y el comando se indica; lo demás figura como «no verificado».

| Categoría | Qué es | Quién lo distribuye |
| --- | --- | --- |
| A. Distribuido con el binario o el bundle | Dependencias de Rust enlazadas, Tabler Icons, Fluent Emoji, la fuente Inter, el audio de las dos voces incluidas, los embeddings de la biblioteca | Ferimenty |
| B. Descargado por la app en la instalación de la voz | Pesos de Qwen3-TTS, `uv`, CPython y 42 paquetes de Python | La persona lo descarga desde Hugging Face, GitHub y PyPI; Ferimenty fija versión y hash |
| C. Requisitos externos que la persona instala | Ollama y los modelos Qwen3-4B, `nomic-embed-text`, Chromium o Brave, FFmpeg, `say` de macOS | Terceros; Ferimenty los ejecuta como procesos o por HTTP y no los redistribuye |
| D. Solo desarrollo o medición | Herramientas de prueba y bancos | No se distribuyen |

## A. Distribuido con Ferimenty

### Dependencias de Rust

El binario `ferimenty` enlaza **312 crates externos** (árbol de dependencias normales de `cargo metadata --locked`, todas las plataformas). Sus licencias son permisivas: 162 `MIT OR Apache-2.0`, 65 `MIT`, 19 `Apache-2.0 OR MIT`, 18 `Unicode-3.0`, 5 `MIT/Apache-2.0`, 4 `Apache-2.0`, 3 `Unlicense OR MIT`, 2 `Zlib`, 2 `ISC` y combinaciones de `MIT`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Zlib`, `0BSD`, `MIT-0`, `BSL-1.0` y `CDLA-Permissive-2.0`. Dos crates ofrecen además `LGPL-2.1-or-later` como tercera opción; Ferimenty usa la opción `MIT` o `Apache-2.0`. `deny.toml` solo admite esas licencias y prohíbe `openssl` y `native-tls`; `cargo deny check licenses bans sources` pasó el 2026-11-25 (cargo-deny 0.22.0, macOS arm64).

Pendiente antes de publicar un instalador: generar el archivo con el texto y los avisos de copyright de cada crate (MIT, BSD y Apache-2.0 exigen conservarlos al redistribuir el binario). No hay `cargo-about` ni `cargo-license` instalados en el entorno de desarrollo, así que ese archivo **no existe todavía**.

### Fluent Emoji (objetos ilustrados)

- Qué se distribuye: **669 dibujos** del estilo `Flat` de `microsoft/fluentui-emoji` (vía `@iconify-json/fluent-emoji-flat` 1.2.6) en `crates/ferimenty-playbook/assets/library/fe-sprite.svg`, con fichas propias en `fe-fichas.json`. Se pueden repintar colores declarados en la ficha.
- Autor y fuente: Microsoft Corporation, <https://github.com/microsoft/fluentui-emoji>.
- Licencia: MIT; exige conservar el aviso. Texto íntegro en `crates/ferimenty-playbook/assets/library/FLUENT-LICENSE` y abajo. La atribución aparece en la pantalla de avisos de terceros.

```
MIT License

Copyright (c) Microsoft Corporation.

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
SOFTWARE
```

### Tabler Icons (biblioteca de símbolos, contrato v13)

- Qué se distribuye: trazados SVG de **821 iconos** de `@tabler/icons` 3.53.0 (estilo `outline`) en `crates/ferimenty-playbook/assets/library/iconos.json` (campo `icons`; contado con `python3 -I` sobre el archivo). Cada trazado pasa por el saneador estricto y el adaptador de estilo de `crates/ferimenty-playbook/src/icons.rs` antes de dibujarse; el glosario en español y los embeddings son obra de Ferimenty.
- Autor y fuente: Paweł Kuna, <https://tabler.io/icons> (paquete npm `@tabler/icons`).
- Licencia: MIT, compatible con la distribución comercial y sin obligación de licenciar Ferimenty bajo copyleft. Texto íntegro en `crates/ferimenty-playbook/assets/library/TABLER-LICENSE` y abajo. Verificada contra el paquete publicado el 2026-11-24. La atribución se muestra en el pie de `front/index.html`, `front/proyecto.html` y `front/editor.html` (comprobado en el código).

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

### Inter (tipografía del front y del sitio)

- Qué se distribuye: `inter-variable-latin.woff2` en `front/assets/fonts/` (incluido en el bundle de la app) y en `web/public/assets/fonts/` (sitio).
- Autores: The Inter Project Authors, <https://github.com/rsms/inter>.
- Licencia: SIL Open Font License 1.1. Texto íntegro en `front/assets/fonts/OFL-Inter.txt` y `web/public/assets/fonts/OFL-Inter.txt` (verificado: ambos archivos están en el repositorio y empiezan por «Copyright 2016 The Inter Project Authors»). La OFL permite usar y redistribuir la fuente con el producto si se conserva el aviso y el texto de la licencia.

### Voces incluidas «Lucía» y «Mateo»

- Qué se distribuye: `tools/tts-sidecar/voices/qwen-es-f.wav`, `qwen-es-m.wav` y `catalog.json`, el audio de referencia (~17 s cada uno) que el modelo Base usa para hablar.
- Origen: audio **generado** por Qwen3-TTS VoiceDesign (Qwen/Alibaba Cloud, Apache-2.0) a partir de una descripción de texto con `tools/tts-sidecar/design_voices.py`; no copia ni usa grabaciones de personas ni corpus con licencia copyleft. Los nombres son rótulos inventados. Detalle y atribución: [VOZ-QWEN-TTS](docs/contratos/VOZ-QWEN-TTS.md) y [12](docs/12-voces-incluidas.md). La licencia de uso de las salidas del modelo se apoya en la Apache-2.0 declarada por el proyecto; no hay una opinión legal sobre la titularidad de audio sintético (revisión del abogado pendiente).

### Embeddings de la biblioteca

`crates/ferimenty-playbook/assets/library/embeddings.bin` contiene un vector de 768 números (enteros de 8 bits) por símbolo, calculado una sola vez con `nomic-embed-text` (Nomic AI, licencia Apache-2.0, verificada con `ollama show nomic-embed-text --license` el 2026-11-24 y de nuevo el 2026-11-25) sobre las palabras clave en español. El modelo no se distribuye; en ejecución solo se usa, si Ollama está activo, para vectorizar una consulta corta, y los embeddings están apagados por omisión desde v13.

## B. Descargado por la app al instalar la voz de calidad

Nada de esto viaja dentro del instalador: la app lo descarga la primera vez que la persona pide la voz de calidad, con tamaño, versión y SHA-256 fijados en `tools/tts-sidecar/qwen-manifest.json` y `tools/tts-sidecar/requirements-mlx.lock`.

| Componente | Versión fijada | Licencia | Origen y verificación |
| --- | --- | --- | --- |
| Qwen3-TTS-12Hz-0.6B-Base (modelo original, © Qwen / Alibaba Cloud) | conversión `mlx-community/Qwen3-TTS-12Hz-0.6B-Base-8bit`, revisión `50f45ef0047cde7e84c2ef04326acb8ada2436a7` | Apache-2.0 | Campo `licencia` del manifiesto y fichas de Hugging Face consultadas el 2026-11-24 ([VOZ-QWEN-TTS](docs/contratos/VOZ-QWEN-TTS.md#investigación-verificada)); la carpeta de pesos descargada no incluye un archivo de licencia |
| Conversión MLX del modelo (© `mlx-community`) | misma revisión | Apache-2.0 | Igual que arriba |
| Qwen3-TTS VoiceDesign 1,7B | solo en el diseño de las voces incluidas | Apache-2.0 | No se descarga en el uso normal ni se distribuye |
| `uv` (Astral) | 0.13.7, SHA-256 en el manifiesto | MIT o Apache-2.0 según su repositorio (`astral-sh/uv`); **no verificado** en esta sesión (el binario descargado no trae el texto) | `https://github.com/astral-sh/uv/releases/download/0.13.7/uv-aarch64-apple-darwin.tar.gz` |
| CPython (build independiente que instala `uv`) | 3.12.16 | PSF License 2.0 y licencias de sus componentes; hay un `LICENSE.txt` en la carpeta instalada | Ruta de instalación `…/voice-runtime/python/`; texto no reproducido aquí |

Paquetes de Python (42, instalados con `--require-hashes --no-deps --only-binary :all:`). La licencia es la declarada en el `METADATA` instalado (`License-Expression`, `License` o el clasificador, si no hay otro), leída el 2026-11-25 de `…/voice-runtime/venv/lib/python3.12/site-packages/*.dist-info/METADATA` en la Mac de pruebas:

| Paquete | Versión | Licencia |
| --- | --- | --- |
| annotated-doc | 0.0.5 | MIT |
| annotated-types | 0.8.0 | MIT |
| anyio | 4.16.0 | MIT |
| cffi | 2.1.1 | MIT-0 |
| click | 8.5.1 | BSD-3-Clause |
| filelock | 4.2.10 | MIT |
| fsspec | 2026.9.0 | BSD-3-Clause |
| h11 | 0.16.0 | MIT |
| hf-xet | 1.8.0 | Apache-2.0 |
| httpcore2 | 2.16.0 | BSD-3-Clause |
| httpx2 | 2.16.0 | BSD-3-Clause |
| huggingface_hub | 2.4.0 | Apache-2.0 |
| idna | 3.20 | BSD-3-Clause |
| Jinja2 | 3.1.6 | BSD (clasificador «BSD License») |
| markdown-it-py | 4.2.0 | MIT (clasificador) |
| MarkupSafe | 3.0.4 | BSD-3-Clause |
| mdurl | 0.1.2 | MIT (clasificador) |
| miniaudio | 1.72 | MIT |
| mlx | 0.32.4 | MIT |
| mlx-audio | 0.6.5 | MIT |
| mlx-metal | 0.32.4 | MIT |
| numpy | 2.5.4 | BSD-3-Clause AND 0BSD AND MIT AND Zlib AND CC0-1.0 |
| packaging | 26.3 | Apache-2.0 OR BSD-2-Clause |
| pycparser | 3.12 | BSD-3-Clause |
| pydantic | 2.14.3 | MIT |
| pydantic_core | 2.50.4 | MIT |
| Pygments | 2.21.0 | BSD-2-Clause |
| PyYAML | 6.0.3 | MIT |
| regex | 2026.11.9 | Apache-2.0 AND CNRI-Python |
| rich | 15.0.0 | MIT |
| safetensors | 0.8.0 | Apache-2.0 (clasificador) |
| scipy | 1.18.1 | BSD (clasificador «BSD License») |
| sentencepiece | 0.2.3 | Apache-2.0 |
| shellingham | 1.5.4 | ISC |
| sounddevice | 0.5.6 | MIT |
| tokenizers | 0.23.3 | Apache-2.0 (clasificador) |
| tqdm | 4.70.1 | MPL-2.0 AND MIT |
| transformers | 5.22.2 | Apache-2.0 |
| truststore | 0.10.5 | MIT |
| typer | 0.29.0 | MIT |
| typing_extensions | 4.16.0 | PSF-2.0 |
| typing-inspection | 0.4.5 | MIT |

`tqdm` (MPL-2.0 en parte) y `regex` (CNRI-Python) tienen copyleft débil o términos propios; Ferimenty no los modifica ni los redistribuye, solo los instala desde PyPI en la máquina de la persona. Antes de empaquetarlos con un instalador habría que revisar sus obligaciones.

## C. Requisitos externos que instala la persona (no se redistribuyen)

| Componente | Licencia | Cómo se usa | Verificación |
| --- | --- | --- | --- |
| Qwen3-4B instruct 2507 y Qwen3-4B thinking 2507 (Qwen / Alibaba Cloud) | Apache-2.0 | Los carga Ollama; Ferimenty los pide por HTTP en `127.0.0.1:11434` | `ollama show qwen3:4b-instruct-2507-q4_K_M --license` y la variante `thinking` mostraron el texto de Apache License 2.0 el 2026-11-25 |
| `nomic-embed-text` (Nomic AI) | Apache-2.0 | Embeddings opcionales de la biblioteca | `ollama show nomic-embed-text --license`, 2026-11-25 |
| Ollama | MIT según su proyecto | Servidor de modelos, proceso aparte | No verificado en esta sesión |
| Brave, Chrome o Chromium | Propias de cada navegador (Chromium: BSD-3-Clause y componentes) | Se ejecuta como proceso para capturar las escenas | No verificado; el motor de captura no lo enlaza |
| FFmpeg y FFprobe | La compilación `ffmpeg-full` de Homebrew 9.1 declara GPL-3.0-or-later (`brew info ffmpeg-full`; `--enable-gpl --enable-version3 --enable-libx264 --enable-libass` en `ffmpeg -version`) | Proceso aparte (`ffmpeg`, `ffprobe`) con argumentos; no se enlaza ni se incluye | **Si algún día se empaqueta FFmpeg con el instalador, aplica la GPL-3.0 a esa copia y hay que ofrecer su código fuente.** Hoy no se redistribuye |
| `say`, `afconvert` (macOS) y eSpeak NG (imagen Docker) | Software del sistema de Apple; eSpeak NG es GPL-3.0-or-later según su proyecto (no verificado en esta sesión) | Procesos aparte; en Docker, eSpeak va dentro de la imagen del sidecar | Si se publica la imagen de Docker, revisar la GPL de eSpeak NG y de los paquetes Debian que incluye |

## D. Solo desarrollo y medición (no se distribuye)

Mermaid CLI (`@mermaid-js/mermaid-cli`, MIT), `openapi-spec-validator`, Node.js y los scripts de `bench/` y `scripts/` se usan para verificar el repositorio. No forman parte del binario ni del bundle.

## Alternativas evaluadas y descartadas (2026-11-24)

| Biblioteca | Licencia | Decisión |
| --- | --- | --- |
| Tabler Icons | MIT | Elegida: trazo monocromo, sin obligación más allá del aviso de copyright |
| Noto Emoji (fuente monocroma) | SIL OFL 1.1 (paquete `@fontsource-variable/noto-emoji` 5.3.2); las imágenes en color del repositorio de Google están bajo Apache-2.0 | Descartada por ahora: extraer contornos de la fuente es un uso dudoso de la OFL y las imágenes en color no encajan con la paleta |
| Twemoji | CC-BY 4.0 (gráficos) | Posible con atribución; no se usó para no mezclar dos estilos |
| OpenMoji | CC BY-SA 4.0 | Descartada: la cláusula de compartir igual obliga a licenciar derivados bajo la misma licencia |
