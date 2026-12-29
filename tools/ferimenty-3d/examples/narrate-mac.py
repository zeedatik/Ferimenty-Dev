"""Generate the WAV fixtures for the Ferimenty assembly test using macOS speech."""
from pathlib import Path
import json
import subprocess
import sys
import wave

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=False)
(out / 'renders').mkdir()
source = Path(sys.argv[2]) if len(sys.argv)>2 else Path(__file__).with_name('script.json')
script = json.loads(source.read_text())
times = []
for index, text in enumerate(script['beats']):
    voice = out / f'{index}.aiff'
    wav = out / f'{index}.wav'
    subprocess.run(['say', '-v', 'Paulina', '-r', '155', '-o', voice, text], check=True)
    subprocess.run(['ffmpeg', '-v', 'error', '-i', voice, '-af', 'apad=pad_dur=0.28',
                    '-ar', '48000', '-ac', '1', '-c:a', 'pcm_s16le', wav], check=True)
    with wave.open(str(wav)) as audio:
        times.append(audio.getnframes() / audio.getframerate())
(out / 'times.json').write_text(json.dumps(times))
