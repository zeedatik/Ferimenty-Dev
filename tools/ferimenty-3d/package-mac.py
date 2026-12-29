"""Bundle an already built native executable with the contract, examples and notices."""
import json
from pathlib import Path
import subprocess
import sys
import zipfile

tool = Path(__file__).resolve().parent
root = tool.parents[1]
out = root / 'releases/Mac'
meta = json.loads(subprocess.check_output(
    ['cargo', 'metadata', '--offline', '--locked', '--format-version', '1'], cwd=tool))


def notices():
    """(ruta, contenido) de las licencias de las dependencias del motor."""
    for package in meta['packages']:
        if not package['source']:
            continue
        folder = Path(package['manifest_path']).parent
        for name in ['LICENSE-MIT', 'LICENSE-UNICODE']:
            if name == 'LICENSE-MIT' or (folder / name).exists():
                yield f'licenses/{folder.name}/{name}', (folder / name).read_bytes()
        if package['name'] == 'jpeg-encoder':
            notice = (folder / 'src/fdct.rs').read_text().split('*/')[0]
            yield f'licenses/{folder.name}/IJG.txt', (notice + '*/').encode()


# `--notices DIR` solo deja los avisos (lo usa deploy/macos/build-app.sh).
if len(sys.argv) == 3 and sys.argv[1] == '--notices':
    target = Path(sys.argv[2])
    for name, data in notices():
        (target / name).parent.mkdir(parents=True, exist_ok=True)
        (target / name).write_bytes(data)
    (target / 'NOTICE.txt').write_text(
        'This software is based in part on the work of the Independent JPEG Group.\n')
    sys.exit(0)

with zipfile.ZipFile(out / 'ferimenty-3d-arm64.zip', 'w', zipfile.ZIP_DEFLATED) as bundle:
    bundle.write(out / 'ferimenty-3d', 'ferimenty-3d')
    bundle.write(tool / 'scene.schema.json', 'scene.schema.json')
    bundle.write(tool / 'story.schema.json', 'story.schema.json')
    assets = root / 'crates/ferimenty-playbook/assets'
    for relative in ['schemas/diseno_3d.schema.json', 'prompts/diseno_3d.md', 'prompts/cine_3d.md', 'prompts/director_3d.md']:
        bundle.write(assets / relative, relative)
    contract = json.loads((tool / 'script.schema.json').read_text())
    contract['properties']['design']['$ref'] = 'schemas/diseno_3d.schema.json'
    bundle.writestr('script.schema.json', json.dumps(contract, indent=2))
    bundle.write(tool / 'examples/library/cast.json', 'examples/library/cast.json')
    for example in sorted((tool / 'examples').glob('*')):
        if example.is_file():
            bundle.write(example, 'examples/' + example.name)
    bundle.writestr('LEEME.txt', """Ferimenty 3D v3 · macOS arm64
En v3, actions describe la acción de cada frase. voice_role narration deja las bocas en reposo.
Para diálogo usar voice_role dialogue y speech.speaker 0 o 1. Ver examples/acting.json.
Para ver la avenida con personajes humanos y un objeto que rebota contra el brazo
./ferimenty-3d video avenida.mp4 1280 720 30 90 < examples/avenue.json
Para probar fonemas con tiempos en milisegundos y curva a 40 Hz
./ferimenty-3d video voz.mp4 1280 720 30 112 < examples/phones.json
El motor entrega imagen sin audio. Ferimenty monta la grabación aparte.
Para probar mallas estáticas con colisión de esferas y paisaje usa examples/mesh.json a 90 cuadros y 30 fps. effects.outdoors activa el paisaje en v2 y v3.
Para probar obstáculos curvos y rotados usar examples/ramp.json a 90 cuadros y 30 fps.

Física v2 y materiales
./ferimenty-3d video impacto.mp4 960 540 30 90 < examples/impact.json
./ferimenty-3d video calle.mp4 960 540 30 60 < examples/materials.json
Usa physics.seconds para la duración simulada. La tasa y la cantidad de cuadros se indican al exportar.

Actuación v3 con ejemplos de iluminación y voz
FERIMENTY_3D_AA=2 ./ferimenty-3d video voz.mp4 960 540 30 90 < examples/acting.json
La pista speech mueve la boca. El MP4 del motor es mudo y Ferimenty añade la voz en el montaje.
Iluminación con lighting auto, studio, moon o sunset. AA=2 usa cuatro muestras hasta 1080p.

Diseño desde el guion con Ollama local, Qwen3 4B Instruct y Python 3
python3 examples/design.py < examples/island.json > isla.json
./ferimenty-3d check < isla.json
./ferimenty-3d video isla.mp4 1280 720 30 360 < isla.json

Para reproducir el diseño guardado sin Ollama
./ferimenty-3d video isla-guardada.mp4 1280 720 30 360 < examples/island-designed.json

Perfiles de dirección y fichas reutilizables
./ferimenty-3d compact < examples/journey-base.json > compacto.json
./ferimenty-3d video mundos.mp4 1280 720 30 540 < examples/worlds-designed.json
python3 examples/design.py --profile compact --cast-file examples/library/cast.json < examples/worlds-base.json > reparto.json
python3 examples/design.py --profile director < examples/journey-base.json > direccion.json
La última línea usa Ollama. FERIMENTY_MODEL elige un modelo ya disponible.

Recorrido por el bosque y el pueblo
./ferimenty-3d plan < examples/journey-designed.json
./ferimenty-3d video viaje.mp4 1280 720 30 540 < examples/journey-designed.json
Para generar una dirección diferente con Ollama
python3 examples/design.py --cinema < examples/journey-base.json > variante.json

Esqueletos adaptativos sin conexión
./ferimenty-3d plan < examples/trail-designed.json
./ferimenty-3d video bosque.mp4 1280 720 30 360 < examples/trail-designed.json
./ferimenty-3d video vuelo.mp4 1280 720 30 360 < examples/sky-designed.json
En anatomy usa kind human, biped, quadruped, bird o dragon.
legs y torso admiten enteros de 80 a 120. wings y tail van de 0 a 100.

Para probar sin modelo en Terminal
./ferimenty-3d plan < examples/script.json
./ferimenty-3d video historia.mp4 1280 720 30 360 < examples/script.json
./ferimenty-3d check < examples/garden.json
./ferimenty-3d video jardin.mp4 1280 720 30 240 < examples/garden.json
./ferimenty-3d split tomas < examples/garden.json
./ferimenty-3d check < examples/gift.json
./ferimenty-3d video escena.mp4 1280 720 30 90 < examples/gift.json

El video requiere ffmpeg con libx264 en PATH. No se incluye FFmpeg.
Para generar JPEG sin FFmpeg
./ferimenty-3d frames toma 1280 720 30 90 < examples/orbit.json

Para una escena libre con Ollama y Qwen3 4B Instruct
export FERIMENTY_3D_BIN="$PWD/ferimenty-3d"
python3 examples/compose.py "Una esfera naranja salta sobre una caja azul" > toma.json
./ferimenty-3d video toma.mp4 < toma.json

This software is based in part on the work of the Independent JPEG Group.
""")
    for name, data in notices():
        bundle.writestr(name, data)
