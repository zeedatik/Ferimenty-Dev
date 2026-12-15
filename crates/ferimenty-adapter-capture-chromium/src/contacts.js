// Se ejecuta en la página de previsualización. Los puntos son locales a cada nodo.
(async (probes, actors, frames, fps) => {
  if (!window.__anim || !(await window.__anim.ready)) throw Error("runtime ausente");
  const rig = window.__anim_cfg.rig || {};
  probes = [...(rig.contacts || []), ...probes];
  actors = [...(rig.actors || []), ...actors];
  for (const a of rig.arms || []) {
    probes.push({kind:"reach", source:a.hand,source_xy:a.grip?.xy || [0,0],target:a.goal,target_xy:a.goal_xy,interval:[0,1],max_px:1});
    probes.push({kind:"wrist", source:a.lower,source_xy:[a.lengths[1],0],target:a.hand,target_xy:[0,0],interval:[0,1],max_px:1});
  }
  const titles = [...document.querySelectorAll(".t span,.c span,.lb")];
  const art = document.querySelector("svg.art");
  function node(id) {
    if (!id) return null;
    const matches = art?.querySelectorAll("#" + CSS.escape(id));
    if (matches?.length !== 1 || !(matches[0] instanceof SVGGraphicsElement) ||
        matches[0].closest("defs,clipPath,mask,pattern,symbol")) return null;
    return matches[0];
  }
  const checks = probes.map(p => {
    const a = node(p.source), b = node(p.target);
    const report = {kind:p.kind || "contact",source:p.source, target:p.target, tolerance_px:p.max_px,
      checked:0, over_limit:0, longest_run:0, peak_px:0, first_loss:null};
    if (!a || !b) report.code = "UNRESOLVED_ANCHOR";
    const reference = node(p.relative_to?.part);
    if (p.relative_to && !reference) report.code = "UNRESOLVED_ANCHOR";
    return {p,a,b,reference,report,run:0};
  });
  // Para el mismo rostro referenciado con alias distintos sigue la cadena de <use>.
  function head(p) {
    if (p.head_asset) return p.head_asset;
    const face = node(p.face);
    if (!face) return null;
    const uses = face.matches("use") ? [face] : face.querySelectorAll("use");
    if (uses.length !== 1) return null;
    let ref = uses[0].getAttribute("href");
    for (let i=0; ref && i<8; i++) {
      const inner = art.querySelector("#"+CSS.escape(ref.substring(1)));
      if (!inner) break;
      const next = inner.matches("use") ? inner : inner.querySelector("use");
      if (!next || inner.querySelectorAll("use").length>1) break;
      ref = next.getAttribute("href");
    }
    return ref;
  }
  function visible(el) {
    for (let n=el; n && n!==document.body; n=n.parentElement) {
      const s=getComputedStyle(n);
      if (s.display==="none" || s.visibility==="hidden" || Number(s.opacity)<0.05) return false;
    }
    const b=el.getBoundingClientRect();
    return b.width>0 && b.height>0 && b.right>0 && b.bottom>0 && b.left<innerWidth && b.top<innerHeight;
  }
  const cast = actors.map(p => {
    const root = node(p.root), parts = p.parts.map(node);
    const report = {root:p.root, identity:p.identity, moved:[], warnings:[]};
    if (!root || parts.some(n => !n || n === root || !root.contains(n))) {
      report.warnings.push("PLAN_ART_MISMATCH");
    }
    const face=node(p.face);
    if (p.face && (!face || !root?.contains(face)) && !report.warnings.length)
      report.warnings.push("PLAN_ART_MISMATCH");
    const tests = (p.verify || []).map(spec => {
      const part = node(spec.part);
      const result = {part:spec.part,test:spec.test,checked:0,max_px:0};
      if (!part || part===root || !root?.contains(part)) {
        warn(report,"PLAN_ART_MISMATCH");
        result.code = "UNRESOLVED_ANCHOR";
      }
      return {spec,part,result};
    });
    if (tests.length) report.actions = tests.map(t => t.result);
    if (p.action) report.action = p.action;
    return {root,face,p,head:head(p),parts,report,tests,initial:[],valid:0};
  });
  function warn(r,code) {if (!r.warnings.includes(code)) r.warnings.push(code);}
  const within = (i,w) => i >= Math.min(frames-1,Math.ceil(w[0]*frames-1e-9))
    && i <= Math.floor(w[1]*frames+1e-9);
  function sample(test, inverse, i) {
    const {spec,part,result:r} = test;
    if (!within(i,spec.interval) || !part || r.code) return;
    const current = part.getScreenCTM();
    if (!current) return;
    const local = inverse.multiply(current);
    const box = part.getBBox();
    const points = [[box.x,box.y],[box.x+box.width,box.y+box.height],[box.x,box.y+box.height]]
      .map(([x,y]) => new DOMPoint(x,y).matrixTransform(local));
    if (!points.every(p => Number.isFinite(p.x) && Number.isFinite(p.y))) return;
    const shown = visible(part);
    test.wasVisible ??= shown;
    if (shown !== test.wasVisible) r.visibility_changed = true;
    if (!shown && spec.test !== "pose") return;
    test.start ??= points;
    r.checked++;
    // Reproyectar ambos extremos con la misma raíz elimina la cámara y el arrastre del cuerpo.
    const rootMatrix = inverse.inverse();
    for (const [j,p] of points.entries()) {
      const a = test.start[j].matrixTransform(rootMatrix), b = p.matrixTransform(rootMatrix);
      const d = Math.hypot(a.x-b.x,a.y-b.y);
      if (d > r.max_px) {r.max_px=d; r.peak_frame=i;}
    }
    const height = Math.hypot(local.c,local.d);
    test.open = Math.max(test.open || 0,height);
    if (height < test.open*0.22) r.closed_frame ??= i;
    if (r.closed_frame !== undefined && height > test.open*0.75) r.reopened = true;
  }
  if (checks.length || cast.length) for (let i = 0; i < frames; i++) {
    const active = checks.filter(({p,report}) => !report.code &&
      i >= Math.min(frames-1, Math.ceil(p.interval[0]*frames - 1e-9)) &&
      i <= Math.floor(p.interval[1]*frames + 1e-9));
    if (!active.length && !cast.length) continue;
    window.__setTime(Number((i/fps).toFixed(6)));
    const seen = new Map();
    for (const {p,root,face,head,report:r} of cast) {
      if (!root || !visible(face || root)) continue;
      if (!p.reflection && !p.intentional_repeat) {
        for (const key of ["id:"+p.identity,head && "head:"+head].filter(Boolean)) {
          const other=seen.get(key);
          if (other && other.root!==r.root) {
            for (const row of [r,other]) {
              warn(row,"CAST_CLONE");
              row.first_duplicate_frame ??= i;
              row.duplicate_with ??= (row===r ? other : r).root;
              if (row.last_duplicate_frame!==i) row.duplicate_frames=(row.duplicate_frames||0)+1;
              row.last_duplicate_frame=i;
            }
          } else seen.set(key,r);
        }
      }
      if (!face || r.collision) continue;
      const f=face.getBoundingClientRect();
      for (const el of titles) {
        if (!visible(el)) continue;
        const box=el.getBoundingClientRect();
        const overlap=[Math.max(f.left,box.left,0), Math.max(f.top,box.top,0),
          Math.min(f.right,box.right,innerWidth),Math.min(f.bottom,box.bottom,innerHeight)];
        if (overlap[2]>overlap[0] && overlap[3]>overlap[1]) {
          warn(r,"TEXT_COLLISION");
          r.collision={frame:i,seconds:i/fps,suggestion:f.top>innerHeight-f.bottom?"top":"bottom",box:overlap,element:el.closest("[id]")?.id};
          break;
        }
      }
    }
    // Elimina la cámara y la transformación de la raíz antes de comparar las articulaciones.
    for (const actor of cast) {
      const {root,parts,report:r,initial} = actor;
      if (r.warnings.includes("PLAN_ART_MISMATCH")) continue;
      const inverse = root.getScreenCTM()?.inverse();
      if (!inverse || !Number.isFinite(inverse.a)) continue;
      for (const test of actor.tests) sample(test,inverse,i);
      actor.valid++;
      parts.forEach((part,j) => {
        const matrix = part.getScreenCTM();
        if (!matrix || r.moved.includes(part.id)) return;
        const {a,b,c,d,e,f} = inverse.multiply(matrix);
        const values = [a,b,c,d,e,f];
        if (!values.every(Number.isFinite)) return;
        initial[j] ??= values;
        if (values.some((v,k) => Math.abs(v-initial[j][k]) > (k<4 ? 0.0001 : 0.01))) {
          r.moved.push(part.id);
        }
      });
    }
    for (const c of active) {
      const {p,a,b,report:r} = c;
      if ((p.occluded || []).some(w => within(i,w))) {
        r.occluded_frames=(r.occluded_frames||0)+1;
        c.run=0;
        continue;
      }
      const ma = a.getScreenCTM(), mb = b.getScreenCTM();
      if (!ma || !mb) { r.code = "UNRESOLVED_ANCHOR"; continue; }
      const x = new DOMPoint(...p.source_xy).matrixTransform(ma);
      const y = new DOMPoint(...p.target_xy).matrixTransform(mb);
      const d = Math.hypot(x.x-y.x,x.y-y.y);
      if (!Number.isFinite(d)) { r.code = "UNRESOLVED_ANCHOR"; continue; }
      if (p.edge_entry && p.kind==="wrist") {
        const box=a.getBoundingClientRect();
        const edge={left:box.left<=0 && box.right>0,right:box.right>=innerWidth && box.left<innerWidth,
          top:box.top<=0 && box.bottom>0,bottom:box.bottom>=innerHeight && box.top<innerHeight};
        if (edge[p.edge_entry]) r.edge_frames=(r.edge_frames||0)+1;
        else r.first_detached_frame ??= i;
      }
      const limit = c.reference ? c.reference.getBoundingClientRect().width*p.relative_to.fraction : p.max_px;
      if (c.reference && !(limit>0)) {r.code="UNRESOLVED_ANCHOR";continue;}
      r.checked++;
      if (d > r.peak_px) { r.peak_px = d; r.peak_frame = i; }
      if (d > limit + 1e-6) {
        r.loss ??= {seconds:i/fps,source:[x.x,x.y],target:[y.x,y.y],distance_px:d,tolerance_px:limit};
        r.first_loss ??= i;
        r.over_limit++;
        r.longest_run = Math.max(r.longest_run, ++c.run);
      } else c.run = 0;
    }
  }
  const reports = cast.map(({report:r,initial,parts,valid,tests}) => {
    const resolved = !r.warnings.includes("PLAN_ART_MISMATCH");
    for (const {result:t,spec} of tests) {
      const threshold = spec.min_px ?? 1;
      const pass = {move:t.max_px>=threshold,hold:t.max_px<=threshold,
        blink:t.reopened===true,pose:t.visibility_changed===true}[t.test];
      t.code ??= t.checked<2 ? "UNVERIFIED_MOTION" : pass ? "OK" : "PLAN_ART_MISMATCH";
      if (t.code!=="OK") warn(r,t.code);
    }
    if (resolved) {
      if (valid < 2 || initial.filter(Boolean).length !== parts.length) r.warnings.push("UNVERIFIED_MOTION");
      else if (!r.moved.length && !tests.some(t => t.spec.test==="pose" && t.result.code==="OK"))
        warn(r,"RIGID_ACTION");
    }
    return r;
  });
  const contacts = checks.map(({report:r}) => {
    r.code ??= !r.checked ? "NO_FRAMES" : r.longest_run > 2 ? "MISSED_CONTACT" :
      r.over_limit ? "BRIEF_GAP" : "WITHIN_TOLERANCE";
    if (r.over_limit) r.loss_seconds=r.over_limit/fps;
    if (r.first_detached_frame!==undefined) r.code="ORPHAN_HAND";
    if (r.longest_run > 2) {
      r.code = ({grip:"PROP_DRIFT",support:"PROP_DRIFT",wrist:"ORPHAN_HAND",reach:"OUT_OF_REACH"})[r.kind] || r.code;
    }
    return r;
  });
  return {actors:reports, contacts, text_scope:"scene_dom_only"};
})
