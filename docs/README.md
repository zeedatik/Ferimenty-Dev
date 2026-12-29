# Ferimenty — Documentación base

[Idiomas, portadas, videos importados y montajes propios](integracion-variantes-portadas-y-montajes.md) · [Guía de montaje para las IA](montaje-agentes.md)

[3D · Codificación por clip, geometría compartida y edición parcial por MCP](estado-3d-y-tiempos.md#codificación-por-clip-geometría-compartida-y-edición-parcial) · [Cómo corregir una escena](direccion-agentes-3d.md#corregir-un-detalle-sin-reenviar-la-escena)

[Vistas previas en caché y renderizado progresivo](estado-3d-y-tiempos.md#vistas-previas-y-renderizado-progresivo) · [Guía de integración](integracion-3d-agentes.md#caché-y-clips-en-segundo-plano)

[Rendimiento del editor y de escenas compartidas](estado-3d-y-tiempos.md#imagen-del-editor-y-comprobación-de-escenas-compartidas)

[Dirección libre para agentes 3D · Intención, diseño, ritmo y revisión](direccion-agentes-3d.md)

[Dirección de objetos y encuadre antes de la vista previa](estado-3d-y-tiempos.md) · [Guía de agarres](biblioteca-3d.md#objetos-en-la-mano-y-dirección-de-la-acción)

[Próxima compilación · Componentes 3D, paquete Mac y verificación MCP](integracion-3d-agentes.md#próxima-compilación-de-ferimenty)

[Prueba breve de patas articuladas y detalle de calle](descubrimiento-3d.md#criaturas-bípedas-y-detalle-de-calle)

[Acción inicial, encuadre por sujeto y descubrimientos · El helado fugitivo](descubrimiento-3d.md)

[Dirección por palabra y apoyo de pies · Entrega exprés](direccion-vertical.md)

[Movimiento natural, anticipación y entorno · Ensayo de Rayo](movimiento-natural-3d.md)

[Encuadre, desplazamiento y contacto en 3D](puesta-escena-3d.md) · [Ensayo autónomo de Rayo](../pruebas/agente-escena/README.md)

[La dieta del pastel · Prueba autónoma con el MCP 3D](../pruebas/agente-3d/README.md)

[Dirección 3D por palabra, continuidad, revisión MCP y piloto de la palanca](direccion-palanca.md)

[Actuación facial v2 y diálogo](direccion-3d.md#actuación-de-rostro-y-diálogo-en-v2) · [Pruebas de Nico y Lía](../pruebas/3d-actuacion/README.md)

[Próxima compilación 3D en Mac y conexión de RGB24 con el ensamblador](relevo-3d-1080p.md)

[Dirección por escena, anatomía de bloques y revisión de movimiento](direccion-3d.md) · [Video de la gallina](../releases/Mac/Ferimenty-Gallina-v2.mp4)

[Guía de integración del motor 3D para el siguiente agente](integracion-3d-agentes.md)

[Avenida, articulaciones y fonemas](motor-3d.md#avenida-articulaciones-y-fonemas) · [Video de prueba](../releases/Mac/Ferimenty-3D-avenida.mp4)

[Mallas trianguladas, exteriores y voz](motor-3d.md#mallas-y-exteriores) · [Prueba de contacto y diálogo](../pruebas/3d-mallas/README.md)

El [motor externo 3D en Rust](motor-3d.md) incluye [generación automática desde el guion](motor-3d.md#generación-automática-desde-el-guion) con [personajes y lugares diseñados por el modelo](motor-3d.md#diseño-del-reparto-y-de-los-lugares-con-el-modelo-configurado), [esqueletos adaptativos](motor-3d.md#esqueletos-adaptativos), [recorridos y transiciones](motor-3d.md#recorridos-y-transiciones), [perfiles y fichas reutilizables](motor-3d.md#perfiles-de-dirección-y-fichas-reutilizables), [narración y diálogo](motor-3d.md#narración-y-diálogo), [colisiones y articulación](motor-3d.md#colisiones-y-articulación), [actuación, iluminación y materiales](motor-3d.md#actuación-iluminación-y-materiales), [cámara y gestos en v2](motor-3d.md#cámara-y-gestos-en-v2), modelado por piezas y exportación MP4 o JPEG.

[Estado del 3D, pendientes y cómo bajar los tiempos](estado-3d-y-tiempos.md) · [Biblioteca 3D: modelos y escenarios propios](biblioteca-3d.md)

Ferimenty genera videos de historias con IA local. El núcleo implementado usa Rust hexagonal, SQLite y un front HTML/CSS/JS. El contrato del futuro servicio de cuentas y pagos describe MongoDB y un proxy con TLS.

El [replanteamiento de la ilustración local](replanteamiento-ilustracion-local.md) reúne el diagnóstico de Dani, las prioridades de implementación y las pruebas propuestas.

Consulta la [revisión de los proyectos de Dani](continuidad.md#revisión-de-los-dos-proyectos-de-dani--2026-12-19) para comprobar el alcance de los cambios de manos, capas, carga del proyecto y ensamble.

Para las ilustraciones locales, consulta [la identidad al girar](contratos/ESTILOS-Y-ENTIDADES.md#identidad-al-girar), [la cámara según la emoción](contratos/ESCENAS-FIDELIDAD.md#cámara-según-la-emoción) y [los ejemplos en video](video-exportaciones.md#reacciones-individuales).

Consulta [perspectiva y ambiente](contratos/ESCENAS-FIDELIDAD.md#perspectiva-y-ambiente) para dirigir perfiles, giros y efectos desde el relato y [las muestras animadas](video-exportaciones.md#giros-y-ambiente).

Para retomar el trabajo, consulta el bloque «Estado actual» del [registro de continuidad](continuidad.md#estado-actual-2026-11-25), los [destinos de distribución](distribucion.md) y la [guía MCP](../deploy/mcp/README.md). El [manual de video](video-exportaciones.md) describe los cuatro formatos, el lienzo nativo, el motor de render y las variantes con subtítulos. Este índice enlaza todos los documentos de `docs/` y `docs/contratos/` (lo comprueba `python3 -I scripts/check-doc-links.py`).

Para continuar una serie, consulta la [memoria visual entre proyectos](contratos/ESTILOS-Y-ENTIDADES.md#memoria-visual-entre-proyectos). Para comprobar una captura con Qwen3-VL, consulta la [revisión visual local](contratos/ESCENAS-FIDELIDAD.md#revisión-visual-local-con-ollama).

Para ilustrar una serie, consulta los [rasgos y prendas](contratos/ESTILOS-Y-ENTIDADES.md#rasgos-y-vestuario-de-los-personajes), la [biblioteca de fondos](contratos/ESCENAS-FIDELIDAD.md#biblioteca-local-de-fondos) y la [copia de piezas SVG](contratos/IA-EXTERNA-ILUSTRACION.md#copiar-piezas-de-una-historia-anterior).

Para ver cómo una caminata continúa después de un corte, consulta [luz y continuidad entre planos](video-exportaciones.md#luz-y-continuidad-entre-planos).

Para dirigir una sonrisa, una mirada o el contacto con una puerta, consulta [expresiones y acciones con objetos](video-exportaciones.md#expresiones-y-acciones-con-objetos).

Para sincronizar gestos con la voz y dirigir recorridos, consulta [movimiento de personajes](video-exportaciones.md#movimiento-de-personajes). Para dirigir las poses, consulta [manos y articulaciones](contratos/ESTILOS-Y-ENTIDADES.md#manos-y-articulaciones) y las [interacciones de dos personajes](contratos/ESCENAS-FIDELIDAD.md#interacciones-de-dos-personajes).

Consulta también [el mismo video en dos idiomas](contratos/IDIOMAS.md) y [la publicación del video terminado](contratos/PUBLICACION.md).

## Estado de la documentación

Contrato vigente del núcleo **v15** (`CONTRACT_VERSION` en `crates/ferimenty-domain/src/lib.rs`). La conciliación del 25 de noviembre se hizo sobre `668c1c2` (v14). Todas las ramas de funcionalidad citadas abajo ya están integradas en `main`; la única rama remota sin integrar es `origin/slice/docker`, cuyo contenido llegó por cherry-pick (`integrate/docker`, `be43de6`). Comprobación: `git branch --merged main` y `git log --merges main`. El detalle por fecha está en el [registro de continuidad](continuidad.md); su bloque «Estado actual» resume lo verificado y lo pendiente.

### Diseño y planes (fases 1 y 2)

| # | Documento | Estado |
|---|---|---|
| 01 | [Análisis de StoryForge](01-analisis-storyforge.md) | Hecho (fase 1) |
| 02 | [Playbook de escenas PNG por código](02-playbook-escenas-png.md) | Hecho (fase 1, alcance actualizado) |
| 03 | [VPS, modelos y capacidad](03-vps-modelos-y-capacidad.md) | Hecho (fase 1) |
| 04 | [Arquitectura hexagonal y despliegue Docker](04-arquitectura.md) | Diseño del servicio web (fase 2). Incluye un bloque «Estado vigente» con los puertos y adaptadores que existen hoy en el código local |
| 05 | [Modelo de datos MongoDB](05-modelo-datos-mongodb.md) | Hecho (fase 2) como diseño. El adaptador `DocStore` de Mongo existe para Cloud ([X3](../deploy/cloud/README.md)); el núcleo local usa SQLite |
| 06 | [Plan de seguridad](06-plan-de-seguridad.md) | Hecho (fase 2) como plan. ENT-1 a ENT-3 implementados en el flujo local ([contrato](contratos/SEGURIDAD-ENTRADAS.md)); el resto depende de la web |
| 07 | [Plan del front y marca](07-plan-front-y-marca.md) | Hecho (fase 2) |
| 08 | [Plan de benchmarks](08-plan-de-benchmarks.md) | Hecho (fase 1). Sin medir un VPS |
| 09 | [Legal: menores y términos](09-legal-menores-y-terminos.md) + [borradores](legal/) | Borrador; revisar con abogado |
| - | [Páginas legales de la app (`front/legal/`): marcadores pendientes y cómo subir la versión](legal/LEEME.md) | Borrador sin revisión de abogado, versión 2026-12-10 |
| 10 | [Almacenamiento, costos y proveedores](10-almacenamiento-costos-y-proveedores.md) | Hecho; confirmar precios |
| 11 | [Modo local y MCP](11-modo-local-y-mcp.md) · [Guía de uso MCP](../deploy/mcp/README.md) | Diseño (fase 3) con el modo local y el MCP **de 32 herramientas** implementados (contrato v14; la cifra sale de `tools/list`, ver la guía). El modo «LLM anfitrión» sigue solo diseñado |
| 12 | [Voces incluidas gratis](12-voces-incluidas.md) | Catálogo bilingüe de Qwen3-TTS: Lucía y Mateo en español; Ryan y Aiden en inglés |
| 13 | [Procedimientos: menores y denuncias de voz](13-procedimientos-menores-y-denuncias.md) | Hecho y aplicado a 04/05/06/09/10 |

### Núcleo local: construcción, verificación y operación

| # | Documento | Estado |
|---|---|---|
| 14 | [Plan de construcción del núcleo](14-plan-construccion-nucleo.md) | N0–N10 verificados con el alcance indicado en el propio documento (autoría real por MCP y Claude Desktop sin verificar). Tabla de crates y dependencias alineada con el test de arquitectura. Contrato Rust **v14** |
| 15 | [Verificación de medios reales](15-verificacion-medios.md) | N9, corrida CLI N10 y ensamblado por MCP verificados (medidas del 2026-11-18 sobre contratos v3 a v5) |
| 16 | [Evaluación local de TwIL-8B](16-evaluacion-twil-local.md) | Medido en la Mac de 8 GiB frente a Qwen3-4B (muestras pequeñas; solo uso personal, licencia no comercial). Descartado por ahora |
| 16 | [Ferimenty en Docker para Linux](16-docker-vps.md) | Compose con Ollama CPU, voz eSpeak NG, Chromium y FFmpeg. Integrado en `main` (`be43de6`). Validación de Compose repetida el 2026-11-25; la imagen se construyó el 2026-11-23 y no se reconstruyó con v14. Sin VPS real, sin amd64, con medición parcial de Ollama CPU |
| 17 | [Latencia y presupuesto de Ollama](17-ollama-latencia.md) | Revisión, límites por rol, descarga confirmada y turno local entre procesos (verificado con mocks y en `dev-mac`) |
| - | [Registro de continuidad](continuidad.md) | Vivo: bloque «Estado actual» al inicio, historial con hashes, backlog |
| - | [Notas del agente web](notas-agente-web.md) | Landing, planes, descarga y traspaso app a web a app (2026-12-12): qué cambió y qué falta |
| - | [Notas del agente de cuenta](notas-agente-cuenta.md) | Cliente de cuenta, licencia y cuota de la app: diseño, configuración y pendientes |
| - | [Notas del agente de interfaz de cuenta](notas-agente-interfaz-cuenta.md) | Paso «Tu cuenta», Configuración y esquema `ferimenty://` del lanzador |
| - | [Destinos de distribución](distribucion.md) | Vivo: web en Docker/VPS y bundle Mac (ventana nativa, voz Qwen bajo demanda) |
| - | [Lienzo, subtítulos y exportaciones](video-exportaciones.md) | Vivo: cuatro formatos, motor `static_png` o `animated_html` |
| - | [Guía de instalación sin firma (macOS y Windows)](guia-instalacion-sin-firma.md) | Guía para el usuario final (2026-11-20, DD-14): canal oficial, SHA-256 y minisign, Gatekeeper y SmartScreen, problemas, desinstalación. macOS verificado con fuentes de Apple; Windows **pendiente de probar**; clave pública y dominio por publicar |
| - | [Voz de calidad con Qwen3-TTS](contratos/VOZ-QWEN-TTS.md) · [CAMBIO-14](contratos/CAMBIO-14.md) · [Réplica de voz](voz-clonacion-diseno.md) | Implementado e integrado (`668c1c2`, contrato v14), medido en macOS arm64 (M1, 8 GB). Sin probar en Windows/Linux; calidad auditiva sin verificar |

### Contratos y cambios del núcleo local (todos integrados en `main`)

| Contrato | Documento | Qué hace y estado |
|---|---|---|
| v2 | [CAMBIO-1](contratos/CAMBIO-1.md) · [CAMBIO-2](contratos/CAMBIO-2.md) · [notas N0](contratos/NOTAS-N0.md) · [notas N2a](contratos/NOTAS-N2a.md) | Ajustes de contrato tras N1-N2d y notas de las primeras rebanadas. Históricos, resueltos |
| v3 | [CAMBIO-3](contratos/CAMBIO-3.md) · [notas N7](contratos/NOTAS-N7.md) | Casos de uso para MCP (N7): versión de protocolo, SDK `rmcp` y verificación con Inspector. Históricos |
| v4 | [CAMBIO-4](contratos/CAMBIO-4.md) | Modo de guion `fast`/`thinking` por proyecto (hoy alias de `effort`) |
| v5 | [CAMBIO-5](contratos/CAMBIO-5.md) · [exportaciones](video-exportaciones.md) | Formatos nativos y exportaciones derivadas |
| v6 | [CAMBIO-6](contratos/CAMBIO-6.md) · [memoria de guion y dirección](contratos/MEMORIA-HISTORIA.md) | Presupuesto de PNG, dos planos por beat y memoria de la historia (`story_memory`) |
| v7 | [Escenas en dos etapas](contratos/ESCENAS-DOS-ETAPAS.md) · [CAMBIO-7](contratos/CAMBIO-7.md) | Implementado y predeterminado de proyectos nuevos. Medido con Qwen3-4B (n = 6, ronda 4) con salvedades: ajustado sobre la misma muestra y sin mejora visual clara (ver [continuidad](continuidad.md#salvedades-verificadas-de-la-ronda-4-resumen-benchtwilronda4resumenmd-y-revisión-visual-del-orquestador)) |
| v8 | [Esfuerzo del guion y memoria enriquecida](contratos/GUION-ESFUERZO.md) · [CAMBIO-8](contratos/CAMBIO-8.md) · [prompts](contratos/prompts-guion/README.md) | Implementado (`c185b10`) y medido con Qwen3-4B ([ronda 5](../bench/twil/ronda5/resumen.md), n = 4 por esfuerzo, alto n = 1). El crítico 4B puntúa casi siempre 10: no se demuestra que medio o alto mejoren la historia |
| v9 | [Edición y rehecho parcial por escena](contratos/CAMBIO-9.md) | Implementado (`1fc85e3`, modo `single` en `632e0e6`): prompt, narración, voz, rehacer y volver a una versión por escena, con reensamblado parcial. Probado con fakes; sin medición con el modelo real |
| v10 | [Fidelidad de las escenas](contratos/ESCENAS-FIDELIDAD.md) · [CAMBIO-10](contratos/CAMBIO-10.md) | Implementado (`79d897d`): `visual_action` editable, atuendos, poses de acción, fondos, props, cámara por plano. Cobertura 16/38 a 24/38 en 10 narraciones (una corrida por configuración) |
| v11 | [Motor de render animado](contratos/CAMBIO-11.md) · [evaluación](contratos/RENDER-ANIMADO-EVALUACION.md) | Implementado (`90821bf`): `render_engine = static_png` (predeterminado) o `animated_html`. Veredicto B: motor propio sobre el adaptador Chromium; HyperFrames solo como referencia. Cerca del doble de tiempo de render en la Mac de 8 GB. Windows nativo sin probar |
| v12 | [Composición de las escenas](contratos/CAMBIO-12.md) | Implementado (`c987e6c`): planos general, medio y primer plano con el héroe ≥ 40 % del alto, plantillas `flow-steps`, `data-figures`, `compare-split` y `trio-group`, hasta 3 personajes, respaldo ilustrado, `SceneSpec.motion`. Medición en [ESCENAS-FIDELIDAD](contratos/ESCENAS-FIDELIDAD.md#estado-v12-composición) |
| v13 | [Biblioteca de símbolos y cobertura](contratos/CAMBIO-13.md) | Implementado (`f78042e`): 821 iconos Tabler (MIT) saneados, recuperación léxica, reintento puntual por cobertura y composición determinista. Cobertura held-out 12/41 a 25/41 (una corrida por configuración); ver [ESCENAS-FIDELIDAD](contratos/ESCENAS-FIDELIDAD.md#estado-v13-biblioteca-de-símbolos-y-cobertura). Avisos de terceros: [THIRD-PARTY-NOTICES](../THIRD-PARTY-NOTICES.md) |
| - | [Fidelidad visual: guía de retoma](contratos/FIDELIDAD-VISUAL-GUIA-DE-RETOMA.md) | Vivo (2026-11-25): requisitos del dueño, arquitectura real del pipeline de escenas, evidencia medida con sus límites, diagnóstico, propuesta de memoria extendida con entidades y plan por beat, optimización de cómo el LLM describe las escenas y ruta hacia un ajuste fino. Pensado para que otro LLM o persona retome el trabajo. |
| - | [Protocolo de iteración de la fidelidad visual](contratos/FIDELIDAD-PROTOCOLO-DE-ITERACION.md) | Vivo (2026-12-02): meta y criterio de «fiel», línea base del 2026-12-01 con sujetos nuevos (1 de 6 escenas y 1 de 9 planos fieles), taxonomía de fallos F1 a F10, conjuntos de comprobación y regresión con reglas anti-sobreajuste, métricas, ciclo de iteración, niveles de capacidad para cualquier LLM local y catálogo de intervenciones. |
| - | [Plan: imagen fiel con LLM local](contratos/PLAN-FIDELIDAD-IMAGEN-LLM-LOCAL.md) | Propuesto (2026-12-03, rev. 2), sin implementar: requisitos del dueño (sin pegatinas, sin escenas repetidas, cualquier tema y modelo), causas en el código, **canal de información hacia el LLM (Fase FI, prioridad máxima)**, fases F0 a F9, reparto en paralelo entre Claude y Codex con contratos, puntos de sincronización e integración final, criterios de salida y decisiones pendientes. |
| - | [Instrucciones para la siguiente IA](instrucciones-para-la-siguiente-ia.md) | Vivo (2026-11-26): punto de entrada del traspaso. Estado, decisiones del dueño ya tomadas, orden de trabajo (estilos y entidades E1 a E11), reglas aprendidas (destino de compilación propio, memoria, cuota por agente, disco), verificaciones pendientes y prompt de arranque. |
| v14 | [Voz Qwen3-TTS y réplica](contratos/CAMBIO-14.md) | Implementado (`668c1c2`); ver la fila de voz arriba. MCP pasa a 32 herramientas |
| v15 | [Densidad de escenas exacta](contratos/CAMBIO-15.md) | Implementado e integrado en `main`: modos cantidad exacta, ritmo (una imagen cada X s) y automático; reintento puntual y ajuste determinista de la segmentación; `nodos_objetivo` de 3 a 60 |
| - | [Fidelidad de imagen: contratos S0](contratos/FIDELIDAD-CONTRATOS-S0.md) | Implementado en `plan/info-s0` (2026-12-03): campos aditivos del brief (`sequence`, `facts`), la dirección (`subject`, `facts`) y la spec (`resolution`), `MetricsReport` y `BLOCKING_CODES`; sin cambio de `CONTRACT_VERSION` |
| - | [Fidelidad de imagen: auditoría de prompts](contratos/FIDELIDAD-AUDITORIA-PROMPTS.md) | Vivo (2026-12-05): tamaño real de cada prompt de sistema (el del director mide ≈ 5 100 tokens estimados, no ≈ 1 000), 12 contradicciones con su corrección propuesta (incluidas dos que fuerzan la sustitución del sujeto), sesgo de los ejemplos y módulos que no deberían ir siempre; no cambia ningún prompt |
| - | [Fidelidad de imagen: la clase del sujeto](contratos/FIDELIDAD-CLASE-DEL-SUJETO.md) | Diseño (2026-12-07), sin implementar: campo cerrado `class` y `traits` en el director para que el modelo elija de una lista y Rust dibuje (B5); enrutado catálogo → plantilla → símbolo → marcador sin dibujo libre; prueba de reconocimiento sin título con 12 sujetos nuevos (F0.2); plan de bloques de medición con duración y memoria, cada uno con autorización |
| - | [Plan: tres modos de IA, conexiones y hardware](contratos/PLAN-MODOS-IA-Y-CONEXIONES.md) | Propuesto (2026-12-08), sin implementar: modos Optimizado (la IA de pago solo ilustra), Detallado e Híbrido (la IA local hace todo y solo las escenas marcadas van a la de pago), conexiones locales y externas por MCP, CLI y API, vista pública sin motores, detección de hardware con recomendación de modelo, estado de la web y del servidor, Windows y reparto entre agentes |
| - | [Formatos de video, formato de voz y decisiones del proyecto](contratos/FORMATOS-DE-VIDEO-Y-VOZ.md) | Narrador o voces por personaje, estilo propio de las imágenes, regla de preguntar antes de crear por MCP, tipos de video y verificación de render. |
| - | [Ilustración con una IA externa](contratos/IA-EXTERNA-ILUSTRACION.md) | Marcas, tareas por modo, entrega de dibujos saneados por MCP y [fondos asistidos](contratos/IA-EXTERNA-ILUSTRACION.md#fondo-asistido-para-un-primer-plano-transparente). |
| - | [Manual: conectar un LLM local o externo](manual-conectar-un-llm.md) | Guía de usuario para Configuración › Conexiones locales. |
| - | [Cobro por transferencia directa](contratos/COBRO-TRANSFERENCIA-MANUAL.md) | Propuesto (2026-12-08), sin implementar: tercer proveedor del Cloud con activación manual (referencia con el correo de la cuenta y un código de intento, confirmación por el administrador en el panel de soporte, sin renovación automática) y qué comprobar antes de pedir Stripe en producción |
| - | [Primer arranque](contratos/PRIMER-ARRANQUE.md) | Diseño (2026-12-10), en construcción: documentos legales, voz Qwen obligatoria, modelo local opcional, conexión de la IA de pago con un botón y sin terminal |
| - | [Fidelidad de imagen: banderas por configuración](contratos/FIDELIDAD-CONFIG-BANDERAS.md) | Diseño (2026-12-06), sin implementar: las banderas de fidelidad leen hoy `std::env` y son globales; propone `[fidelity]` en el perfil con anulación por proyecto, privacidad de la traza en servidor, candado sin shell para Windows y la comprobación de equivalencia entre binarios (prueba en Rust) |
| v15 | [Revisión automática de gestos y encuadre](contratos/ESCENAS-FIDELIDAD.md#revisión-automática-de-gestos-y-encuadre) | Contraste de la pose con la narración, medición de figuras en Chromium y recaptura controlada si hay recortes. |
| v15 | [Iluminación local y sombras](contratos/ESTILOS-Y-ENTIDADES.md#iluminación-local-y-sombras) | Luz por entorno, volumen del personaje y sombras de contacto según el estilo y el encuadre. |
| v15 | [Continuidad de personajes del reparto](contratos/ESTILOS-Y-ENTIDADES.md#continuidad-de-personajes-del-reparto) | Identidad, peinado, colores y accesorio del personaje al cambiar la pose, el entorno o el orden de las figuras. |
| v15 | [Fondos según la narración](contratos/ESCENAS-FIDELIDAD.md#fondos-según-la-narración) | Selección local de mar abierto, entorno submarino y bosque, con variantes Pixel retro y prioridad del editor. |
| v15 | [Dibujo local fuera del catálogo](contratos/ESCENAS-FIDELIDAD.md#dibujo-local-de-elementos-fuera-del-catálogo) | Qwen dirige la escena. Rust usa siluetas específicas para sujetos reconocidos y encuadra las capas del dibujo libre. Se conserva un dibujo nuevo por plano. |
| v15 / v16 (reservado) | [Estilos de video y entidades](contratos/ESTILOS-Y-ENTIDADES.md) | v15 incluye [seis familias de dibujo](contratos/ESTILOS-Y-ENTIDADES.md#familias-de-dibujo-disponibles-en-v15), entre ellas Pixel retro. v16 reserva el registro y la persistencia de entidades. En la prueba de viabilidad con Qwen3-4B real, el SVG libre fue reconocible en 2 de 42 casos y la plantilla paramétrica en 41 de 42. Complementa la [guía de retoma](contratos/FIDELIDAD-VISUAL-GUIA-DE-RETOMA.md). |
| - | [Seguridad de entradas del flujo local (ENT-1 a ENT-3)](contratos/SEGURIDAD-ENTRADAS.md) | Implementado (`a19e71e`): validación central con límites por campo, CSP por hash, Chromium sin lectura de archivos, cargas hostiles por destino (`scripts/check-security.sh`). Diferido con disparador: prompt injection en el modo LLM anfitrión |
| - | [Fidelidad: diseño y plan por rebanadas](contratos/ESCENAS-FIDELIDAD.md) | Diseño (2026-11-23) y estados v10, v12 y v13. Quedan abiertas rebanadas F4 a F7 (ver pendientes) |
| - | [Modo «LLM anfitrión» por MCP](contratos/MCP-LLM-ANFITRION.md) | Diseño (2026-11-23) sin implementar: ninguna de las 32 herramientas es `next_task` ni `submit_task_result`. Sin probar con clientes reales |
| - | [Ventana nativa y selector de voz](../deploy/macos/README.md) | Implementado en macOS (`47fb53c`); botón rojo, Cmd+W y descarga por el panel sin verificar a mano; Windows y Linux solo con plan |

### Cloud, pagos, suscripción y legal

[Contenedor de producción para servidor propio](../deploy/server/prod/README.md). nginx en el puerto local 8081, Mongo autenticado, claves FKS1, Resend y Turnstile.

| # | Documento | Estado |
|---|---|---|
| 18 | [Plan de suscripción, referidos y protección](18-plan-suscripcion-referidos-y-proteccion.md) | Diseño y decisiones DD-1 a DD-16. Cuenta y cobro por la web, Premium local sin cuota, créditos de cómputo en la Fase W y distribución sin firma oficial. DD-16 fija `ferimenty.com` y añade PayPal Subscriptions como segundo método. La sección inicial conserva las preguntas del dueño |
| 19 | [Antiingeniería inversa y blindaje del MCP](19-antiingenieria-inversa-y-mcp.md) | Diseño de licencias, MCP y protección del cliente. DD-10 fija una máscara RE-17 de retención corta. DD-14 fija distribución sin firma oficial, con canal oficial, SHA-256 y minisign del proyecto. Su clasificación cubre 24 herramientas; el MCP actual tiene 32 y las 8 nuevas no están clasificadas (nota en el propio documento) |
| 20 | [Revisión Codex del plan de suscripción](20-revision-codex-plan-suscripcion.md) | Revisión X5 del 20 de noviembre y seguimiento del 21. Hallazgos, decisiones posteriores y evidencia de C1 y de las tareas X1–X6 |
| 21 | [Pagos para LATAM y EE. UU., base fiscal y firma de código](21-pagos-latam-usa-y-fiscal.md) | Comparativa y preguntas para el contador. Stripe México es el carril principal y PayPal Subscriptions el segundo según DD-16. Los micropagos son un ahorro sujeto a aprobación de la cuenta. Costos y netos son estimaciones. Los escenarios con firma son referencia histórica tras DD-14 |
| 22 | [Política de reembolsos y baja por piratería: análisis](22-politica-reembolsos-y-piratería-análisis.md) | Análisis y recomendación (2026-11-20): garantía de 7 días sin penalización, sin reembolso por insatisfacción después, tabla por jurisdicción con lo verificado, textos de casillas ES/EN. Aprobada por el dueño como propuesta (DD-11, Q25 cerrada), pendiente de revisión legal. No es asesoría legal; revisar con abogado |
| 23 | [Hosting barato y gratis](23-hosting-barato-y-gratis.md) | Comparativa del 20 de noviembre con arquitectura y costos estimados. Sirve para evaluar la Fase A. El DNS, el servicio Cloud y su restauración tienen verificaciones propias pendientes |
| - | [Borrador: política de reembolsos, cancelación y bajas](legal/politica-de-reembolsos-y-bajas.md) | Propuesta aprobada por DD-11. Revisión con abogado y datos del titular pendientes. Los borradores requieren alinear el tratamiento de PayPal con DD-16 antes de publicarlos |
| - | [Contrato Cloud C1](contratos/CLOUD-C1.md) | Cloud Contract v1 congelado como base provisional de desarrollo. [OpenAPI](contratos/cloud-api.openapi.yaml), [esquemas Mongo](contratos/cloud-mongo-schemas/), [máquinas de estado](contratos/cloud-state-machines.md), [formatos Rust](contratos/LICENCIAS-FORMATOS.md), [pruebas de aceptación](contratos/CLOUD-PRUEBAS-ACEPTACION.md), [pendientes](contratos/CLOUD-C1-PENDIENTES.md) y la [lista de cambios que C1 exige en otros documentos](contratos/CLOUD-C1-CAMBIOS-REQUERIDOS.md). Las decisiones PD siguen en el [traspaso](contratos/HANDOFF-CODEX-CLOUD.md). [IOP-1](../services/cloud/README.md) pasó localmente con un verificador Node independiente del servicio Rust |
| - | [Cloud en Rust](contratos/CLOUD-RUST.md) · [cambios del sitio para PayPal](contratos/CAMBIOS-REQUERIDOS-SITIO-PAYPAL.md) | Router Axum con dobles locales, integrado en `main`. PayPal sin adaptador |
| - | [X3 Mongo local](../deploy/cloud/README.md) | Réplica de un miembro con commit, abort y copia/restauración sintética verificados localmente. El adaptador Mongo pasa la conformidad de `DocStore` contra ella y el servidor `ferimenty-cloud` (solo desarrollo) responde `/readyz`. Pendiente la aceptación del servicio Cloud según C1 |
| - | [Cobro con Stripe (modo test)](continuidad.md#x2--cobro-de-suscripciones-con-stripe-en-modo-test-2026-11-23) | Integrado en `main` (`470c441`): adaptadores Stripe y Mongo, Checkout, portal, cancelación y webhooks convergentes, con pruebas sin red y un E2E opcional (`FERIMENTY_IT_STRIPE=1`) que corrió 15/15 el 2026-11-23 en otra máquina con credenciales de sandbox. Faltan el trabajador completo, reembolsos y disputas, PayPal, la raíz de producción y los textos legales |

## Pipeline, arquitectura y máquinas de estado tal como están hoy en el código

Leído del código en `main` (contrato v14, 2026-11-25): `crates/ferimenty-domain/src/logic/state.rs` (`allowed_transitions`, `required_state_for`, `reopen_target`), `crates/ferimenty-domain/src/model/job.rs`, `crates/ferimenty-domain/src/model/voice.rs`, `crates/ferimenty-app/src/stages/`, `crates/ferimenty-app/src/gate.rs`, `crates/ferimenty-app/src/core.rs`, `crates/ferimenty-ports/src/` y `crates/ferimenty-testkit/tests/arch.rs`. Los seis diagramas de esta sección se renderizaron con `@mermaid-js/mermaid-cli` sin errores el 2026-11-25 (comando en la [entrada de conciliación](continuidad.md#conciliación-de-la-documentación-2026-11-25)). Las etapas `voice` y `assemble` no usan LLM; el guion, la memoria, la segmentación y las escenas usan el rol indicado de `LlmRole`.

### Arquitectura hexagonal (puertos y adaptadores)

Los puertos son los traits de `ferimenty-ports`; solo el binario `ferimenty` conoce los adaptadores. El test `crates/ferimenty-testkit/tests/arch.rs` lee `cargo metadata` y falla ante cualquier arista fuera de su tabla (comando en [14 §1.2](14-plan-construccion-nucleo.md#12-reglas-de-dependencia-comprobables)). El árbol completo de crates (incluidos los de Cloud) está en [14 §1.1](14-plan-construccion-nucleo.md#11-crates-propósito-y-dependencias-permitidas).

```mermaid
flowchart LR
    subgraph IN["Adaptadores de entrada"]
        direction TB
        CLI["ferimenty (bin): CLI serve, mcp, run, version"]
        HTTP["adapter-http: REST, SSE con cursor, /media con rangos, front estático"]
        MCP["adapter-mcp: 32 herramientas, 7 prompts, recursos y plantillas; stdio y HTTP streamable"]
    end

    subgraph CORE["Núcleo"]
        direction TB
        PIN["Puertos de entrada: ProjectService, PipelineService, SceneEditService, CatalogService, EventQuery"]
        APP["app: casos de uso, etapas, roles LLM, bus de eventos, SemaphoreGate"]
        PURE["Crates puros: domain, playbook con biblioteca de símbolos, scene con composición, render-plan con movimiento"]
        POUT["Puertos de salida: LlmBackend, SpeechSynthesizer, SubtitleAligner, SceneCapturer, MotionCapturer, VideoAssembler, ProjectRepository, JobRepository, EventStore, ArtifactStore, ResourceGate"]
        PIN --> APP
        APP --> PURE
        APP --> POUT
    end

    subgraph OUT["Adaptadores de salida"]
        direction TB
        SQL["adapter-sqlite: proyectos, trabajos, eventos"]
        FS["adapter-fs: artefactos"]
        OLL["adapter-llm-ollama: LlmBackend con unload verificado"]
        CHR["adapter-capture-chromium: SceneCapturer y MotionCapturer, CSP por hash"]
        FFM["adapter-ffmpeg: VideoAssembler, clips desde PNG o fotogramas, ffprobe"]
        SAY["adapter-tts-say: say de macOS"]
        TTH["adapter-tts-http: sidecar eSpeak y Qwen3-TTS con instalador, voces propias"]
        ALI["adapter-align-proportional: subtítulos por caracteres"]
        FAK["testkit: fakes deterministas del perfil fake"]
    end

    CLI --> PIN
    HTTP --> PIN
    MCP --> PIN
    POUT --> SQL & FS & OLL & CHR & FFM & SAY & TTH & ALI & FAK
```

### Pipeline completo

```mermaid
flowchart TD
    IN["Proyecto: prompt, duración, tonos, estilo, nodos_objetivo, effort, scene_authoring, render_engine, voz"] --> SC
    subgraph SC["Etapa script (turno llm)"]
        W["ScriptWriter escribe según el esfuerzo low, medium o high"] --> CK{"check_script: longitud, protagonista, gancho, cierre"}
        CK -->|"errores y quedan rondas"| W
        CK -->|"ok"| CR["Critic puntúa con rúbrica y vetos"]
        CR -->|"score bajo, rondas y tiempo disponibles"| W
        CR --> ME["MemoryExtractor en dos pasos sobre la mejor versión"]
    end
    SC --> GG(["GUION_GENERADO"])
    GG -->|"approve_script del usuario, o run_all si el crítico aprueba o force_approve"| GA(["GUION_APROBADO"])
    GA --> SG["Etapa segment: Segmenter (respaldo RuleSegmenter)"]
    SG --> SE(["SEGMENTADO"])
    SE --> VO
    subgraph VO["Etapa voice (turno tts)"]
        NT["normalize_for_speech: cifras, siglas, abreviaturas"] --> TS["SpeechSynthesizer: Qwen3-TTS o say, un WAV por beat"]
        TS --> AL["SubtitleAligner: palabras con tiempos"]
        AL --> UT["tts.unload antes de soltar el turno"]
    end
    VO --> AUL(["AUDIO_LISTO"])
    AUL --> ES
    subgraph ES["Etapa scenes"]
        BR["compose: SceneBrief por beat con memoria aprobada y símbolos recuperados de la biblioteca"] --> MD{"scene_authoring"}
        MD -->|"two_stage"| DI["SceneDirector: visual_action, validate_direction"]
        DI --> AU["SceneAuthor: validate_spec, autofix, check_visual"]
        MD -->|"single"| AS["SceneAuthor devuelve direction y spec"]
        AU --> FX{"válida?"}
        AS --> FX
        FX -->|"no, quedan intentos"| CF["SceneFixer"]
        CF --> FX
        FX -->|"agotados"| FB["fallback_spec ilustrado"]
        FX -->|"sí"| CV{"falta algo dibujable?"}
        CV -->|"sí, un reintento por cobertura"| AU
        CV -->|"persiste"| IC["impose_coverage: composición determinista"]
        CV -->|"no"| CO
        IC --> CO["compose_final: plano, escala del héroe, plantillas de información"]
        FB --> CO
        CO --> CP["Captura PNG con Chromium (turno chromium)"]
        CP -->|"captura rechaza la spec"| BR
    end
    ES --> IL(["IMAGENES_LISTAS"])
    IL --> RE{"render_engine"}
    RE -->|"static_png"| AS2["assemble: clips con zoompan desde el PNG"]
    RE -->|"animated_html"| MO["MotionCapturer: seek determinista y fotogramas JPEG, respaldo al clip estático"]
    MO --> AS2
    AS2 --> AS3["Transiciones, subtítulos ASS, caché de clips y concat"]
    AS3 --> EN(["ENSAMBLADO"])
    EN -->|"editor por escena v9: narración, voz, prompt, imagen, rehacer o volver a una versión"| ED(["EDITADO"])
    ED --> AS2
```

### Estado del proyecto (`PipelineState`)

Las flechas son la tabla `allowed_transitions`. `reopen_from(etapa)` también retrocede varios pasos (por ejemplo de ENSAMBLADO a SEGMENTADO) y marca como obsoleto, sin borrar, lo que dependía de esa etapa; reabrir no avanza jamás. Las ediciones por escena (v9) llevan a EDITADO y se reensambla con la caché de clips.

```mermaid
stateDiagram-v2
    [*] --> BORRADOR
    BORRADOR --> GUION_GENERADO: script
    GUION_GENERADO --> GUION_GENERADO: nueva versión
    GUION_GENERADO --> GUION_APROBADO: approve_script
    GUION_APROBADO --> SEGMENTADO: segment
    GUION_APROBADO --> GUION_GENERADO: reabrir script
    SEGMENTADO --> AUDIO_LISTO: voice
    SEGMENTADO --> GUION_APROBADO: reabrir segment
    AUDIO_LISTO --> IMAGENES_LISTAS: scenes
    AUDIO_LISTO --> SEGMENTADO: reabrir voice
    IMAGENES_LISTAS --> ENSAMBLADO: assemble
    IMAGENES_LISTAS --> AUDIO_LISTO: reabrir scenes
    ENSAMBLADO --> ENSAMBLADO: reensamblar
    ENSAMBLADO --> EDITADO: ediciones
    EDITADO --> EDITADO: más ediciones
    EDITADO --> ENSAMBLADO: reensamblar
```

### Trabajos (`JobStatus`)

Un proyecto admite un solo trabajo activo (si no, `StageRunning`). `run_all` es un trabajo con `stage = None` que encadena etapas según el estado y se detiene en GUION_GENERADO si nadie aprueba el guion. Al arrancar, los trabajos `queued` o `running` pasan a `interrupted`; el estado del proyecto solo avanza al terminar una etapa, así que relanzar continúa con lo ya guardado por beat.

```mermaid
stateDiagram-v2
    [*] --> queued: launch tras precheck
    queued --> running: mark_running
    running --> succeeded: etapa terminada
    running --> failed: error de la etapa
    running --> canceled: cancel_job
    queued --> interrupted: arranque del proceso
    running --> interrupted: arranque del proceso
    succeeded --> [*]
    failed --> [*]
    canceled --> [*]
    interrupted --> [*]
```

### Turno pesado de recursos (`SemaphoreGate`)

Solo un recurso pesado vive a la vez (`resources.heavy_slots = 1`). Las etiquetas son `llm`, `chromium` y `tts`; con `host_lock = "auto"` el turno también se toma por un archivo (`heavy-turn.lock`) compartido entre los procesos HTTP, CLI y MCP stdio, y el LLM se comprueba libre en Ollama antes de arrancar. Cada fase descarga su modelo **antes** de soltar el turno. Si no hay hueco, `try_acquire` devuelve `ResourceBusy`.

```mermaid
stateDiagram-v2
    [*] --> Libre
    Libre --> TurnoLLM: gate(llm) y ensure_idle en Ollama
    Libre --> TurnoChromium: gate(chromium)
    Libre --> TurnoVoz: gate(tts)
    TurnoLLM --> DescargaLLM: fase del LLM terminada
    DescargaLLM --> Libre: unload con keep_alive 0 y confirmación en /api/ps
    TurnoChromium --> Libre: capturas hechas
    TurnoVoz --> DescargaVoz: síntesis terminada
    DescargaVoz --> Libre: tts.unload apaga el servicio de voz
    Libre --> Libre: segundo gate mientras hay turno devuelve ResourceBusy
```

### Motor de voz local (`VoiceEngineStatus.estado`)

El estado sale de `GET /api/voces/modelo` y de la herramienta MCP `get_voice_engine`. Sin modelo, suena `say` con aviso de calidad básica; con el modelo, la réplica de voz queda disponible solo desde la interfaz.

```mermaid
stateDiagram-v2
    [*] --> no_aplica: motor sin descarga (say, eSpeak, fake)
    [*] --> no_instalado: Qwen3-TTS sin pesos
    no_instalado --> instalando: descargar (pesos 1,99 GB con SHA-256 y Python aislado)
    instalando --> listo: todos los archivos verificados
    instalando --> error: hash distinto o red
    instalando --> no_instalado: cancelar
    error --> instalando: reintentar y reanudar
    listo --> no_instalado: quitar el motor
```

## Decisiones tomadas

- Producto: Ferimenty. Identidad visual: kit Zeedatik (`_referencia/marca`).
- Solo historias narradas con voz en la primera etapa; comerciales sin voz después.
- Guion: Qwen3-4B instruct (rápido) y Qwen3-4B thinking con tope de razonamiento (el mismo modelo completa la respuesta con el razonamiento parcial).
- Generación de escenas (imágenes por código) en la Mac de 8 GB: Qwen3-4B instruct.
- Imágenes: el LLM genera código (HTML/CSS/SVG) que se captura como PNG con Chromium headless; ffmpeg ensambla el video. El render animado es opcional (contrato v11). Se puede activar la [difusión local para fondos](contratos/ESCENAS-FIDELIDAD.md#difusión-local-opcional).
- Datos del usuario: solo correo y nombre de usuario **en premium**; el plan gratis no exige cuenta (derecho anónimo por instalación, `install_id`; ver [18](18-plan-suscripcion-referidos-y-proteccion.md), 2026-11-19).

## Decisiones tomadas (ronda 2)

- Todo corre en UN SOLO VPS; sin Mac mini ni híbrido. La Mac del dueño es solo para desarrollo.
- Toda comunicación, interna y externa, por TLS (mTLS interno con CA propia).
- Login: contraseña (Argon2id) + código de un solo uso por correo para todos; el admin entra por el mismo formulario.
- Voz y escenas son pistas independientes; solo el ensamblado final las une.
- Dos modos: web (LLM integrado) y app local (cualquier LLM vía MCP).
- Correo: Resend primario + respaldo (Brevo/SES); Purelymail descartado para la app.
- MVP solo para mayores de 18 (recomendación de 09, pendiente de confirmar).
- Consentimiento de voz sin IP (solo fecha, versión del texto y hash de la muestra). Orden de construcción unificado en 04 §10.1.

- Menor detectado: suspensión inmediata + verificación humana corta (tope 72 h) + borrado; correo bloqueado con HMAC. Denuncia de voz: se baja automáticamente y queda bajada hasta que un humano decida (con contranotificación).
- Aceptaciones legales: registro inmutable por documento (fecha UTC, versión, hash); avisos de cambios con plazo y reaceptación para cambios sustanciales (aplicado en 04-10).
- Voces incluidas: 1 masculina + 1 femenina gratis, generadas con Kokoro y embedding de Pocket TTS (pendiente prueba auditiva). **Sustituido el 2026-11-25 (v14):** las voces incluidas son «Lucía» y «Mateo», diseñadas con Qwen3-TTS ([12](12-voces-incluidas.md), [VOZ-QWEN-TTS](contratos/VOZ-QWEN-TTS.md)); la prueba auditiva sigue pendiente.

## Decisiones tomadas (2026-11-18)

- TwIL-8B se evaluó localmente ([16](16-evaluacion-twil-local.md): muestras pequeñas; memoria al límite con swap de hasta ~5 GB y presión crítica en una condición; entre 6 y 20 veces más lento que Qwen3-4B según la condición; falló la validación con el prompt actual en 4 de 7 pruebas de la ronda 2). Se descarta por ahora en la Mac de 8 GB y, además, por su licencia no comercial en producción. Reevaluar en hardware más holgado. El modelo del dueño vive en `/Users/luisran/Documents/trinity/models` (ruta local; no se versiona ni se copia).
- El cuello de botella medido es el autor de escenas (N10: 2508 s para 13 escenas y 87 s de video, [15](15-verificacion-medios.md)); las velocidades en tokens/s están en [16 §3.2 y ronda 2](16-evaluacion-twil-local.md). Cualquier dimensionado de VPS o Mac debe partir de ahí y de [08](08-plan-de-benchmarks.md), que sigue sin medir un VPS.

## Decisiones tomadas (2026-11-19, dueño; detalle en [18](18-plan-suscripcion-referidos-y-proteccion.md))

- Gratis sin cuenta (`install_id`; reinstalar puede resetear la cuota, riesgo aceptado). Premium requiere cuenta.
- Premium puede generar sin conexión: lease de hasta 35 días, banner a 4 días del vencimiento.
- Día de cuota en UTC. Videos extra del referido son del invitado.
- IP con hash y sal rotativa aprobada, con retención corta. El borrador de privacidad documenta el hash y la máscara de integridad DD-10. Falta revisión legal.
- Fase A en un solo host «Ferimenty Cloud»; el VPS de IA solo si la lista de registro anticipado (cupo 50, 10 activos a la vez) lo justifica (Fase W).
- Distribución con SHA-256 y firma minisign propia, **permanente: DD-14 (2026-11-20) decidió que no habrá firma de código** (deroga DD-9) y el cobro no depende de ella. Guía para el usuario: [guía de instalación sin firma](guia-instalacion-sin-firma.md) (macOS y Windows; Windows sin probar). X6 cubre la portabilidad Windows/Linux y queda pendiente la prueba nativa de Windows.
- DD-11 aprueba la propuesta de reembolsos y bajas, con revisión jurídica pendiente. CA-7 quedó resuelta con la decisión vigente de distribución de DD-14. [Borrador de reembolsos](legal/politica-de-reembolsos-y-bajas.md).

## Decisiones tomadas (2026-11-20, dueño; detalle en [18](18-plan-suscripcion-referidos-y-proteccion.md))

- **DD-12, premium ilimitado en local:** sin ningún tope de videos, regeneraciones ni tickets en la app local y por MCP (el cómputo lo pone el usuario); los créditos mensuales existen solo en la web (Fase W). El gratis conserva 4 videos/día UTC, regeneración limitada y sin esfuerzo `high`. El anti-abuso del premium no usa cuotas.
- **DD-13, cuenta y cobro por la web.** La app abre el navegador, se vincula mediante código de dispositivo sobre HTTPS, y consulta el estado del servidor hasta la confirmación. DD-14 fija la distribución sin firma oficial.

## Cloud, sitio y pagos (2026-11-21)

- **DD-16.** El dominio elegido es `ferimenty.com`. Compra o control del registro, DNS, HTTPS y correo quedan por acreditar antes de anunciar el sitio como operativo. Stripe Checkout alojado es el carril principal. PayPal Subscriptions enviará los pagos a la cuenta PayPal Business del titular y compartirá con Stripe el contrato de derechos y la confirmación verificada por el servidor. Se puede desarrollar con un proveedor simulado y luego probar en sandbox. Los micropagos requieren aprobación y solo afectan el costo. [Plan de suscripción](18-plan-suscripcion-referidos-y-proteccion.md), [cambios de sitio para PayPal](contratos/CAMBIOS-REQUERIDOS-SITIO-PAYPAL.md).
- **C1.** Base provisional congelada, con formatos y vectores Rust en el repositorio. Los estados, las ventanas y los responsables marcados PD se aplican como valores de desarrollo pendientes de confirmar. La comprobación de esquemas y las pruebas del servicio son hitos distintos. [Traspaso C1](contratos/HANDOFF-CODEX-CLOUD.md), [casos de aceptación](contratos/CLOUD-PRUEBAS-ACEPTACION.md).

| Tarea | Estado |
|---|---|
| X1 / X8 | [Router Cloud Rust](contratos/CLOUD-RUST.md) (`ferimenty-cloud-adapter-http`), integrado en `main`. Registro, login, alta y enlace con código de dispositivo probados en Cloud local por HTTPS. Faltan cliente nativo de cuentas, correo y CAPTCHA de producción. |
| X2a / X2b | X2a: adaptador Stripe en modo test y casos de uso de cobro integrados en `main` (`470c441`); el E2E con credenciales de sandbox corrió 15/15 el 2026-11-23 en otra máquina y no se repitió aquí. X2b: PayPal solo tiene diseño y el webhook sigue deshabilitado en el contrato; faltan el adaptador y los CT-PP en sandbox antes de habilitar cobros reales. |
| X3 / X7 | Mongo local con transacciones, abort y restauración sintética verificado (X3, [runbook](../deploy/cloud/README.md)); el adaptador Mongo pasa la conformidad. Faltan recuperación con el journal, TLS y correo en un entorno real. [Opciones de hosting](23-hosting-barato-y-gratis.md). |
| X4 | Borradores disponibles. Quedan integración de PayPal en textos, datos del titular y revisión jurídica. Las pantallas corresponden a W3. |
| X5 | Revisión documental con seguimiento del avance de C1 y pagos. [Informe](20-revision-codex-plan-suscripcion.md). |
| X6 | Chromium y FFmpeg pasaron el chequeo cruzado Windows x64 y las pruebas de medios en macOS arm64 (`node scripts/smoke-x6.mjs`). Faltan recorridos nativos Windows/Linux, instalación, voz y MCP. [Inventario X6](20-revision-codex-plan-suscripcion.md#x6-inventario-y-verificación-por-plataforma). |
| W1 / W3 | El sitio (`web/`) está en `main`. Build, enlaces y CSP comprobados. El checkout PayPal se verificó en navegador con Cloud simulado. Faltan conectar Cloud real, probar las pasarelas en sandbox y verificar la publicación. [Sitio y comandos](../web/README.md). |

La evidencia por entorno y los pendientes de publicación están en el [registro del 21 de noviembre](continuidad.md#cloud-contract-v1-sitio-y-pagos-2026-11-21).

## Los dos modos de uso y qué está verificado

Verificado a 2026-11-25 sobre `main` (contrato v14), macOS arm64, salvo lo indicado. «Ollama real» significa Qwen3-4B instruct por Ollama nativo en la Mac M1 de 8 GB.

| Modo | Verificado | No verificado |
|---|---|---|
| MCP (stdio y HTTP loopback, **32 herramientas**, 7 prompts, [guía](../deploy/mcp/README.md)) | `tools/list` devuelve 32 herramientas en el binario v14 (comando en la guía). Smoke con fakes, creación del proyecto y `run_all` conducidos por Ollama como cliente (reportado el 2026-11-18; el resultado no está registrado en 15 ni hay artefactos en el repo), reensamblado de un proyecto real por Ollama ([15](15-verificacion-medios.md)). El editor por escena (v9) y el motor de voz (v14) tienen pruebas de herramientas con fakes. | Autoría completa del guion y de las escenas por un cliente MCP real (`write_script`, `define_beats`, `submit_scene_spec`); Claude Desktop real. La **clonación de voz no se ofrece por MCP** (la atestación la hace una persona en la interfaz). El modo «LLM anfitrión» ([diseño](contratos/MCP-LLM-ANFITRION.md)) no está implementado. En este modo la calidad de las escenas depende de la IA conectada |
| App manual (HTTP + front, [bundle Mac](../deploy/macos/README.md)) | Perfil `fake` con capturas del front a 390, 1100 y 1280 px (`scripts/e2e.sh --profile fake --ui`); bundle con ventana nativa y MP4 de 8 escenas (guion y voz simulados); editor por escena en `fake`; motor animado y estático con Chromium y FFmpeg reales; voz Qwen3-TTS real (E2E `media-voz`: MP4 de 59,1 s, 10 escenas); generación real de escenas con Ollama por CLI (`scripts/e2e.sh --profile real`, `bench/fidelidad`). | Flujo completo con Ollama real **por la UI en un navegador o en la ventana nativa**; botón rojo, Cmd+W y descarga por el panel de guardado a mano; Windows y Linux nativos; la prueba auditiva de las voces |

## Entorno de desarrollo

### Vigente (comprobado el 2026-11-25 en esta Mac)

- MacBook Air M1 de 8 GB (`sysctl hw.model`: `MacBookAir10,1`), macOS 26.6.2, unos 5,8 GiB libres en disco (`df -h /`): una compilación completa del workspace necesita `CARGO_TARGET_DIR` fuera del árbol y `-j2`.
- Rust 1.99.1 (`rust-toolchain.toml`; `rustc --version`), con `rustup` en `/opt/homebrew/opt/rustup/bin`. `cargo-deny` 0.22.0. Node v26.13.1. Python del sistema 3.9.6 (los scripts de documentación y verificación son compatibles).
- Ollama 0.40.18 con `qwen3:4b-instruct-2507-q4_K_M`, `qwen3:4b-thinking-2507-q4_K_M` y `nomic-embed-text` (`ollama list`). FFmpeg 9.1 `ffmpeg-full` con el filtro `subtitles` en `/opt/homebrew/opt/ffmpeg-full/bin`. Brave 158.1.100.58 como Chromium de las capturas. Docker 29.9.3.
- El motor de voz Qwen3-TTS vive en `~/Library/Application Support/Ferimenty/` (`models`, `voice-runtime`, `voces`).

### Histórico (2026-11-18, ya no describe el entorno)

- Ollama 0.40.16, Brave 157.1.99.57, 24 GB de disco liberados borrando cachés y sin `cargo` en el `PATH` de la sesión de entonces («no verificado que el árbol compile hoy»; sí compila, ver el [registro de continuidad](continuidad.md#estado-actual-2026-11-25)). Docker Desktop cerrado por el dueño durante las pruebas de aquel día.

## Pendientes abiertos (lista única)

La lista priorizada y verificable está en el bloque «Estado actual» del [registro de continuidad](continuidad.md#estado-actual-2026-11-25); aquí se conservan las decisiones del dueño y lo legal.

Decisiones del dueño:
- Plan de suscripción: CA-1, CA-3, CA-4 y Q24 son provisionales en C1. Confirmar Q1 y sus decisiones de precio, divisa y mercados, Q12 para la custodia de la raíz, Q26 para los textos legales, el estado operativo de A0 y las acciones de cuenta PayPal Business de Q30. CA-6 corresponde a la Fase W. [Preguntas del dueño](18-plan-suscripcion-referidos-y-proteccion.md#preguntas-abiertas-del-dueño-lista-única), [decisiones de C1](contratos/CLOUD-C1.md#8-decisiones-pendientes-del-dueño).
- Confirmar: MVP solo 18+; retención (video 21 d, voz 180 d, archivado 90 d, proyectos 18 m); TOTP del admin tecleado junto al código (ADM-05); sesiones (usuarios 14 d / 24 h inactividad; admin 8 h / 60 min), que suben el correo a ~20 por usuario/mes (SES como respaldo desde ~180 usuarios).
- Menor detectado: ¿verificación humana de hasta 72 h antes del borrado, o borrado automático? (recomendado: mantenerla).
- Prueba auditiva de «Lucía» y «Mateo» (v14) y de la réplica; el comentario sobre `lola` de Kyutai queda sin efecto mientras las voces incluidas sean las diseñadas con Qwen3-TTS.
- Compartir el sistema propio de memoria para LLM; logo, favicons y OG de Ferimenty (no existen); paleta del preset `simple-eficaz` (02) a Zeedatik.

Técnicas (prioridades y comandos en el bloque «Estado actual» del registro de continuidad):
- Fidelidad de escenas: objetos integrados, fondos, ortografía de títulos, N10 (`cta-end`) y falsos positivos por alias ([ESCENAS-FIDELIDAD](contratos/ESCENAS-FIDELIDAD.md)).
- Voz: prueba auditiva, 1,7B sin medir, Windows, Linux y Docker sin probar, descarga completa de 2 GB cronometrada.
- App: Windows y Linux, botón rojo, Cmd+W y descarga a mano, `localStorage` que no persiste por el puerto cambiante.
- Guion v8: longitud 69-93 palabras frente a 114-123 en Ollama CPU y protagonista sin nombre propio; calibración del crítico.
- Rendimiento: perfil por etapas con Ollama nativo.
- Modo LLM anfitrión por MCP: diseñado, sin implementar.
- Cloud y pagos: E2E de Stripe con credenciales reales, PayPal, dominio y textos legales con abogado.
- Seguridad: prompt injection en el modo anfitrión; aislamiento del procesado de muestras de voz en contenedor sin red; registro de peticiones bloqueadas del navegador.
- Docker/VPS: imagen con contrato v14, Ollama CPU con Qwen, benchmarks de 08 en un VPS real antes de contratar.
- Atestación de voz: el modo local ya muestra las 4 declaraciones del texto legal (`ATTESTATION_ITEMS_ES` en `crates/ferimenty-domain/src/model/voice.rs`, comparadas por una prueba con la [política de voz](legal/politica-de-voz-clonada-y-consentimiento.md)); los docs 05, 06 (VOZ-01) y 09 conservan 5 códigos o conceptos: unificarlos. Revisión del abogado pendiente.
- Fuentes y logo de Ferimenty faltantes.

Legales y proveedores:
- Revisión de abogado ([J] en 09, 13 y `legal/`; los borradores tienen campos `[POR COMPLETAR]`): jurisdicción y datos del titular; plazos de actualización (15/30 d), retención de aceptaciones (5/10 años), de reportes y de correos bloqueados (24 m); art. 50(2) AI Act (aviso de contenido generado por IA en el video); contenido sexual con menores; DMCA; atestación de la réplica de voz.
- Proveedores: precios de 10 de fuentes secundarias (confirmar); Resend + respaldo de correo; licencia de TwIL si algún día se reconsiderara.
