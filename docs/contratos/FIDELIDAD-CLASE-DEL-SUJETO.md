# Fidelidad de imagen: la clase del sujeto (campo cerrado del director)

Estado: **director y cascada B5 implementados tras banderas independientes**. El director v2 emite `subject_class`, Rust lo guarda en `SceneDirection.subject.class` y B5 usa esa clase. El modelo puede elegir rasgos para cuadrúpedos y vehículos. Las siluetas específicas se seleccionan antes de pedir esos rasgos, también en plural. Parte de lo medido en el piloto S1 y en los bloques cortos de A: de los sujetos no humanos, el 45 % se sustituye por una persona y el dibujo libre de un 3B o 4B no se reconoce nunca. La salida que sí está a su alcance es **elegir de una lista**: el modelo dice de qué clase es el sujeto y con qué rasgos, y Rust dibuja la forma (B5). Complementa el [plan](PLAN-FIDELIDAD-IMAGEN-LLM-LOCAL.md) (F2, F4 y F6) y la [auditoría de prompts](FIDELIDAD-AUDITORIA-PROMPTS.md).

La [autoría local habitual](ESCENAS-FIDELIDAD.md#dibujo-local-de-elementos-fuera-del-catálogo) también puede usar las siluetas específicas del sujeto principal sin activar la cascada completa. Esta vía no cambia el reparto ni los símbolos elegidos por el editor.

## El campo

La salida del director usa `subject_class`, opcional, de una lista cerrada. Se persiste en `SceneDirection.subject.class` junto al nombre de `visual_action.subject`. Contrato aditivo (`serde(default, skip_serializing_if)`): las direcciones anteriores se leen igual.

| Clase | Qué cubre (ejemplos) | Plantilla de B5 |
|---|---|---|
| `persona` | cualquier figura humana del catálogo | catálogo, no plantilla |
| `mamifero` | pangolín, jirafa, perro, elefante, delfín, ballena | perfiles específicos para pangolín, jirafa, elefante, delfín y ballena. Cuadrúpedo genérico para el resto |
| `ave` | pájaro, gallina | ave con alas y pico |
| `reptil_anfibio` | tortuga, ajolote, rana, serpiente | anfibio, ajolote con branquias, tortuga con caparazón o serpiente sin patas |
| `pez` | pez, tiburón | pez con aletas |
| `cefalopodo` | pulpo, calamar | existe |
| `insecto` | hormiga, mariposa | insecto de seis patas |
| `vehiculo_terrestre` | bicicleta, carruaje, excavadora | vehículo con ruedas |
| `vehiculo_aereo` | avión, cohete | avión existe |
| `vehiculo_acuatico` | velero, barca | velero existe |
| `maquina` | robot, prensa, horno | máquina articulada |
| `instrumento` | piano, guitarra, violín | instrumento de cuerda o teclado |
| `edificio` | faro, casa, castillo | edificio con ventanas |
| `fenomeno_lugar` | volcán, aurora, lago | **no es un sujeto**: va a `place` y al fondo |
| `otro` | no encaja | marcador honesto |

Reglas: un valor fuera de la lista se registra como hallazgo informativo y se trata como `otro` (nada se pierde en silencio). `fenomeno_lugar` mueve el elemento a `place`: un sujeto nunca es un lugar. `persona` solo con un personaje del reparto.

## Rasgos

`visual_action.traits`: hasta 3 pares del vocabulario cerrado **de su clase** (color del token del preset y uno o dos rasgos de forma, como `cola: larga` o `hocico: pico`). Cada clase publica su vocabulario junto a su plantilla (lo define B5) y Rust descarta todo lo que no esté en él. Presupuesto: ≈ 35 tokens de salida por sujeto, ya medido en la prueba de viabilidad de plantillas.

## Enrutado (la cascada)

1. `persona` → figura del catálogo (como hoy).
2. clase con plantilla → plantilla de Rust, grande (≥ 18 % del alto), `resolved_by = template`; **no** entra una persona sustituta.
3. sin plantilla pero con un símbolo cuyo término principal coincide → símbolo.
4. si no → marcador honesto con el nombre del sujeto.

Sin dibujo libre para modelos de 3B a 4B.

B5 se activa con `FERIMENTY_SCENE_CLASS_TEMPLATES=1`, independientemente de B3. La reproducción de una dirección antigua usa el nombre del sujeto y un vocabulario léxico acotado. Si se especifica la clase en `direction.subject.class`, tiene prioridad para ese mismo sujeto. Un nombre desconocido aún puede resolverse por catálogo o por símbolo. Los colores de las formas provienen del preset. La clase es genérica y el parecido con una especie o modelo concreto se evalúa aparte.

## Dónde se pide

En el director v2 (`director_v2_nucleo.md`): una línea con la lista de clases y el campo en la salida, y los seis ejemplos actualizados (el pulpo `cefalopodo`, el faro `edificio`…). Un solo cambio de prompt, tras `FERIMENTY_SCENE_SUBJECT_CLASS=1` (apagada por defecto y, como todas, a pasar a configuración antes de servirla en web).

## Pruebas que exige

- Cada clase del enum tiene su fila en el prompt, su validación y su prueba de ida y vuelta.
- Una clase desconocida produce el hallazgo y `otro`, sin romper la escena.
- `fenomeno_lugar` mueve el sujeto a `place`.
- Con la bandera apagada, el mensaje del director es el de siempre.

## Cómo se prueba que funciona

Prueba de reconocimiento sin título con [`f02-sujetos-nuevos.json`](../../bench/fidelidad/fixtures/f02-sujetos-nuevos.json) (12 sujetos que no están en F0.1: pulpo, piano, robot, faro, jirafa, bicicleta, velero, avión, tortuga, mariposa, guitarra, cohete): hoja ciega sin títulos, el dueño puntúa «lo reconozco» de 0 a 2, meta ≥ 70 %, cascada encendida frente a apagada, Qwen y Llama. El reconocimiento de cada sujeto por el dueño sigue pendiente. El archivo está congelado con SHA-256 `d0a34ebc406c280ec95e54b59da5ff930807bd299d0fdec70dce5bf7f8d14b68`.

## Plan de bloques de medición (cada uno exige tu autorización)

Estimaciones a partir de los bloques ya corridos en esta Mac (M1, 8 GB; Qwen3-4B Q4_K_M ocupa ≈ 3,9 GB en la GPU y Chromium y el servidor suman ≈ 1 GB más). **No se lanza ninguno sin permiso**, y mientras corre no se compila ni se usa la Mac para otra cosa pesada.

| Bloque | Qué es | Duración | Memoria |
|---|---|---|---|
| M1 | Director v2 más hoja de hechos, un caso (pangolín), con imágenes | ≈ 10 min | modelo + Chromium: ≈ 5 GB; con otras apps abiertas entra en swap |
| M2 | Lo mismo con ajolote | ≈ 10 min (22 min si la Mac está en swap) | igual |
| M3 | Clase del sujeto sobre pangolín y ajolote (después de implementarla y de que B5 tenga plantillas) | ≈ 20 min | igual |
| M4 | Prueba de reconocimiento: 12 sujetos de F0.2 con la cascada encendida | ≈ 35 min en tandas de 3 sujetos | igual, en tandas con pausa |

Solo se corre un bloque a la vez, con el candado, y se analiza antes de decidir el siguiente.
