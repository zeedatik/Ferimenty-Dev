# Plan: tres modos de IA, conexiones locales y externas, y hardware

Estado: **propuesto** (2026-12-08), sin implementar. Pedido del dueño: que Ferimenty no dependa de que la IA local dibuje bien (aún no lo hace), que el usuario no vea qué motor de voz se usa, que pueda enlazar un LLM local o uno de pago (por MCP, por CLI o por clave de API), que existan tres modos de uso, que el sistema mire el hardware y recomiende un modelo, y que la web sea una de las tres rutas de prueba (Mac, Windows, web). Complementa el [plan de fidelidad](PLAN-FIDELIDAD-IMAGEN-LLM-LOCAL.md) y la [clase del sujeto](FIDELIDAD-CLASE-DEL-SUJETO.md).

## 1. Los tres modos (se elige al crear el proyecto; cada uno con un «?» que al pasar el ratón explica para qué sirve)

| Modo | Qué hace la IA local | Qué hace la IA de pago (si está vinculada) | Para qué sirve |
|---|---|---|---|
| **Optimizado** | Todo el flujo: guion, memoria, segmentación, dirección, voz, ensamblado | **Solo ilustra**: recibe el brief de cada escena (narración, hechos, estilo, lienzo) y devuelve HTML o SVG; la app lo sanea, lo renderiza y lo ensambla | Ahorrar uso de la IA de pago y poder hacer muchos más videos |
| **Detallado** | Voz, ensamblado y lo determinista | **Escribe y critica el guion y hace las imágenes** | La mejor calidad, con más consumo |
| **Híbrido** | Todo desde el inicio con el modelo local elegido | Nada al principio. Al final el usuario marca las escenas que no le gustaron (por ejemplo 3, 8, 11 y 29) y solo esas, con la memoria, van a la IA de pago para mejorarlas; después se exporta | Empezar gratis y pagar solo por lo que no quedó bien |

Además, al crear el proyecto, una casilla **«video semi-animado con muchas imágenes»**: activa el motor `animated_html` (ya existe desde el contrato v11) y la densidad alta de escenas (contrato v15), pensada para usarse con la IA de pago ilustrando.

Si no hay IA de pago vinculada, solo está disponible el Híbrido con IA local (sin el paso final de mejora) y los otros dos modos se muestran desactivados con el motivo.

### Lo que añade el flujo híbrido a la interfaz
Una selección múltiple de escenas con «enviar a mejorar» y una **marcación automática aprobada por el dueño**: la app preselecciona sola las escenas con marcador honesto, sujeto no dibujado, repetición de un plano anterior o baja cobertura (ya las medimos), con el motivo visible en cada una y la posibilidad de desmarcar o añadir otras a mano. Además, la vista previa del proyecto antes de arrancar con **«local» o «suscripción externa»** claramente a la vista.

## 2. Conexiones (en Configuración, sección «Conexiones locales», fuera de la vista principal)

- **Modelo de voz:** se lista solo como «Modelo de voz», con un estado de salud (responde / no responde). **No se muestra qué motor ni qué modelo es** (hoy `VoiceEngineStatus` devuelve `motor` y `modelo` a la interfaz: la vista pública los oculta).
- **Modelo de lenguaje:** sí se muestra cuál está cargado y se puede cambiar. Lo mismo con el de ilustración. Estado de salud de cada uno.
- **Detección automática:** un botón que sondea los puertos habituales y lista los modelos encontrados para elegir (como en NextHelp). Ollama (11434), LM Studio (1234), llama.cpp `llama-server` (8080), Jan (1337), vLLM (8000), LocalAI (8080), KoboldCpp (5001). Todos salvo Ollama hablan el formato compatible con OpenAI (`/v1/models`, `/v1/chat/completions`), así que **un solo conector «compatible con OpenAI»** cubre casi todos; Ollama ya tiene el suyo.
- **Manual de usuario:** una página que explica cómo vincular un LLM concreto (el de lenguaje, no el de voz).
- **Hardware y recomendación:** ver §4.

### IA externa (de pago o de suscripción), tres vías
1. **MCP (el cliente usa Ferimenty):** Claude Desktop, Claude Code y Codex CLI son clientes MCP. Ferimenty ya expone un servidor MCP (32 herramientas); falta el **modo anfitrión** ya diseñado en [MCP-LLM-ANFITRION](MCP-LLM-ANFITRION.md): herramientas para entregar la dirección o el dibujo de una escena. Se comprobó en esta Mac que `claude mcp` y `codex mcp` existen.
2. **CLI (Ferimenty usa el cliente), opción avanzada del usuario:** Ferimenty lanza `claude -p` o `codex exec` en modo no interactivo con el brief de la escena. **Los términos de cada suscripción son responsabilidad del usuario, no de Ferimenty**: al activar esta vía la interfaz muestra un aviso obligatorio («verifica que los términos de tu suscripción permiten este uso») que hay que aceptar, y el manual de usuario lo repite. Ferimenty nunca guarda ni toca las credenciales de esas herramientas, y no promociona esta vía como una función garantizada.
3. **Clave de API:** Anthropic, OpenAI, Google (Gemini ofrece un endpoint compatible con OpenAI), Mistral, OpenRouter y otros. Es la vía más limpia en términos y la más predecible en consumo.

Conectores que se pueden dejar armados para que el usuario solo diga «aquí está el modelo» o pulse «detectar»: **Ollama, compatible con OpenAI (cubre LM Studio, llama.cpp, vLLM, Jan, LocalAI, KoboldCpp y los de pago compatibles), Anthropic y la ruta MCP/CLI**. Pendiente de verificar al integrar cada uno: soporte de salida estructurada (`json_schema`), que varía entre servidores y habrá que sondear con respaldo.

## 3. Seguridad y privacidad (no negociables)
- Todo HTML o SVG que devuelva una IA externa es **entrada no confiable**: pasa por el saneador existente, la CSP por hash y Chromium sin acceso a archivos ni a la red (ya está en ENT-1 a ENT-3). Solo se aceptan etiquetas y atributos de una lista blanca.
- El texto del guion sale a un tercero solo con **consentimiento por proyecto**, y la interfaz dice exactamente qué se envía.
- Un **presupuesto de uso** opcional por proyecto y un contador de tokens estimado antes de arrancar (ya medimos tokens reales con la traza).
- Un caché de ilustraciones por hash: no se paga dos veces por la misma entidad en el mismo estilo (y da consistencia entre escenas).
- Las banderas de fidelidad pasan a configuración de perfil y de proyecto (diseño en la rama `plan/info-config`, aún sin fusionar porque incluye una prueba sin compilar); la traza del LLM nunca se activa en un servidor compartido.

## 4. Hardware primero
Un módulo en Rust (`ferimenty-hw`) que detecta, sin dependencias pesadas: sistema operativo, núcleos y modelo de CPU, RAM, y GPU:
- **macOS:** Apple Silicon con memoria unificada (Metal); el presupuesto es una fracción de la RAM.
- **NVIDIA:** `nvidia-smi` (VRAM y controlador). **AMD:** `rocm-smi` o Vulkan. **Intel o integrada:** `lspci` en Linux, WMI en Windows.
- Una **tabla de recomendación** de modelos de Ollama por memoria disponible (orientativa: ≥ 24 GB → 14B a 32B; 16 GB → 8B o 9B; 8 GB → 4B; menos de 6 GB → 1,5B a 3B; solo CPU → 3B a 4B cuantizado con aviso de lentitud) y el `num_ctx` que cabe.
- Con GPU detectada se recomienda y se comprueba que el modelo cargue ahí (`ollama ps` informa `100% GPU` o `CPU`) y se avisa si cae a CPU por falta de VRAM.

**Qué es cierto y qué no.** La inferencia la hace Ollama (llama.cpp), que elige GPU por sí mismo; Ferimenty no la «optimiza en Rust» por dentro. Lo que sí hace en Rust es detectar, recomendar, ajustar contexto y avisar. Las gráficas integradas de CPU tienen soporte limitado en Ollama (Vulkan experimental): se mide, no se promete. Llevar la inferencia a un motor propio en Rust (`mistral.rs`, `candle` o enlaces a llama.cpp) sería otra fase grande, con el beneficio de funcionar sin Ollama en Windows; se evalúa después.

## 5. Web y servidor (Ubuntu, `zeedatiks1`)
Estado verificado hoy (solo lectura, por SSH): alcanzable, 14 GB de RAM, 207 GB libres, `cloudflared` y Docker activos. **El puerto 8080 sigue ocupado por el proyecto anterior (Mesa de Ayuda, sobre k3s) hasta su retirada después del 10 de diciembre**, así que hasta entonces las pruebas de Ferimenty se hacen en otro puerto de loopback (por ejemplo 127.0.0.1:8081) y se miran con un túnel SSH, sin publicar nada. El equipo no tiene GPU dedicada (Ryzen 5 PRO 2400GE con gráficos integrados): sirve para el backend y el front, y para probar un modelo de 3B a 4B en CPU solo para pruebas y con permiso (carga pesada).

Lo que existe de la web: un sitio estático (`web/`) con inicio, entrar, registro, cuenta, planes, descarga, vincular y «conectar un modelo local», que hoy corre contra un Cloud simulado; el Cloud real (autenticación, vinculación, pagos) está pendiente de E2E. Por tanto **hoy se puede ver la landing y el flujo de inicio de sesión en local con el simulado, pero no está publicado ni conectado a un Cloud real**.

**Decisión que necesito del dueño:** qué es «la web» para el producto: (a) solo el sitio (landing, cuenta, descarga) y la app sigue siendo de escritorio; o (b) también una versión web que ejecute el flujo en el servidor. La (b) cambia el reparto de costes (Chromium, FFmpeg y el LLM correrían en el servidor) y no se debe empezar sin decidirla.

### Evaluación del servidor como base de la infraestructura de Ferimenty
**Sirve para la fase de beta y los primeros usuarios, con condiciones.** A favor: 14 GB de RAM y 207 GB libres alcanzan de sobra para el Cloud (cuentas, suscripciones, descargas) y el sitio, que son ligeros; Docker, el túnel de Cloudflare y WARP ya están; el patrón del servidor (un único frontend publicado, el backend y la base de datos internos) coincide con la arquitectura de Ferimenty, que pone el sitio estático y el proxy a `/v1/*` en el frontend y deja Cloud y MongoDB en la red interna. En contra: es un equipo de casa, **un solo punto de fallo** (corriente, internet, temperatura sin monitoreo), sin UPS, sin GPU, y los cambios de sistema necesitan al humano porque no hay `sudo`. Antes de cobrar a usuarios reales: copias de seguridad cifradas **fuera** del equipo (por ejemplo a S3 con los créditos) con una restauración probada, un monitor externo de disponibilidad, un UPS, y un plan de mudanza a un VPS cuando haya clientes que paguen. No es el lugar para ejecutar la IA de los usuarios. Ajuste del borde: la única regla de tasa gratuita de Cloudflare apunta hoy a `/api/v1/auth/*` del proyecto anterior; Ferimenty usa `/v1/...`, así que se reconfigura al retirar el proyecto anterior.

## 6. Windows
Se compila y prueba en el PC Windows con el release. Lista de comprobación: rutas y candado (sin `mkdir` de shell), detección de Chromium y FFmpeg, la voz (hoy `say` es solo de Mac; en Windows va el motor local de voz o `http`), permisos de la traza, y el detector de hardware con WMI.

## 7. Reparto del trabajo
| Quién | Qué |
|---|---|
| **A (Claude)** | Contratos aditivos (modo de IA, conexiones, vista pública sin motores), interfaz del front (creación con los tres modos y los «?», vista previa, Configuración › Conexiones, selección de escenas para mejorar), manual de usuario, modo anfitrión del MCP, flujo de revisión híbrida, enrutado de la clase del sujeto, plan de servidor y pruebas de web, medición por bloques (con permiso) |
| **B (Codex)** | Tareas Rust pesadas pero acotadas, una por vuelta: (1) B5, plantillas por clase y cascada sin dibujo libre; (2) `ferimenty-hw` y la tabla de recomendación; (3) conector compatible con OpenAI con detección de puertos y listado de modelos, probado con un servidor simulado |
| **Orden** | A fusiona primero los contratos; B construye sobre ellos. Sin Ollama real ni compilaciones simultáneas con una medición |
