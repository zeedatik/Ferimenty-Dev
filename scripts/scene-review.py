"""Crea una vista local autónoma desde composiciones Ferimenty validadas."""
from pathlib import Path
import json, base64, argparse

def build(folder, destination):
    repo=Path(__file__).resolve().parents[1]
    data=json.loads((folder/'escenas.json').read_text())
    trial=json.loads((folder/'ensayo.json').read_text())
    if [(s['scene_id'],s['start'],s['end']) for s in data['scenes']] != [(s['scene_id'],s['start'],s['end']) for s in trial['scenes']]:
        raise ValueError('Los cortes difieren')
    rows=[]
    for a,b in zip(data['scenes'],trial['scenes']):
        row={k:a[k] for k in ('scene_id','start','end','beat','defs','svg','motion')}
        if a['svg']!=b['svg'] or a['motion']!=b['motion'] or a['defs']!=b['defs']:
            row['variant']={k:b[k] for k in ('svg','motion','defs')}
        rows.append(row)
    audio=base64.b64encode((folder/'audio.m4a').read_bytes()).decode()
    page=(repo/'scripts/scene-review.template.html').read_text()
    page=page.replace('/*RUNTIME*/',(repo/'crates/ferimenty-render-plan/src/motion_runtime.js').read_text())
    page=page.replace('/*CONTACTS*/',(repo/'crates/ferimenty-adapter-capture-chromium/src/contacts.js').read_text())
    page=page.replace('/*DATA*/',json.dumps({'fps':data['fps'],'rows':rows},ensure_ascii=False).replace('<','\\u003c'))
    destination.write_text(page.replace('AUDIO_DATA',audio))

if __name__=='__main__':
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('folder',type=Path)
    ap.add_argument('destination',type=Path)
    opts=ap.parse_args()
    build(opts.folder,opts.destination)
