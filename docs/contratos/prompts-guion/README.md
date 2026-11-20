# Borradores de prompts del guion por esfuerzo

Borradores de diseño de [GUION-ESFUERZO.md](../GUION-ESFUERZO.md). No son assets del producto: no se cargan desde `crates/` y no se han probado con ningún modelo. Al implementar (paso 4 del plan) se copian a `crates/ferimenty-playbook/assets/prompts/` con otro nombre y se prueban con el plan empírico.

| Archivo | Rol | Esfuerzo |
|---|---|---|
| [escritor-bajo.md](escritor-bajo.md) | Escritor | bajo |
| [escritor-medio.md](escritor-medio.md) | Escritor | medio |
| [escritor-alto.md](escritor-alto.md) | Escritor | alto |
| [critico.md](critico.md) | Crítico (rúbrica con criterios discretos) | los tres (el modo alto añade una sección) |
| [extractor-memoria.md](extractor-memoria.md) | Extractor de memoria (arquitectura B) | los tres, con profundidad distinta |

Marcadores `{{...}}`: los rellena código Rust antes de enviar el prompt; el modelo nunca los ve sin sustituir. Los bloques `<!-- SOLO A -->` y `<!-- SOLO B -->` de los escritores indican la salida según la arquitectura elegida (la recomendada es B, solo texto).

Decisión del dueño (2026-11-19): se implementa la arquitectura B. Los bloques `SOLO A` de los escritores se descartan al copiar los prompts al producto, y el rango de palabras viene del código (2,7 palabras por segundo).
