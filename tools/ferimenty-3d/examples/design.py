"""Produce one reusable design via local Ollama. Read a v3 script from stdin."""
import argparse
from pathlib import Path
import json
import os
import sys
import subprocess
import urllib.request

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--single-set', action='store_true',
                    help='Limita el diseño a un solo escenario para toda la historia.')
parser.add_argument('--cinema', action='store_true', help='Planifica recorrido, arquitectura y transiciones. Reutiliza design si existe.')
parser.add_argument('--profile', choices=['compact','director'], help='Implica --cinema.')
parser.add_argument('--cast-file',type=Path,help='Biblioteca JSON de actores por nombre exacto.')
args = parser.parse_args()
args.cinema = args.cinema or bool(args.profile)
folder = Path(__file__).resolve().parent.parent
assets = folder.parents[1] / 'crates/ferimenty-playbook/assets' if (folder/'Cargo.toml').is_file() else folder
binary = os.getenv('FERIMENTY_3D_BIN') or (folder/'ferimenty-3d' if (folder/'ferimenty-3d').is_file()
                                           else folder.parents[1]/'releases/Mac/ferimenty-3d')
script = json.load(sys.stdin)
schema = json.loads((assets / 'schemas/diseno_3d.schema.json').read_text())
cinema = schema['properties'].pop('cinema')
prompt = (assets / 'prompts/diseno_3d.md').read_text()
if args.single_set:
    schema['properties']['sets']['maxItems'] = 1
    prompt += '\nToda la historia ocurre en un único escenario. Devuelve un solo set con from=0.'
user = dict(cast=script['cast'], descriptions=script.pop('descriptions',['','']),
            beats=list(enumerate(script['beats'])))
def ask(prompt, user, schema, budget):
    payload = dict(model=os.getenv('FERIMENTY_MODEL','qwen3:4b-instruct-2507-q4_K_M'),
                   messages=[dict(role='system',content=prompt),
                             dict(role='user',content=json.dumps(user,ensure_ascii=False))],
                   format=schema,think=False,stream=False,keep_alive=0,
                   options=dict(num_ctx=16384 if budget>5000 else 8192,num_predict=budget,temperature=0.35))
    with urllib.request.urlopen('http://127.0.0.1:11434/api/chat',
                                json.dumps(payload).encode(),timeout=600) as response:
        return json.loads(json.load(response)['message']['content'])

cards={}
if args.cast_file:
    if args.cast_file.stat().st_size>65536:
        parser.error('La biblioteca supera 64 KiB')
    library=json.loads(args.cast_file.read_text())
    for slot,name in zip(['left','right'],script['cast']):
        if name in library:
            cards[slot]=library[name]
            schema['required'].remove(slot)
            del schema['properties'][slot]
if not args.cinema or 'design' not in script:
    if cards:
        prompt+='\nLas fichas fijas ya existen. Omite esos actores en la respuesta.'
    if args.profile=='director':
        prompt+='\nAmplía el detalle según la historia hasta 24 piezas por actor y 64 por lugar. Prioriza siluetas diferentes y profundidad ambiental dentro del presupuesto global.'
    script['design'] = ask(prompt,dict(user,fixed=cards),schema,8000 if args.profile=='director' else 3200)
script['design'].update(cards)
if args.profile:
    script['design'].pop('cinema',None)
    proposal=json.loads(subprocess.run([binary,'compact'],input=json.dumps(script,ensure_ascii=False).encode(),
                                        stdout=subprocess.PIPE,check=True).stdout)['design']['cinema']
    if args.profile=='compact':
        script['design']['cinema']=proposal
    else:
        user['proposal']=proposal
        user['actors']=[script['design'][k] for k in ('left','right')]
if args.cinema and args.profile!='compact':
    director = args.profile=='director'
    direction=(assets/'prompts/cine_3d.md').read_text()
    shot=cinema['properties']['shots']['items']
    if director:
        direction+='\n'+(assets/'prompts/director_3d.md').read_text()
        cinema['required'].append('styles')
        shot['required'].append('blocking')
    else:
        cinema['properties'].pop('styles')
        shot['properties'].pop('blocking')
    sets = script['design']['sets']
    user['places'] = [[i,s['landmark'],s['from']] for i,s in enumerate(sets)]
    for key, count in [('shots',len(script['beats'])),('sites',len(sets))]:
        cinema['properties'][key].update(minItems=count,maxItems=count)
    cinema['properties']['shots']['items']['properties']['place']['maximum']=len(sets)-1
    starts = [site['from'] for site in sets]
    user['default_places'] = [sum(first <= i for first in starts)-1 for i in range(len(script['beats']))]
    for attempt in range(2):
        plan = ask(direction,user,cinema,12000 if director else 5000)
        if (len(plan['shots']) == len(script['beats']) and
                all(0 <= s['place'] < len(sets) and starts[s['place']] <= i
                    and (i not in starts or starts[s['place']] == i)
                    for i,s in enumerate(plan['shots']))):
            break
        user['correction'] = 'Corrige place siguiendo default_places salvo retornos a un lugar previo.'
    else:
        print('Índices incompatibles. Se aplicará la cronología de los lugares.',file=sys.stderr)
        for shot, place in zip(plan['shots'],([s["place"] for s in proposal["shots"]] if director else user["default_places"])):
            shot['place'] = place
    script['design']['cinema'] = plan
data = json.dumps(script, ensure_ascii=False, separators=(',', ':')).encode()
subprocess.run([binary, 'check'], input=data, check=True, stdout=subprocess.DEVNULL, timeout=300)
sys.stdout.buffer.write(data)
