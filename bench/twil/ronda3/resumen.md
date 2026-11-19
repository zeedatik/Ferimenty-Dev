# Ronda 3: Qwen3-4B instruct + prompt detallado v2, 3 pruebas × 4 estilos

Fecha 18-nov-2026. Modelo: `qwen3:4b-instruct-2507-q4_K_M` (Ollama, `num_ctx` 6144, una sola carga, descargado al final: `ollama ps` vacío antes de abrir Brave). Prompt: `autor_escena_detallado_v2.md` (v2 con el esqueleto JSON restaurado; no se tocaron los prompts del producto). Estilos que Ferimenty expone, según `crates/ferimenty-playbook/assets/styles/`: **4** (`simple-eficaz`, `hud-dark`, `flat-night`, `comic-warm`). Bucle real: autor + hasta 2 correcciones con el validador de `ferimenty-scene`; `fallback_spec` si falla. El estilo solo cambia los fondos disponibles y el fondo por fase del catálogo, que el prompt recibe igual que en el producto. Narraciones nuevas: t1 fácil (solo, 1 personaje, 9:16), t2 media (comparación de tamaños con 2 personajes y 1 prop, 16:9), t3 difícil (cifra «3 de cada 10», 2 personajes, 2 props, jerarquía, 9:16).

Hoja general: `hojas/general.png`; por prueba: `hojas/prueba_1.png` a `prueba_3.png`; PNG sueltos en `png/`; datos en `resultados/ronda3.jsonl`, `solapes.json`.

## Resultados [MEDIDO] (n = 12 generaciones: 3 pruebas × 4 estilos, una pasada)

Válida al 1.er intento con autofix, como el pipeline; entre paréntesis, sin autofix.

| Prueba | Estilo | Válida 1.er intento | Intentos | Fallback | Tiempo | Gen. tok/s | Título |
|---|---|---|---|---|---|---|---|
| t1 fácil | simple-eficaz | sí (sí) | 1 | no | 40 s | 12.9 | EL SABIO ABRE UN LIBRO |
| t1 fácil | hud-dark | sí (sí) | 1 | no | 18 s | 13.1 | EL SABIO ABRE UN LIBRO |
| t1 fácil | flat-night | sí (sí) | 1 | no | 17 s | 13.7 | EL SABIO ABRE UN LIBRO |
| t1 fácil | comic-warm | sí (no) | 1 | no | 18 s | 13.6 | EL SABIO ABRE UN LIBRO |
| t2 media | simple-eficaz | sí (sí) | 1 | no | 21 s | 13.2 | ENEMIGO ENORME |
| t2 media | hud-dark | sí (sí) | 1 | no | 21 s | 13.6 | ENEMIGO ENORME |
| t2 media | flat-night | sí (sí) | 1 | no | 20 s | 13.7 | ENEMIGO ENORME |
| t2 media | comic-warm | sí (sí) | 1 | no | 19 s | 13.6 | ENEMIGO ENORME |
| t3 difícil | simple-eficaz | sí (sí) | 1 | no | 22 s | 13.8 | 3 DE CADA 10 IGNORA LA ALARMA |
| t3 difícil | hud-dark | sí (sí) | 1 | no | 20 s | 14.4 | 3 DE CADA 10 IGNORAN LA ALARMA |
| t3 difícil | flat-night | sí (sí) | 1 | no | 21 s | 14.0 | 3 DE CADA 10 IGNORAN LA ALARMA |
| t3 difícil | comic-warm | sí (sí) | 1 | no | 22 s | 13.2 | 3 DE CADA 10 IGNORAN LA ALARMA |

Agregados: 12/12 válidas al primer intento (11/12 sin autofix: en `comic-warm` t1 el modelo puso un prop `libro` que no existe y el autofix lo quitó), 12 intentos en total, 0 fallbacks, tiempo medio 22 s por escena (el primero, 40 s, incluye la carga y el prompt en frío), generación mediana 13,6 tok/s. Memoria: RSS pico 2,96 GB, libre mínimo 14 %, swap máximo 2,73 GB, presión máxima nivel 2.

## Análisis visual por estilo (un solo evaluador, subjetivo)

Hallazgo central: con el mismo beat, Qwen produce **la misma spec en los 4 estilos** (misma plantilla, personajes, props y título; solo cambia el fondo por el de la fase). Los tokens de cada estilo se usan correctamente (nunca eligió un fondo de otro estilo) y la paleta se ve bien aplicada, por lo que las diferencias entre estilos son de paleta y no de calidad de la generación.
- **simple-eficaz:** claro en gancho (blanco), granate en mecanismo, carbón en peligro; el mejor contraste con texto oscuro. Único estilo con un fallo de concordancia en el título de t3 («3 DE CADA 10 **IGNORA** LA ALARMA»; los otros tres escriben «IGNORAN»).
- **hud-dark:** negro y acento cian muy legibles, pero la sombra de los personajes casi no se ve sobre el negro y se parece mucho a flat-night en t1 y t2.
- **flat-night:** noche, vino y petróleo; buena legibilidad con acento amarillo. No usa el `chip` de contexto que lo distingue (`chip` nulo en las 12).
- **comic-warm:** sepia y café; se lee bien y es el único donde el autofix tuvo que corregir algo (prop inexistente `libro`).
- **Fallos que se repiten en todos los estilos:** (1) t1: la escena queda vacía abajo y no hay libro (no existe en el catálogo); (2) t2: relación de tamaños correcta (enemigo 1,2, doctor 0,6) pero el título («ENEMIGO ENORME») omite al doctor y la campana, y la campana toca al enemigo (solape de cajas 0,19); en 16:9 los personajes se ven pequeños; (3) t3 (`title-infographic`): personajes y props son iconos diminutos en una cuadrícula con la mitad inferior vacía; la cifra no es la palabra destacada (el acento cae en «ALARMA») y «doctor pequeño frente a una nube enorme» no se refleja (la nube es igual de pequeña que el resto).
- **Mejor / peor:** no hay un estilo claramente mejor con Qwen; el mejor aspecto general es simple-eficaz por contraste, el que menos se distingue del resto es hud-dark/flat-night, y el único error de texto que depende de la generación está en simple-eficaz t3.

## Recomendaciones de producto
1. **Validar vocabulario y concordancia de los títulos** con un diccionario español (la ronda 2 mostró «GRTA», «GIANT», «DRÓTOR» aceptados como válidos) y, para beats con cifra, exigir la cifra en el título o el `chip` con `accent_word` igual a la cifra.
2. **Comprobar el título derivado de la narración:** debe incluir al menos un sustantivo o personaje de `personajes_presentes`/`concepto` (t2 omitió al doctor y la campana).
3. **Revisor de composición en código, no en el prompt:** usar las cajas del compilador para avisar de solapes (> 15 %), de elementos muy pequeños (t3 usa iconos diminutos) y de lienzo vacío; avisar si una narración dice «enorme/pequeño» y la diferencia de `scale` es < 0,4.
4. **Catálogo:** añadir props frecuentes que faltan (p. ej. `libro`) o instruir al modelo a usar el más parecido; para beats `stat` con 2 personajes y 2 props, evitar `title-infographic` o limitar a 1 personaje.
5. **Límites por estilo:** ajustar la sombra de `hud-dark` (casi invisible) y diferenciar `hud-dark` de `flat-night` (p. ej. sugerir `chip` en flat-night); validar que el fondo pertenece al estilo (ya se cumple).

**Límites:** n = 3 pruebas × 4 estilos = 12 generaciones, una pasada sin repeticiones; el estilo no cambió las specs, así que las 4 columnas no son muestras independientes; revisión visual de un solo evaluador y subjetiva; solapes medidos con cajas rectangulares (sobreestiman); carga de la Mac moderada (swap inicial de 2,5 a 2,7 GB).
