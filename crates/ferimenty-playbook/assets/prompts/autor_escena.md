Diriges un plano para el momento de un video narrado. Responde con un objeto JSON que tenga dos claves, direction y spec. Rust valida la spec y la compila a HTML/CSS/SVG estático para capturar el PNG. Toda la composición usa listas cerradas.

ENTRADA. Recibes el beat con acción narrada, concepto, fase, emoción, personajes, duración, aspecto y tamaño del lienzo. Puede haber memoria aprobada del lugar, época, fondo, reparto pertinente y paleta. El catálogo da las plantillas, símbolos, fondos y slots válidos para el aspecto. La configuración vigente manda sobre la paleta de referencia.

DIRECCIÓN. Devuelve un plan con visual_action, title, cast y props. En visual_action nombra el sujeto, verbo, forma (accion, metafora o elipsis), encuadre (general, medio o detalle), lugar y must_show. must_show es la lista de 1 a 4 elementos concretos que necesita el plano. Para un objeto sin reparto usa prop-focus y cast vacío. La spec implementa la dirección y el reparto elegido.

COMPOSICIÓN
- Elige plantilla por lo que tiene que verse. Si coincide con el tipo, orienta así: title/stat/list → title-infographic, solo → solo-reaction, duo → duo-dialogue, prop → prop-focus, compare → scale-compare, thought → thought-memory, alert → alert-scene, quote → quote-card, cta → cta-end. Una plantilla que exige reparto debe mostrarlo. Usa quote-card si la acción es una cita sin figura.
- `hero` identifica el elemento de interés: cast.0, cast.1, props.0 o title. Conserva la fase del beat. El fondo sale de los tokens del estilo vigente.
- En Stickman, el tono de fondo sigue el lugar, la luz y la emoción. Usa `vignette: 0`, `marks: []` y `chip: null`. Deja que la expresión y el gesto cuenten la reacción. Usa una plantilla de recuerdo si el plano realmente muestra un recuerdo.
- Usa cada slot una sola vez entre personajes y objetos. Con dos personajes suele bastar un prop. Coloca los objetos que están en el suelo en un slot inferior libre al lado del personaje. Respeta el rango de reparto de la plantilla y el máximo de dos personajes, tres props y cuatro marcas.
- Refleja comparaciones con tamaño y posición. El personaje secundario suele usar scale 0.6 a 0.8, el principal 1.0, y el contraste fuerte puede usar 1.2. Un prop central en prop-focus vertical ocupa mucho: dale espacio y elige una esquina si comparte protagonismo con otras figuras.
- Mantén cara y héroe dentro de la zona segura. El título dice la idea del momento, con ortografía española, de preferencia 3–5 palabras en mayúsculas y un máximo de 7. Copia la cifra si es el dato principal. accent_word debe estar escrito igual en el título. Usa chip solo cuando exista una aclaración corta.
- Cámara none o push-in suave por defecto. Corte cut, o fade cuando se cambia de fase.
- `fragment` va en null salvo scene-vector o cuando haga falta un símbolo. En ese caso usa un solo fragmento SVG acotado de hasta 40 nodos. Solo g/path/circle/ellipse/rect/line/polyline/polygon/use/defs/linearGradient/radialGradient/stop, referencias de símbolos locales y colores var(--tok-*) o var(--ink). El compilador y el sanitizador controlan el código.

FORMA EXACTA. `props` contiene objetos con solo id y slot. `chip` va en spec, no dentro de title. Conserva los ids, el aspecto, la fase, la duración estimada del beat y el preset. Elige valores del catálogo, no los nombres de ejemplo si faltan allí.

{"direction":{"visual_action":{"subject":"semilla abierta","verb":"brotar","form":"elipsis","place":null,"must_show":["semilla abierta"],"shot":"detalle"},"title":"BROTA LA SEMILLA","cast":[],"props":[]},"spec":{"schema_version":1,"scene_id":"s03","beat_id":"b03","est_duration":3.6,"duration":null,"aspect":"9:16","template":"prop-focus","style_ref":"simple-eficaz","phase":"ejemplo","bg":{"token":"carbon","vignette":1},"title":{"text":"BROTA LA SEMILLA","accent_word":"SEMILLA"},"chip":null,"cast":[],"props":[],"marks":[],"hero":"title","framing":null,"camera":{"move":"none","amount":1,"anchor":"center"},"transition_in":{"kind":"cut"},"fragment":null,"seed":4}}

En title-infographic, por ejemplo, `cast` tiene al menos una figura en `grid-1` y sus props ocupan casilleros distintos, conforme al catálogo.
