# Fidelidad de imagen: la clase del sujeto (campo cerrado del director)

Estado: **primer corte implementado tras bandera** (2026-12-08): el director escribe `subject_class` y Rust lo convierte en `subject.class`, que es lo que lee la cascada de B5. Falta medirlo con un modelo real. Parte de lo medido en el piloto S1 y en los bloques cortos de A: de los sujetos no humanos, el 45 % se sustituye por una persona y el dibujo libre de un 3B o 4B no se reconoce nunca. La salida que sí está a su alcance es **elegir de una lista**: el modelo dice de qué clase es el sujeto y con qué rasgos, y Rust dibuja la forma (B5). Complementa el [plan](PLAN-FIDELIDAD-IMAGEN-LLM-LOCAL.md) (F2, F4 y F6) y la [auditoría de prompts](FIDELIDAD-AUDITORIA-PROMPTS.md).

## El campo

`visual_action.class`: opcional, de una lista cerrada. Contrato aditivo (`serde(default, skip_serializing_if)`): las direcciones anteriores se leen igual.

| Clase | Qué cubre (ejemplos) | Plantilla de B5 |
|---|---|---|
| `persona` | cualquier figura humana del catálogo | catálogo, no plantilla |
| `mamifero` | pangolín, jirafa, perro, leopardo | cuadrúpedo (existe) |
| `ave` | pájaro, gallina | por hacer |
| `reptil_anfibio` | tortuga, ajolote, rana | por hacer |
| `pez` | pez, tiburón | por hacer |
| `cefalopodo` | pulpo, calamar | existe |
| `insecto` | hormiga, mariposa | por hacer |
| `vehiculo_terrestre` | bicicleta, carruaje, excavadora | por hacer |
| `vehiculo_aereo` | avión, cohete | avión existe |
| `vehiculo_acuatico` | velero, barca | velero existe |
| `maquina` | robot, prensa, horno | por hacer |
| `instrumento` | piano, guitarra, violín | por hacer |
| `edificio` | faro, casa, castillo | por hacer |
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

## Dónde se pide

En el director v2 (`director_v2_nucleo.md`): una línea con la lista de clases y el campo en la salida, y los seis ejemplos actualizados (el pulpo `cefalopodo`, el faro `edificio`…). Un solo cambio de prompt, tras `FERIMENTY_SCENE_SUBJECT_CLASS=1` (apagada por defecto y, como todas, a pasar a configuración antes de servirla en web).

## Pruebas que exige

- Cada clase del enum tiene su fila en el prompt, su validación y su prueba de ida y vuelta.
- Una clase desconocida produce el hallazgo y `otro`, sin romper la escena.
- `fenomeno_lugar` mueve el sujeto a `place`.
- Con la bandera apagada, el mensaje del director es el de siempre.

## Cómo se prueba que funciona

Prueba de reconocimiento sin título con [`f02-sujetos-nuevos.json`](../../bench/fidelidad/fixtures/f02-sujetos-nuevos.json) (12 sujetos que no están en F0.1: pulpo, piano, robot, faro, jirafa, bicicleta, velero, avión, tortuga, mariposa, guitarra, cohete): hoja ciega sin títulos, el dueño puntúa «lo reconozco» de 0 a 2, meta ≥ 70 %, cascada encendida frente a apagada, Qwen y Llama. La mitad de esas clases aún no tienen plantilla: caerán en marcador, y eso también es un resultado (cuánto cubre de verdad lo dibujado por clase).

## Plan de bloques de medición (cada uno exige tu autorización)

Estimaciones a partir de los bloques ya corridos en esta Mac (M1, 8 GB; Qwen3-4B Q4_K_M ocupa ≈ 3,9 GB en la GPU y Chromium y el servidor suman ≈ 1 GB más). **No se lanza ninguno sin permiso**, y mientras corre no se compila ni se usa la Mac para otra cosa pesada.

| Bloque | Qué es | Duración | Memoria |
|---|---|---|---|
| M1 | Director v2 más hoja de hechos, un caso (pangolín), con imágenes | ≈ 10 min | modelo + Chromium: ≈ 5 GB; con otras apps abiertas entra en swap |
| M2 | Lo mismo con ajolote | ≈ 10 min (22 min si la Mac está en swap) | igual |
| M3 | Clase del sujeto sobre pangolín y ajolote (después de implementarla y de que B5 tenga plantillas) | ≈ 20 min | igual |
| M4 | Prueba de reconocimiento: 12 sujetos de F0.2 con la cascada encendida | ≈ 35 min en tandas de 3 sujetos | igual, en tandas con pausa |

Solo se corre un bloque a la vez, con el candado, y se analiza antes de decidir el siguiente.
