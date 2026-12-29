# Montaje propio: música, efectos y tiempos a tu gusto

Por defecto el video se arma escena por escena y cada una dura lo que su voz. Con `submit_montage` decides tú la
línea de tiempo entera: tramos sin narración, música de la persona, efectos, cambios de velocidad y tono, fundidos y
animaciones que caen justo en un golpe. Desde que existe un montaje, `assemble_video` y el botón de ensamblar lo usan;
`submit_montage` con `remove=true` vuelve al ensamblado normal.

1. `submit_montage(project_id, montage={...}, dry_run=true)`: valida y devuelve la línea de tiempo en segundos.
2. Lo mismo sin `dry_run`: guarda. Las rutas de `media` se copian al proyecto; el original no se toca.
3. `get_montage(project_id, preview=["tramo"])`: fotogramas reales de esos tramos 3D. Míralos.
4. `assemble_video`, `get_job` con `wait_seconds=50`. Cada ensamblado es una versión nueva; solo se vuelven a hacer los
   tramos que cambiaron, y si solo cambia el audio la imagen no se vuelve a comprimir.

## Ejemplo

```text
{"v":1,
 "media":{"tema":"/Users/ana/Música/tema.mp3","golpe":"/Users/ana/Efectos/golpe.wav","foto":"/Users/ana/foto.png"},
 "marks":{"pum":{"track":"musica","onset":3},"estribillo":{"track":"musica","time":48.2}},
 "segments":[
  {"id":"apertura","scene":"s01","tail":0.4,"fade_in":0.3},
  {"id":"caida","document":{"v":2,"nodes":[],"performance":[{"id":"yo","keys":[[0,0,0,0,1],["@pum",0,0,2,1]]}]},"until":"estribillo"},
  {"id":"baile","document_file":"/Users/ana/baile.json","seconds":6,"voice":"s02","voice_at":1.5},
  {"id":"cierre","media":"foto","seconds":2,"camera":"push-in","fade_out":0.8}],
 "audio":[
  {"id":"musica","media":"tema","at":0,"from":12,"until":"end","gain_db":[[0,-14],[6,-4]],"fade_out":1.5,"duck_db":9},
  {"media":"golpe","at":"pum","gain_db":2},
  {"id":"frena","media":"tema","at":"caida.end-2","from":60,"seconds":2,"speed":[[0,1],[2,0.4]],"pitch":"follow"}],
 "texts":[{"text":"FIN","at":"cierre+0.3","until":"cierre.end","place":"center","scale":1.6}]}
```

## Tiempos

Cualquier `at`, `until` o marca es un número de segundos o un ancla: `"baile"`, `"baile.end-0.5"`, `"pum+0.2"`, `"end"`.
Sirven los nombres de tramos, marcas y pistas; la voz de un tramo es `"voz:<tramo>"`. Usa anclas siempre que puedas: si la
voz cambia (otra toma, otro idioma), todo se recoloca solo.

- `marks`: un tiempo, `{"track","onset":N}` (el golpe número N detectado en lo que suena de esa pista) o `{"track","time":S}`
  (el segundo S del archivo original). Los golpes de cada archivo vienen en `media.<nombre>.onsets` como `[segundo, fuerza]`.
- Dentro de un documento 3D, donde va una fracción de 0 a 1 puedes escribir `"@pum"` o `"@+0.4"` (0,4 s desde el inicio del
  tramo): Ferimenty lo cambia por la fracción exacta.

## Tramos (`segments`, en orden)

Cada uno lleva exactamente una imagen: `scene` (una escena del proyecto, con su voz), `document` o `document_file` (un
documento 3D v2 propio de ese tramo) o `media` (video o imagen; `from` elige desde qué segundo; si su proporción no es la del video se ve entero, con franjas). Dura `seconds`, hasta
`until`, o lo que dure su voz más `voice_at` y `tail`. `voice:false` calla una escena; `voice:"s02"` le pone la voz de otra.
`fade_in` y `fade_out` son fundidos a negro. Un documento propio no necesita narración, y cada toma dura como máximo 30 s.

## Pistas (`audio`)

Las que quieras, a la vez: `media` o `voice` (la voz de una escena, para repetirla o deformarla). `gain_db`, `speed` y `pitch`
(semitonos) aceptan un valor o una curva `[[segundo, valor], ...]` contada desde el inicio de la pista. `pitch:"follow"` hace
que el tono siga a la velocidad como en una cinta; `"keep"` (lo normal) lo conserva. También `loop`, `reverse`, `normalize`,
`pan` (-1 a 1), `lowpass_hz`, `highpass_hz`, `echo:{delay,decay,repeats}`, `fade_in`, `fade_out` y `duck_db` (cuánto baja mientras
suena una voz). Para una transición musical, solapa dos pistas con sus fundidos.

## Textos y subtítulos

`captions` enciende o apaga los subtítulos de la voz. `texts` son rótulos en `top`, `center` o `bottom` con `scale` y `color`.

## Otro idioma

`create_language_variant` se lleva el montaje completo: mismas tomas, música y efectos, con la voz nueva y los tiempos
anclados recolocados. Entrega `montage_texts` con un texto por cada elemento de `texts`, en el mismo orden.
Tú solo traduces y llamas con `start=true`; no rehagas ni revises escenas. Los labios quedan como en el original, salvo que la
persona pida `lip_sync=true`.

## Si el video lo terminaste con otras herramientas

`import_render(project_id, path="/ruta/video.mp4", language="es", sources=[...])` lo comprueba y lo registra como versión
nueva. Nunca escribas en la base de datos ni copies archivos dentro del proyecto. Para otro idioma usa el mismo proyecto con
`language` y, si esa versión aún no existe, `translations`.

La persona debe tener derecho a usar la música que entrega: si no está claro, pregúntaselo.
