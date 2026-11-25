# Contrato v13. Biblioteca de símbolos, recuperación semántica y cobertura dibujable

Cambio aditivo (proceso de docs/14 §4.4). `CONTRACT_VERSION` pasa de 12 a 13 (prueba: `cargo test -p ferimenty-domain` comprueba `CONTRACT_VERSION == 13`). Continúa [CAMBIO-12](CAMBIO-12.md) y [ESCENAS-FIDELIDAD](ESCENAS-FIDELIDAD.md). Sin cambio de modelo (Qwen3-4B instruct). Proyectos v4 a v12 siguen abriendo: todo campo nuevo es opcional. La rama de voz usa v14; esta usa v13.

## Problema

El cuello de botella medido era el catálogo cerrado: 12 de 36 elementos de las 10 narraciones de ajuste no se podían dibujar, y en el conjunto held-out nuevo 20 de 41 (con v12). Un 4B que elige de una lista no puede nombrar lo que no está en ella.

## Decisiones

- **Biblioteca de símbolos**: 821 iconos de Tabler Icons 3.53.0 (MIT, verificado en el paquete npm el 2026-11-24; sin obligación de copyleft). Alternativas descartadas con motivo en [THIRD-PARTY-NOTICES](../../THIRD-PARTY-NOTICES.md) (OpenMoji CC BY-SA obliga a compartir igual; Noto Emoji monocromo es OFL y extraer contornos es dudoso; Twemoji exige atribución y trae otro estilo). Selección curada a mano (`tools/biblioteca/glosario-es.txt`: sustantivos dibujables con términos principales y alias en español); no es todo Tabler. La atribución se muestra también en el pie de las páginas de la app.
- **Saneador estricto** (`ferimenty-playbook/src/icons.rs`, `sanitize_icon`): lista blanca de etiquetas (`path circle ellipse rect line polyline polygon g`) y atributos con valores validados; rechaza script, `href`, `style`, `foreignObject`, entidades, DOCTYPE, CDATA, comentarios, XML roto, anidación y más de 16 KiB o 64 nodos. Lo que sobrevive se vuelve a serializar solo con valores validados. Se aplica al cargar cada icono (uno rechazado nunca llega al catálogo). Pruebas con 35 cargas hostiles: `cargo test -p ferimenty-playbook --test library`. La CSP de la escena no cambia.
- **Adaptador de estilo** (`style_symbol`): disco de un token de paleta (según el id), contorno `--ink` y glifo con trazo grueso redondeado; solo variables del tema, sirve a cualquier estilo.
- **Resolución determinista y registrada** (`fidelity::resolve_element_with`): catálogo propio, después biblioteca (palabras clave y alias sin tildes ni plurales, umbral 0,70), `catalog_gap` solo si nada lo supera. `ResolvedElement` añade `via` (`catalog`, `library`, `user`), `how`, `score` y `alternatives`. El usuario fija un símbolo con `texto @ic-nombre` en el prompt de la imagen.
- **Embeddings**: guardados (`embeddings.bin`, nomic-embed-text, 768 int8, calculados offline) y usables en ejecución (`LlmBackend::embed`, `keep_alive: 0`, vacío si no hay Ollama), pero **apagados por defecto**: en 96 consultas de ajuste (`tools/biblioteca/calibrar.py`) el léxico acertó 90 sin errores ni falsos positivos y el embedding no acertó ninguna que el léxico no resolviera, con 3 a 7 errores según el umbral (nomic es débil en español). Se enciende con `FERIMENTY_SYMBOL_EMBEDDINGS=1` y exige coseno ≥ 0,80 con margen 0,03.
- **Cobertura dibujable**: tras validar la spec, `missing_drawables` (props que pidió la acción visual y sustantivos de la narración que el programa sabe dibujar, máx. 3). Si falta algo que pidió el director, UN reintento del autor con «falta: reloj (prop reloj), balón (prop ic-ball-football)»; si sigue faltando, o si solo faltan sustantivos de la narración, Rust lo compone en un slot libre (`coverage_imposed`) o avisa que no cupo (`coverage_dropped`). `low_coverage` deja de ser un error que repite la escena.
- **Variedad**: `compose` nunca repite el plano de la escena anterior y un personaje solo no recibe plano general sin fondo ambiental; `continuity::check_sequence` avisa de `shot_repeats`, `template_streak`, `expression_stuck`, `palette_drift` y `character_unknown` (evento `sequence_variety`).

## Dominio, puertos y HTTP

| Pieza | Cambio |
| --- | --- |
| `ResolvedElement` | `via`, `how`, `score`, `alternatives` (todos opcionales) |
| `LlmBackend::embed` | método con implementación por omisión (vacío) |
| `CatalogService` | `library_search`, `library_symbol_svg` (implementación por omisión) |
| HTTP | `GET /api/biblioteca?q=&limite=`, `GET /api/biblioteca/{id}/svg` (docs/14 §3.8) |
| Spec | `props[].id` admite `ic-<nombre>`; esquema sin cambio |
| Editor | «Lo que se dibujará» muestra el símbolo, cómo se halló, y permite cambiarlo o buscar otro |

## Verificación

```sh
cargo test -j2 --locked -p ferimenty-playbook --test library --test fidelity
cargo test -j2 --locked -p ferimenty-scene --test composition
cargo test -j2 --locked -p ferimenty-app --test two_stage
python3 -I tools/biblioteca/calibrar.py        # léxico frente a embedding (requiere Ollama con nomic-embed-text)
FIDELIDAD_SET=heldout python3 -I bench/fidelidad/run_fidelidad.py --bin RUTA --out DIR
python3 -I bench/fidelidad/resumen.py [--sin-biblioteca] DIR
```

Mediciones, lectura visual y límites: [ESCENAS-FIDELIDAD](ESCENAS-FIDELIDAD.md#estado-v13-biblioteca-de-símbolos-y-cobertura).

## Pendiente

N10 (`cta-end`) sigue sin composición (no diagnosticado); los símbolos se colocan en los slots de las plantillas y a veces tapan la cara del héroe; falsos positivos de sustantivos por alias («cuenta» da una calculadora); H02 y H04 no se resolvieron; comparación sin caso; embeddings multilingües (un modelo que entienda español) sin evaluar; el cambio de símbolo del editor no se probó en un navegador real (solo el contrato del front).
