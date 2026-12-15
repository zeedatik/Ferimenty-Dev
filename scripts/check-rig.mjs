// Ejecuta los dos módulos JS originales en Chromium sin construir la aplicación.
import { readFileSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { once } from 'node:events';
import { spawn } from 'node:child_process';
import assert from 'node:assert/strict';

const dir = mkdtempSync(join(tmpdir(), 'ferimenty-rig-'));
const browser = process.env.CHROMIUM || '/Applications/Brave Browser.app/Contents/MacOS/Brave Browser';
const runtime = readFileSync('crates/ferimenty-render-plan/src/motion_runtime.js','utf8');
const audit = readFileSync('crates/ferimenty-adapter-capture-chromium/src/contacts.js','utf8');
const interval = [0,1];
const test = (part, test) => ({part,test,interval});
const actor = (root, parts, verify) => ({root, identity:root, parts, verify});
const contact = (kind, source, target) => ({kind,source,target,source_xy:[0,0],target_xy:[0,0],max_px:1,interval});
const cfg = {
  duration:1, entrance:'none', camera:{move:'push-in',amount:2},
  tracks:[{target:'pair',ease:'linear',keys:[{t:0},{t:1,x:60}]}],
  rig:{
    actors:[
      actor('pair',['eye','foot','brow'],[test('eye','blink'),test('foot','hold'),test('brow','move'),test('profile','pose')]),
      actor('rigid',['still'],[test('still','blink'),test('still','move')])
    ],
    poses:[{views:['front','profile'],keys:[{t:0,view:'front'},{t:0.5,view:'profile'}]}],
    landmarks:[{target:'brow',pivot:[90,40],keys:[{t:0,offset:[0,0],scale:[1,1]},{t:1,offset:[3,-4],scale:[1.1,1]}]}],
    eyes:[{eye:'eye',pupil:'iris',blink:[[0.3,0.7]],gaze:[{t:0,offset:[0,0]},{t:1,offset:[1,0]}]}],
    contacts:[
      {...contact('grip','foot','brow'),source_xy:[90,200],target_xy:[90,40],relative_to:{part:'foot',fraction:0.05},occluded:[[0,0.2]]},
      {...contact('wrist','sleeve','hand'),edge_entry:'left'},
      {...contact('wrist','inside','hand'),edge_entry:'left'},
      {...contact('support','foot','brow'),occluded:[[0,1]]}
    ]
  }
};
const people = Array.from({length: 6}, (_,i) => {
  cfg.rig.actors.push({root:'person'+i,identity:'id'+i,face:'face'+i,parts:['face'+i],reflection:i===5});
  return '<g id="person'+i+'" transform="translate('+(270+i*40)+' 190) scale('+(1+i/10)+')"><use id="face'+i+'" href="#maskFace"/></g>';
});
cfg.tracks.push({target:'key',ease:'linear',keys:[{t:0,x:35},{t:0.5,x:0},{t:1,x:-35}]});
cfg.rig.contacts.push(contact('grip','fingers','key'));
cfg.rig.contacts.push({...contact('support','fingers','hook'),interval:[0.55,1]});
cfg.rig.arms = [{upper:'upper',lower:'lower',hand:'palm',goal:'wheel',goal_xy:[15,0],
  shoulder:[285,260],lengths:[120,90],bend:1,grip:{xy:[22,6],angle:15,follow_rotation:true}}];
cfg.tracks.push({target:'wheel',ease:'linear',keys:[{t:0,r:-70},{t:0.5,r:25},{t:1,r:110}]});
const svg = `<svg class="art" width="600" height="320">
<g id="body"><g id="upper"><rect width="120" height="6"/></g><g id="lower"><rect width="90" height="5"/></g>
<g id="palm"><circle cx="22" cy="6" r="3"/></g></g>
<g transform="translate(430 255)"><g id="wheel"><circle r="15"/></g></g>
<defs><circle id="maskFace" r="12"/></defs>${people.join('')}
<g transform="translate(230 250)"><g id="fingers"><circle r="4"/></g>
<g id="key"><circle r="6"/></g><g id="hook"><circle r="2"/></g></g>
<g id="pair"><circle id="front" cx="100" cy="60" r="25"/><ellipse id="profile" cx="100" cy="60" rx="16" ry="25"/>
<g id="eye"><circle id="iris" cx="100" cy="60" r="6"/></g>
<rect id="brow" x="90" y="40" width="19" height="3"/><rect id="foot" x="90" y="200" width="20" height="6"/></g>
<g id="rigid"><circle id="still" cx="300" cy="50" r="10"/></g>
<rect id="sleeve" x="-5" y="80" width="80" height="10"/><rect id="inside" x="100" y="80" width="60" height="10"/>
<circle id="hand" cx="75" cy="85" r="6"/></svg>`;
try {
  const html = `<!doctype html><style>body{margin:0}#scene-root{width:600px;height:320px;position:relative}</style>
    <div id="scene-root">${svg}</div><script>window.__anim_cfg=${JSON.stringify(cfg)};
    ${runtime}
    ${audit}([],[],30,30).then(report=>{document.body.innerHTML='<pre>'+JSON.stringify(report)+'</pre>'})
    .catch(error=>document.body.innerHTML='<pre>'+JSON.stringify({error:String(error)})+'</pre>')</script>`;
  const proc=spawn(browser,['--headless','--disable-gpu','--no-first-run','--disable-background-networking',
    '--user-data-dir='+join(dir,'profile'),'--remote-debugging-pipe','about:blank'],
    {stdio:['ignore','ignore','ignore','pipe','pipe']});
  let report;
  try {
    let seq=0, data='';
    const pending=new Map();
    proc.stdio[4].setEncoding('utf8').on('data',chunk=>{
      data+=chunk;
      while(data.includes('\0')){
        const i=data.indexOf('\0'), msg=JSON.parse(data.slice(0,i));
        data=data.slice(i+1);
        pending.get(msg.id)?.(msg);
      }
    });
    function send(method,params={},sessionId){
      return new Promise((resolve,reject)=>{
        const id=++seq;
        const timeout=setTimeout(()=>reject(Error(method)),8000);
        pending.set(id,msg=>{
          clearTimeout(timeout);
          pending.delete(id);
          if(msg.error) reject(Error(msg.error.message));
          else resolve(msg.result);
        });
        proc.stdio[3].write(JSON.stringify({id,method,params,sessionId})+'\0');
      });
    }
    const {targetId}=await send('Target.createTarget',{url:'about:blank'});
    const {sessionId}=await send('Target.attachToTarget',{targetId,flatten:true});
    const {result,exceptionDetails}=await send('Runtime.evaluate',{
      expression:`document.open();document.write(${JSON.stringify(html)});document.close();
        new Promise(resolve=>{const poll=()=>{const el=document.querySelector('pre');
        if(el)resolve(JSON.parse(el.textContent));else setTimeout(poll,20)};poll()})`,
      awaitPromise:true,returnByValue:true},sessionId);
    assert(!exceptionDetails,JSON.stringify(exceptionDetails));
    report=result.value;
  } finally {
    if(proc.exitCode===null && !proc.signalCode) {const exit=once(proc,'exit');proc.kill();await exit;}
  }
  console.log(JSON.stringify(report));
  assert.deepEqual(report.actors[0].actions.map(a=>a.code),['OK','OK','OK','OK']);
  assert(report.actors[1].warnings.includes('RIGID_ACTION'));
  assert(report.actors[1].warnings.includes('PLAN_ART_MISMATCH'));
  assert.deepEqual(report.contacts.map(c=>c.code),['PROP_DRIFT','WITHIN_TOLERANCE','ORPHAN_HAND','NO_FRAMES','PROP_DRIFT','WITHIN_TOLERANCE','WITHIN_TOLERANCE','WITHIN_TOLERANCE']);
  assert.equal(report.contacts[0].first_loss,7);
  assert.equal(report.contacts[0].checked,23);
  for (const c of report.contacts.slice(-2)) {
    assert.equal(c.checked,30);
    assert(c.peak_px<0.01);
  }
  assert.equal(report.contacts[4].checked,30);
  assert.equal(report.contacts[4].over_limit,29);
  for (const r of report.actors.slice(2,7)) {
    assert(r.warnings.includes('CAST_CLONE'));
    assert.equal(r.duplicate_frames,30);
  }
  assert(!report.actors[7].warnings.includes('CAST_CLONE'));
} finally {
  rmSync(dir,{recursive:true,force:true,maxRetries:3});
}
