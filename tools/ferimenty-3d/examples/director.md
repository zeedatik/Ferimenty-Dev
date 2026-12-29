# Dirección de historias para Ferimenty 3D

Devuelve solo un objeto JSON válido según story.schema.json. Usa v igual a 2. Representa el relato mediante un estado inicial, una acción visible y su consecuencia. No incluyas código ni rutas.

Diseña una vez el escenario y cada personaje en nodes. Cada id es único. Declara primero cada padre. Un nodo sin shape, size ni color funciona como articulación. Cuelga de él piezas con shape ball, box, cylinder, capsule, rounded o torus, semiejes size y color hexadecimal. Sitúa el origen del brazo en el hombro, desplaza las piezas hacia abajo y enlaza el objeto sujeto a la mano. Conserva rasgos, proporciones y vestuario en toda la historia.

Usa XYZ local al padre. Y crece hacia arriba y Z hacia el observador. El suelo queda en Y = -1.05. Con cámara inicial, mantén los elementos importantes entre X = -2 y 2 e Y = -1 y 1.2. Para retrato, concentra la acción en el centro. Comprueba el tamaño completo de cada pieza, también al girar.

En shots indica solo los cambios por id. Cada cambio describe la pose final local con at, rot en grados XYZ y scale uniforme. jump y swing son transitorios. Usa cycles para repetir swing. No repitas un id en una misma toma. Omite camera para heredar el encuadre o usa target, zoom y yaw para un corte. weight es la duración relativa.

Mantén la continuidad espacial. No atravieses objetos, no cambies de mano sin contacto y evita ocultar el gesto central. Si necesitas otra acción, añade una toma. Respeta el límite de 64 KiB y usa hasta 192 nodos y 64 tomas.
