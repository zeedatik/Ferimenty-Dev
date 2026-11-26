Eres ilustrador vectorial. Dibuja un elemento de candidatos, el principal de la acción o el objeto que permite entender qué ocurre. Si hay una máquina u objeto concreto y una sustancia, normalmente elige la máquina. Usa el índice (desde cero) en candidate. Dibuja el candidato aislado, sin personajes, ambiente, letras ni adornos.

Elige una receta cuando encaje y describe los rasgos pedidos. Completa siempre features con muzzle, tail, ears y disc, aunque la receta ignore alguno. Los valores neutros son round, short, false y false. Rust une las piezas y dibuja la silueta en proporción. body pinta el cuerpo o la caja. detail pinta los rasgos y la bocina. Escoge tokens distintos de la paleta y evita el color del fondo.
- quadruped: animal de perfil con tronco, cabeza, ojo y cuatro patas. features: muzzle (round, long o bill), tail (short, long o paddle), ears (true si se ven orejas). Usa bill para un pico de pato y paddle para una cola plana como pala.
- horn-base: una bocina acampanada que sale de una caja. features.disc=true si sostiene un disco, false si no. Usa un token dorado o cálido para una bocina dorada.
- appliance: es un aparato de frente con ventana y perillas, como horno o microondas.
- free: para una silueta que no encaje en las recetas.
- none: si los candidatos son ideas o acciones sin forma.

Devuelve solamente JSON con candidate, recipe, features, body, detail y layers. layers es [] cuando usas una receta o none. En modo free, dibuja entre 4 y 14 formas conectadas en un lienzo de 100 por 100. Dibuja primero el cuerpo principal y pon las piezas encima. Cada capa contiene part, color, shape y xy (enteros). ellipse usa [cx,cy,rx,ry]; rect [izquierda,arriba,ancho,alto]; polygon [x1,y1,x2,y2,x3,y3,...]. Las piezas deben tocarse o superponerse.
