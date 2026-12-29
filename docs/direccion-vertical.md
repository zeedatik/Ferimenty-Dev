# Dirección por palabra y apoyo de pies

[Acción inicial, encuadre por sujeto y descubrimientos · El helado fugitivo](descubrimiento-3d.md)

[Entrega exprés](../releases/Mac/Entrega-expres.mp4) · [Montaje](../pruebas/direccion-vertical/montaje.jpg) · [Pasos](../pruebas/direccion-vertical/pasos.jpg) · [Documentos de escena](../releases/Mac/Direccion-Vertical/Entrega-expres-escenas.zip)

## Cómo dirigir desde MCP

Lee ferimenty://playbook/3d. En una comedia vertical, muestra el fenómeno en acción, enseña una consecuencia distinta con cada ejemplo y guarda una reacción para el remate. Elige el encuadre por lo que cambia en la frase. Un detalle de los pies explica de dónde sale la caja. Un general permite contar los pisos ganados. Un acercamiento al mensajero revela el coste de los saltos.

Genera la voz antes de usar palabras. En submit_scene_3d añade al documento v2 un bloque como este si la narración dice «Salté y apareció una caja». Las pistas de actuación siguen la misma línea de tiempo durante los tres planos.

```json
{
  "direct": {
    "cuts": [
      {"at": 0, "to": {"target": [0, 0, 0], "zoom": 2}},
      {"at": "apareció", "to": {"target": [0, -0.55, 0], "zoom": 3}},
      {"at": "caja", "from": {"target": [0, 0.2, 0], "zoom": 2}, "to": {"target": [0, 0.4, 0], "zoom": 2.3}}
    ]
  }
}
```

El primer at vale 0. Usa entre 1 y 12 planos, con al menos un 1 % de la duración por plano. Elige una palabra única de la frase o una fracción de 0 a 1. La app resuelve la palabra al inicio de su marca de voz. Para enviar directamente al motor utiliza el documento compilado con shots. No combines cuts con shots ni con direct.camera. Si cambias la voz, vuelve a enviar el original y revisa las marcas. Comprueba con preview_scene_3d el objeto, la mirada y el resultado en pantalla. Una auditoría sin alertas no comprueba el sentido del chiste.

En preview_scene_3d, shot_review enumera los planos, la fracción de entrada (at), los segundos locales de la voz antes del ajuste de velocidad (seconds), las palabras que empiezan dentro (words) y los índices de las imágenes devueltas (frames, desde 1). Si sampled vale false, mira el clip para comprobar el plano omitido. Las nueve imágenes son una muestra uniforme.

El ZIP contiene s01 a s04 para el MCP y b01 a b04 ya resueltos para el motor. Conserva las frases de larga.txt para las marcas por palabra. Con otro texto hay que elegir nuevos anclajes.

## Integración

Distribuir juntos ferimenty, el recurso MCP, el esquema y el ejecutable ferimenty-3d. Reiniciar el servidor MCP y refrescar sus herramientas. El compilador traduce las distancias entre cortes a pesos. En planos fijos copia to a camera_from para evitar un barrido desde el plano anterior. El flujo previo con shots sigue disponible.

En personajes block, walk y run de direct.actions generan apoyos alternos según la distancia recorrida. El motor calcula la posición de cada tobillo y flexiona rodillas y codos de forma analítica, incluso si los cuadros se renderizan fuera de orden. El suelo se estima entre los extremos del tramo recto. Para escaleras, saltos y obstáculos hay que definir alturas y contactos propios. El ensayo usa claves de salto para Lola y run para Paco. Queda pendiente medir deslizamiento en curvas y superficies irregulares.

## Referencia y prueba

En Download (1).mp4 el fuego es visible al abrir. En 0,83 s cambia el ejemplo y en 1,83 s vuelve a cambiar el protagonista. FFmpeg detectó 146 cambios fuertes en los primeros 150 s al reducir a 96 píxeles de ancho y aplicar un umbral de 0,28. La mediana de los intervalos fue 0,93 s. Los destellos también pueden activar este detector. Usar el ritmo como orientación, sin imponer cortes a intervalos fijos.

[Registro y reproducción](continuidad.md) · [Verificación técnica](../pruebas/direccion-vertical/verificacion.json) · [Validación del paquete](../pruebas/direccion-vertical/release-check.json)


## Lectura del ensayo

La sucesión de cajas, la vista general de la torre y el carro vacío explican la broma. El primer paquete aparece pasados dos segundos. En la referencia el poder ya se ve en el primer cuadro. Para probar un arranque más inmediato, abre mostrando el resultado y vuelve al gesto que lo provoca. Cuando alguien descubre un lugar, intercala lo que ve entre su mirada y su reacción. En esta prueba se echa de menos ver el jardín completo.

[Medición de los siete cortes por palabra](../pruebas/direccion-vertical/cortes.json) · [Guion](../pruebas/direccion-vertical/larga.txt)
