# Notas de N2a (Escenas, slice C)

> Debería vivir en `docs/contratos/NOTAS-N2a.md`, pero `scripts/check-ownership.sh C` no deja a C escribir en `docs/`. A debe moverlo al integrar.

## API (ferimenty-scene)
`validate_spec(&Value, &StyleConfig) -> ValidationReport`, `sanitize_svg(&str) -> Result<String, Vec<ValidationIssue>>`,
`autofix(SceneSpec, &ValidationReport) -> (SceneSpec, Vec<String>)`, `compile_to_html(&SceneSpec, &StyleTokens, &AssetCatalog) -> CompiledScene`,
`fallback_spec(&Beat, &StyleConfig) -> SceneSpec`, `spec_hash`, `COMPILER_VERSION = "scene-compiler/1"`.
`StyleTokens` y `AssetCatalog` viven en `ferimenty-playbook` (reexportados por `scene`): `StyleTokens::load(preset, acento)` y `AssetCatalog::embedded()`.
`CompiledScene { html, root_id, expected_size, metrics_script_present }`.

## Códigos de error estables (`ValidationIssue.code`)
Errores: `schema`, `text_overflow`, `empty_title`, `unreadable_at_576`, `low_contrast`, `out_of_safe_zone`, `too_many_cast`, `too_many_props`,
`too_many_marks`, `duration_out_of_range`, `fragment_rejected`, `missing_fragment`, `unknown_asset`, `unknown_token`, `unknown_style`, `bad_slot`,
`slot_conflict`, `bad_hero`, `html_not_supported`. Advertencias: `accent_not_found`, `template_mismatch`, `aspect_mismatch`.
Los códigos del plan que NO emite `scene` (requieren la captura): `font_missing`, `blank_image`, `clipped_edges` (los emite el adaptador de captura).
`metrics` del informe: `title_lines`, `title_size_px`, `title_pct_height`, `title_px_at_576` (>= 46 exigido por docs/02 §7), `cast`, `props`.

## Contrato HTML para el capturador (Slice H)
- Lienzo exacto `expected_size`; raíz `#<scene_id>-root` (captura de ese elemento o de la página; `html/body` miden lo mismo y `overflow:hidden`).
- Un único `<script>` constante define `window.__scene = { ready: Promise<true> (document.fonts.ready), metrics(): [{id, kind, x, y, w, h, sw, cw}] }`
  para los elementos `[data-m]` (`title`, `chip`, `label`). Desborde horizontal de texto: `sw > cw`. Esperar `await window.__scene.ready` antes de capturar.
- Sin red, `url()`, `@import`, animaciones ni transiciones: el HTML es determinista y se verifica en tests (<= 150 líneas).
- Fuentes: la pila es `"League Gothic","Oswald","Impact","Avenir Next Condensed","Arial Narrow",sans-serif`. No hay archivos de fuente en el repo;
  en macOS cae a Impact/Avenir Next Condensed. Si H agrega `@font-face` a `assets/fonts/`, el modelo de ancho (`char_w = 0.46 em`) es conservador para Impact; con Oswald
  (más ancha) conviene vigilar `sw > cw`.
- `include_dir!` no detecta archivos NUEVOS en `assets/`: tras añadir uno, `touch crates/ferimenty-playbook/src/lib.rs`.

## Captura con Brave headless (verificada, N4 [VERIFICAR] resuelto)
```
"/Applications/Brave Browser.app/Contents/MacOS/Brave Browser" --headless=new --disable-gpu --hide-scrollbars \
  --force-device-scale-factor=1 --window-size=1080,1920 --screenshot=/ruta/s07.png file:///ruta/s07.html
```
Escribe el PNG de 1080x1920 en ~3 s (el log de `CVDisplayLinkCreateWithCGDisplay failed` es ruido inofensivo). Para 16:9 usar `--window-size=1920,1080`.
Con `--force-device-scale-factor=2` sale el master 2x. Volcar HTML de ejemplos:
`FERIMENTY_DUMP_DIR=/ruta cargo test -p ferimenty-scene --test n2a -- --ignored dump_html`.

## Decisiones
1. Plantillas como datos (`assets/templates/*.json`): geometría por aspecto (`v` 9:16, `h` 16:9) con slots `[cx, cy, size]`; el compilador es genérico. Slots válidos por plantilla (`bad_slot` si no existe).
2. Símbolos en `assets/symbols/*.svg` (`<symbol>` de 200x200) + `catalog.json`. Personaje = brazos + cuerpo (`c-<id>`) + cara (`f-<expresión>`) + overlay opcional (`c-<id>-o`);
   pose = transformación (front, side, peek, jump, slump). Colores solo `var(--tok-*)`, `var(--ink)` y `--skin/--skin-d` (los define el compilador por personaje).
3. Fragmentos nivel 2: ids de la biblioteca o alias (`#bell`, `#flower`...) resueltos al símbolo; ids propios y `url(#id)` se prefijan con el `scene_id`.
4. Estilos: `simple-eficaz` (paleta Zeedatik: tinta #1e2026, marfil #f8f6ef, carbón #2c2f38) y opcionales `hud-dark`, `flat-night`, `comic-warm`
   (solo cambian paleta/fondos; las plantillas de A/B/C del doc 02 no existen aún porque el enum `Template` es de A).
5. `low_contrast` se calcula con el acento efectivo (`StyleConfig.acento` o el del fondo) contra el fondo: umbral 3:1 (titular grande). El texto base se verifica en tests del playbook (>= 4.5:1).
6. `html` (modo HtmlExperimental) se rechaza con `html_not_supported` en N2a.
7. `autofix` no necesita el `StyleConfig`: usa `spec.style_ref`; no puede arreglar `schema`/`unknown_style` (requieren LLM o el proyecto).
