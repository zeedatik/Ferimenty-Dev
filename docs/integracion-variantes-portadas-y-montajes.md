# Idiomas, portadas, videos importados y montajes propios

Cómo se cambia de idioma en el resultado, cómo se traduce un proyecto 3D, cómo entra una portada ya hecha o un MP4 terminado
y cómo se arma un video con música y tiempos propios. La guía que leen las IA es [montaje-agentes.md](montaje-agentes.md)
(`ferimenty://playbook/montaje`). Implementado el 2026-12-28.

## Decisiones

| Tema | Decisión | Por qué |
|---|---|---|
| Versión por idioma | Sigue siendo un proyecto vinculado, con su voz, video, portada y publicación | No hay que migrar nada y el original no se toca |
| Selector | Barra sobre el reproductor con formato e idioma; cambia de proyecto sin recargar la página | Se ve sin desplazarse |
| Selección recordada | En el navegador, por proyecto original; abrir una versión directamente también la elige | Es una preferencia de pantalla, no un dato del video |
| Traducción 3D | Copia documentos, modelos, escenarios y montaje; no pide PNG | Lo visual no depende del idioma |
| Aprobación heredada | Vale mientras el documento, los modelos y el plan sean los del original aprobado; si algo cambió, se pide revisar | No repetir una revisión que ya se hizo, sin dar por buena otra cosa |
| Montaje | Un JSON (`montaje.json`) con tramos, pistas y marcas; los tiempos pueden ser anclas | Al cambiar la voz, lo anclado se recoloca solo |
| Audio del montaje | Se mezcla aparte en 48 kHz estéreo y se une a la imagen sin recomprimirla | Cambiar la música no obliga a renderizar |
| MP4 externo | `import_render` comprueba, copia y registra; nunca reemplaza una versión | Nadie vuelve a escribir en SQLite |
| Sincronía entre procesos | La pantalla pregunta cada 5 s por una `huella` de lo visible | Los avisos en vivo no salen del proceso que trabaja, y el MCP es otro |

## Uso

**En la app.** Sobre el video: `Formato [9:16] [+ 16:9] [+ 1:1]   Idioma [Español] [Inglés]`. Un botón con `+` crea lo que
falta. Bajo la barra aparece el avance de cada versión. Al cambiar de idioma cambian video, portada, título, descripción y
hashtags. Un formato solo se ofrece como listo si se exportó después del video que se está viendo.

**Por MCP.**

| Herramienta | Para qué |
|---|---|
| `create_language_variant` | 2D o 3D. `translations` acepta `s01` o `b01`. `montage_texts` traduce los rótulos del montaje. `lip_sync` (por defecto `false`) mueve los labios con la voz nueva. La respuesta trae `reutilizado` |
| `submit_publication` | `cover_path` (PNG o JPG terminado) o `cover_svg`; `cover_has_title`; `description` |
| `get_publication_tasks` | `completa`, `falta` y la portada real del proyecto |
| `import_render` | MP4 terminado, con idioma y fuentes del montaje |
| `submit_montage`, `get_montage` | Línea de tiempo propia y su vista previa |
| `get_project_status` | Añade `salidas`: video, idiomas, publicación, montaje y `huella` |

Son 62 herramientas en total.

## Dónde queda cada cosa

```text
montaje.json                 el montaje vigente
medios/<huella>.<ext>        música, efectos, videos e imágenes copiados al proyecto
montajes/vN/                 el montaje (o las fuentes importadas) con el que se hizo video_vN
renders/video_vN.mp4         cada ensamblado o importación, sin sobrescribir
renders/.clips/              tramos ya codificados; se reutilizan si no cambian
publicacion/                 portada.png y kit.json
```

## Qué se vuelve a hacer

- Cada tramo tiene una clave con su documento, duración, tamaño, subtítulos y fundidos. Si no cambia, el tramo se une sin
  recomprimir. Si solo cambia el audio, todos se reutilizan.
- Una versión en otro idioma empieza con los tramos del original. Se reutilizan los que no dependen de la voz (música,
  animación de duración fija, sin subtítulos). Los que llevan voz se renderizan otra vez en este
  equipo, porque cambian su duración y sus subtítulos. No gasta tokens.
- La IA solo traduce los textos y llama una vez con `start=true`. Los labios 3D se mueven como en el original, salvo que la
  persona pida `lip_sync` (en la app, la casilla «Ajustar labios»). La boca heredada está en `assets/3d/*.boca.json`. Pedir
  `lip_sync` en una versión que ya existe la quita, y cambia al volver a ensamblar. En un montaje, los tramos sueltos la
  heredan si el original se ensambló con esta compilación o una posterior; si no, siguen la voz nueva.
- Un video importado llega ya unido: sus fotogramas no se pueden reutilizar por tramos hasta que exista como montaje.

## Límites

- El montaje dura hasta 15 minutos, con un máximo de 200 tramos, 200 pistas y 200 textos. Cada toma 3D, hasta 30 s.
- «Ensamblar» en un proyecto importado arma el video con las escenas o el montaje de la app, como versión nueva. El importado
  se conserva. Para otros formatos, «Exportar» usa el propio video importado.
- La versión en otro idioma de un video 3D cuenta como otro video 3D en el cupo gratuito de un día. Importar no gasta cupo.
- Los golpes de una canción se detectan por cambios de energía; en música muy continua conviene usar `time`.

