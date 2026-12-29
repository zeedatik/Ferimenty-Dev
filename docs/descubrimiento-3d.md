# Dirección de acciones y descubrimientos en Ferimenty

[Próxima compilación · Componentes 3D, paquete Mac y verificación MCP](integracion-3d-agentes.md#próxima-compilación-de-ferimenty)

[El helado fugitivo](../releases/Mac/Helado-fugitivo.mp4) · [36 vistas previas](../pruebas/descubrimiento/sheet.jpg) · [Escenas editables](../releases/Mac/Descubrimiento/Helado-escenas.zip) · Aplicación de prueba para Mac (paquete ya borrado)

## Flujo de autoría

El agente consulta get_video_options y ferimenty://playbook/3d, escribe el guion y genera la voz. Tras plan_scene_visuals y plan_scene_motion, entrega una escena v2 por frase mediante submit_scene_3d. En cada descubrimiento muestra la mirada, lo que ve el protagonista y su reacción. Reserva un encuadre que permita distinguir la sorpresa incluso sin subtítulos. En el arranque usa la primera imagen para demostrar lo extraordinario.

Fragmento para una escena con las pistas Fresa y Teo, después de generar una voz que contenga «tenis» una sola vez.

```json
{
  "direct": {
    "street": {"at": [0,-1.05,-4.6], "count": 3},
    "cuts": [
      {"at": 0, "purpose": "effect", "focus": "Fresa", "to": {"zoom": 3}},
      {"at": 0.25, "purpose": "look", "focus": "Teo", "to": {"zoom": 4}},
      {"at": "tenis", "purpose": "reveal", "focus": "Fresa", "offset": [0,-0.55,0], "to": {"zoom": 4}},
      {"at": 0.86, "purpose": "reaction", "focus": "Teo", "to": {"zoom": 3.6}}
    ]
  }
}
```

Usa marcas crecientes. Con focus se calcula el target que falte en cada extremo del plano, después de compilar las acciones. Se interpola en línea recta entre ambos puntos. Para trayectorias curvas o saltos muy altos divide el plano o dirige la cámara manualmente. El offset se suma en ejes del mundo multiplicado por la escala del sujeto. Por defecto se centra la cabeza de un actor block y el origen de los demás. Un target explícito tiene prioridad. Un plano action puede mantener una cámara libre.

El compilador exige una pista de performance para effect y reveal. Rechaza la escala invisible al inicio del efecto o en el centro del descubrimiento. El MCP devuelve purpose, focus y framing en shot_review. En cinco instantes estima si entra en cuadro el centro de alguna de las primeras 24 piezas, o la cara en look y reaction de block. check_framing señala una ausencia en la muestra clave. Ni la escala ni la proyección descartan oclusiones. Revisa las imágenes de preview_scene_3d antes de devolver el review_token en document.reviewed. Si sampled es falso, comprueba el plano en video.

street crea entre una y seis fachadas con toldos, ventanas, marcos, cornisas, puertas y chimeneas. Cada casa ocupa 3,2 unidades de ancho, 1,6 de fondo en el cuerpo principal y 24 nodos de los 192 disponibles. El centro de la fila se coloca en la base indicada por at. Para mantener continuidad usa reuse y evita volver a crear la misma fila. Los elementos narrativos como la casa de chocolate son geometría diseñada por el agente.

## Integración y prueba

Compila y distribuye juntos el ejecutable de Ferimenty y ferimenty-3d. El motor anterior rechaza focus y purpose en los shots compilados. Reinicia el servidor MCP y refresca herramientas y recursos. Los proyectos sin estos campos siguen admitidos. El ZIP incluye los documentos de autor s01 a s04, las versiones resueltas b01 a b04 y el guion. La voz se genera aparte.

[Procedimiento reproducible](continuidad.md) · [Revisión del paquete](../pruebas/descubrimiento/release-check.json) · [Montaje](../pruebas/descubrimiento/montaje.jpg) · [Transcripción automática](../pruebas/descubrimiento/transcripcion.txt)

## Criaturas bípedas y detalle de calle

[Escena mínima](../pruebas/paso-criatura/paso.json) · [Video](../releases/Mac/Paso-criatura.mp4) · [Seis cuadros consecutivos](../pruebas/paso-criatura/paso.jpg)

En pistas custom añade `"stride":[-0.38,0.195,0.50]` y una acción walk o run. Los valores son altura local de la cadera, distancia lateral de cada pata al centro y altura de cadera sobre el suelo. A escala 1 la raíz del ejemplo va en Y = −0,17 para pisar en −1,05. Omite las patas rígidas de parts. El motor genera dos segmentos por pata, tenis rojos y suelas claras. El campo legs permite elegir el color de las patas. En recorridos rectos alterna los apoyos por distancia. Para aceras, faroles y jardineras usa `direct.street.detail=true`, que consume 36 nodos por fachada en vez de 24. Actualiza juntos compilador, recurso MCP, esquema y motor.
