/* Ferimenty motion runtime v10 (contrato v15 + pistas de movimiento de la IA). Todo lo visible es función pura del tiempo t en
   segundos. Sin Date.now, Math.random, temporizadores, requestAnimationFrame como reloj ni red.
   Sin capas promovidas al compositor (will-change): el fotograma debe salir idéntico siempre.
   Configuración: window.__anim_cfg = {duration, entrance, emphasis, hero_selector, camera, focus, tracks}. */
(function () {
  var cfg = window.__anim_cfg || {};
  var DUR = cfg.duration > 0 ? cfg.duration : 4;
  var E = {
    lin: function (x) { return x; },
    out3: function (x) { return 1 - Math.pow(1 - x, 3); },
    out5: function (x) { return 1 - Math.pow(1 - x, 5); },
    io2: function (x) { return x < 0.5 ? 2 * x * x : 1 - Math.pow(-2 * x + 2, 2) / 2; },
    back: function (x) { var c1 = 1.4, c3 = c1 + 1; return 1 + c3 * Math.pow(x - 1, 3) + c1 * Math.pow(x - 1, 2); },
    spring: function (x) { return x <= 0 ? 0 : x >= 1 ? 1 : 1 - Math.exp(-6 * x) * Math.cos(11 * x); }
  };
  var EASE_BY_NAME = { linear: E.lin, out: E.out3, in_out: E.io2, back: E.back, spring: E.spring };
  function cl(x) { return x < 0 ? 0 : x > 1 ? 1 : x; }
  function seg(t, a, d, ease) { return (ease || E.out3)(cl((t - a) / d)); }
  var NS = 'http://www.w3.org/2000/svg';
  var root = document.querySelector('[id$="-root"]');
  var cam = document.createElement('div');
  cam.style.cssText = 'position:absolute;left:0;top:0;width:100%;height:100%';
  var vig = root.querySelector('.vig');
  [].slice.call(root.children).forEach(function (c) { if (c !== vig) cam.appendChild(c); });
  root.insertBefore(cam, vig ? vig.nextSibling : root.firstChild);
  var art = cam.querySelector('svg.art');
  function isShadow(n) { return n && n.tagName === 'use' && /-sh$/.test(n.getAttribute('href') || ''); }
  function wrap(g, withShadow) {
    var w = document.createElementNS(NS, 'g');
    var prev = g.previousElementSibling;
    g.parentNode.insertBefore(w, g);
    if (withShadow && isShadow(prev)) w.appendChild(prev);
    w.appendChild(g);
    var b = w.getBBox();
    w.__c = [b.x + b.width / 2, b.y + b.height / 2];
    w.__g = g;
    return w;
  }
  var actors = [];
  if (art) {
    [].slice.call(art.children).forEach(function (n) {
      if (n.querySelector('[data-performer]')) return;
      if (n.tagName === 'g' && /^k-/.test(n.getAttribute('class') || '')) actors.push(wrap(n, true));
      else if (n.tagName === 'g' && n.hasAttribute('data-box')) actors.push(wrap(n, false));
      else if (n.tagName === 'use' && /-p-[^-].*$/.test(n.getAttribute('href') || '') && !isShadow(n)) actors.push(wrap(n, false));
    });
  }
  var hero = null;
  var sel = cfg.hero_selector;
  if (sel && art) {
    var el = null;
    try { el = art.querySelector(sel); } catch (e) { el = null; }
    if (el) actors.forEach(function (w) { if (!hero && w.__g.contains(el)) hero = w; });
  }
  // Pistas de movimiento de la IA: cada pieza con `id` se envuelve en un <g> que recibe su transformación.
  var DRAWABLE = 'path,line,polyline,polygon,circle,ellipse,rect';
  var tracks = (cfg.tracks || []).map(function (tr) {
    var el = null;
    try { el = art ? art.querySelector('#' + CSS.escape(tr.target)) : null; } catch (e) { el = null; }
    if (!el || !tr.keys || tr.keys.length < 2) return null;
    var w = document.createElementNS(NS, 'g');
    el.parentNode.insertBefore(w, el);
    w.appendChild(el);
    var b = w.getBBox(), pv = tr.pivot || [0.5, 0.5];
    var shapes = [];
    if (tr.keys.some(function (k) { return k.d !== undefined && k.d !== null; })) {
      [].slice.call(w.querySelectorAll(DRAWABLE)).forEach(function (n) {
        if (n.getTotalLength) { try { shapes.push([n, n.getTotalLength()]); } catch (e) { /* sin longitud */ } }
      });
    }
    return { w: w, tr: tr, cx: b.x + b.width * pv[0], cy: b.y + b.height * pv[1], shapes: shapes, ease: EASE_BY_NAME[tr.ease] || E.out3 };
  }).filter(Boolean);
  function lerp(a, b, k) { return a + (b - a) * k; }
  function dOf(k) { return k.d === undefined || k.d === null ? 1 : k.d; }
  function applyTrack(T, t) {
    var tr = T.tr, keys = tr.keys, rep = tr.repeat > 0 ? tr.repeat : 1;
    var u = cl(t / DUR) * rep, cyc = Math.floor(u), ph = u - cyc;
    if (cyc >= rep) { cyc = rep - 1; ph = 1; }
    if (tr.yoyo && cyc % 2 === 1) ph = 1 - ph;
    var a = keys[0], b = keys[keys.length - 1], k = 0;
    if (ph <= a.t) { b = a; }
    else if (ph >= b.t) { a = b; }
    else {
      for (var i = 0; i < keys.length - 1; i++) {
        if (ph >= keys[i].t && ph <= keys[i + 1].t) { a = keys[i]; b = keys[i + 1]; break; }
      }
      k = T.ease(cl((ph - a.t) / Math.max(1e-6, b.t - a.t)));
    }
    var x = lerp(a.x || 0, b.x || 0, k), y = lerp(a.y || 0, b.y || 0, k), r = lerp(a.r || 0, b.r || 0, k);
    var sc = lerp(a.s === undefined ? 1 : a.s, b.s === undefined ? 1 : b.s, k);
    var o = lerp(a.o === undefined ? 1 : a.o, b.o === undefined ? 1 : b.o, k);
    T.w.setAttribute('transform', 'translate(' + x.toFixed(2) + ' ' + y.toFixed(2) + ') translate(' + T.cx + ' ' + T.cy + ') rotate(' + r.toFixed(3) + ') scale(' + sc.toFixed(4) + ') translate(' + (-T.cx) + ' ' + (-T.cy) + ')');
    T.w.style.opacity = o.toFixed(4);
    if (T.shapes.length) {
      var d = lerp(dOf(a), dOf(b), k);
      T.shapes.forEach(function (p) { p[0].style.strokeDasharray = p[1]; p[0].style.strokeDashoffset = (p[1] * (1 - d)).toFixed(2); });
    }
  }
  var title = cam.querySelector('.t'), chip = cam.querySelector('.c');
  var lines = title ? [].slice.call(title.querySelectorAll(':scope > span')) : [];
  var labels = [].slice.call(cam.querySelectorAll('.lb'));
  function put(w, s, dy, o) {
    var c = w.__c;
    w.setAttribute('transform', 'translate(' + c[0] + ' ' + (c[1] + dy) + ') scale(' + s + ') translate(' + (-c[0]) + ' ' + (-c[1]) + ')');
    w.style.opacity = o;
  }
  var AMT = [0.04, 0.07, 0.10];
  function camera(t) {
    var c = cfg.camera || { move: 'none', amount: 1 };
    var a = AMT[Math.max(0, Math.min(2, (c.amount || 1) - 1))];
    var q = E.io2(cl(t / DUR));
    var s = 1, x = 0, y = 0, W = root.clientWidth, H = root.clientHeight;
    var f = cfg.focus || [0.5, 0.5];
    switch (c.move) {
      case 'push-in': s = 1 + a * q; break;
      case 'pull-out': s = 1 + a * (1 - q); break;
      case 'pan-left': s = 1.06; x = W * a * 0.75 * (0.5 - q); break;
      case 'pan-right': s = 1.06; x = W * a * 0.75 * (q - 0.5); break;
      case 'drift-up': s = 1.05; y = H * a * 0.6 * (0.5 - q); break;
      case 'drift-down': s = 1.05; y = H * a * 0.6 * (q - 0.5); break;
      case 'shake-soft': s = 1.04; x = W * a * 0.03 * Math.sin(t * 27); y = H * a * 0.03 * Math.cos(t * 39); break;
    }
    cam.style.transformOrigin = (f[0] * 100) + '% ' + (f[1] * 100) + '%';
    cam.style.transform = 'translate(' + x.toFixed(3) + 'px,' + y.toFixed(3) + 'px) scale(' + s.toFixed(5) + ')';
  }
  var ent = cfg.entrance || 'rise', emph = cfg.emphasis || 'pop';
  // Cada control tiene su propio grupo para conservar la transformación del dibujo.
  var rig = cfg.rig || {};
  function piece(id) { return art && art.querySelector('#' + CSS.escape(id)); }
  function control(id) {
    var el = piece(id);
    if (!el) throw Error('Pieza ausente: ' + id);
    var w = document.createElementNS(NS, 'g');
    el.parentNode.insertBefore(w, el);
    w.appendChild(el);
    return w;
  }
  var layers = rig.parallax ? rig.parallax.layers.map(function (p) {
    var w = control(p.target);
    if (p.mask) w.setAttribute('mask','url(#'+p.mask+')');
    return {w:w, depth:p.depth};
  }) : [];
  var poses = (rig.poses || []).map(function (p) {
    return {keys:p.keys,views:p.views.map(function (id) {return {id:id,w:control(id)};})};
  });
  var landmarks = (rig.landmarks || []).map(function (p) {
    return {w:control(p.target),p:p};
  });
  var eyes = (rig.eyes || []).map(function (p) {
    var eye = control(p.eye), pupil = control(p.pupil);
    if (!eye.contains(pupil)) throw Error('La pupila debe estar dentro de ' + p.eye);
    var b = eye.getBBox();
    var lid = document.createElementNS(NS,'path');
    var cy = b.y + b.height/2;
    lid.setAttribute('d','M'+b.x+' '+cy+' q'+(b.width/2)+' '+(b.height*0.28)+' '+b.width+' 0');
    lid.setAttribute('fill','none');
    lid.setAttribute('stroke','#32202a');
    lid.setAttribute('stroke-width',Math.max(0.6,b.height/14));
    lid.setAttribute('stroke-linecap','round');
    eye.parentNode.insertBefore(lid,eye.nextSibling);
    return {eye:eye, pupil:pupil, cy:cy, lid:lid, spec:p};
  });
  var arms = (rig.arms || []).map(function (a) {
    var group = piece(a.upper).parentNode, goal = piece(a.goal);
    var segments = [a.upper,a.lower,a.hand].map(piece);
    if (segments.some(function (n) {return n.parentNode !== group || n.contains(goal);}))
      throw Error('Los segmentos del brazo deben ser hermanos y el objetivo independiente');
    return {p:a, group:group, goal:goal, w:segments.map(function (n) {return control(n.id);})};
  });
  function translate(x,y) {return 'translate(' + x + ' ' + y + ')';}
  function driveRig(t) {
    var q = cl(t/DUR);
    layers.forEach(function (l) {
      var k = E.io2(q)*l.depth, v = rig.parallax.shift;
      l.w.setAttribute('transform',translate(v[0]*k,v[1]*k));
    });
    poses.forEach(function (pose) {
      var active = pose.keys[0].view;
      pose.keys.forEach(function (k) { if (k.t<=q) active=k.view; });
      pose.views.forEach(function (v) { v.w.style.opacity = v.id===active ? 1 : 0; });
    });
    landmarks.forEach(function (mark) {
      var p=mark.p, keys=p.keys, i=1, xy=p.pivot;
      while (i<keys.length-1 && keys[i].t<q) i++;
      var a=keys[i-1], b=keys[i], k=seg(q,a.t,b.t-a.t,E.io2);
      var x=lerp(a.offset[0],b.offset[0],k), y=lerp(a.offset[1],b.offset[1],k);
      var sx=lerp(a.scale[0],b.scale[0],k), sy=lerp(a.scale[1],b.scale[1],k);
      mark.w.setAttribute('transform',translate(xy[0]+x,xy[1]+y)+' scale('+sx+' '+sy+') '+translate(-xy[0],-xy[1]));
    });
    eyes.forEach(function (e) {
      var open = 1, keys = e.spec.gaze, i = 1;
      e.spec.blink.forEach(function (b) {
        var phase = cl((q-b[0])/(b[1]-b[0]));
        open = Math.min(open, 1 - 0.985*Math.pow(Math.sin(Math.PI*phase), 2));
      });
      while (i < keys.length-1 && keys[i].t < q) i++;
      var a = keys[i-1], b = keys[i], k = seg(q,a.t,b.t-a.t,E.io2);
      e.pupil.setAttribute('transform',translate(lerp(a.offset[0],b.offset[0],k),lerp(a.offset[1],b.offset[1],k)));
      e.lid.style.opacity = cl((0.42-open)/0.36);
      e.eye.setAttribute('transform',translate(0,e.cy)+' scale(1 '+open+') '+translate(0,-e.cy));
    });
    // Dos segmentos de longitud fija. Un objetivo imposible deja una distancia medible.
    arms.forEach(function (arm) {
      var a = arm.p, p = a.shoulder, l = a.lengths[0], r = a.lengths[1];
      var m = arm.group.getCTM().inverse().multiply(arm.goal.getCTM());
      var target = new DOMPoint(a.goal_xy[0],a.goal_xy[1]).matrixTransform(m);
      // La meta coincide con la yema, el aro o la palma. Descontar el vector
      // muñeca-contacto antes de resolver el codo mantiene las longitudes.
      var handAngle;
      if (a.grip) {
        var tip = a.grip.xy;
        handAngle = a.grip.angle*Math.PI/180 + (a.grip.follow_rotation ? Math.atan2(m.b,m.a) : 0);
        var co = Math.cos(handAngle), si = Math.sin(handAngle);
        target.x -= tip[0]*co - tip[1]*si;
        target.y -= tip[0]*si + tip[1]*co;
      }
      var x = +(target.x-p[0]).toFixed(4), y = +(target.y-p[1]).toFixed(4), d = Math.hypot(x,y);
      if (!Number.isFinite(d)) {arm.w.forEach(function(w){w.removeAttribute('transform');});return;}
      var angle = Math.atan2(y,x), h = Math.max(1e-6,Math.abs(l-r),Math.min(l+r,d));
      var cos = (h*h+l*l-r*r)/(2*h*l);
      var u = angle + a.bend*Math.acos(Math.max(-1,Math.min(1,cos)));
      var ex = p[0]+l*Math.cos(u), ey = p[1]+l*Math.sin(u);
      var v = Math.atan2(p[1]+h*Math.sin(angle)-ey,p[0]+h*Math.cos(angle)-ex);
      function place(w,x,y,radians) {
        w.setAttribute('transform',translate(x,y)+' rotate('+(radians*180/Math.PI)+')');
      }
      place(arm.w[0],p[0],p[1],u);
      place(arm.w[1],ex,ey,v);
      place(arm.w[2],ex+r*Math.cos(v),ey+r*Math.sin(v),a.grip ? handAngle : v);
    });
  }
  // El reparto local se mueve en unidades del dibujo, dentro de la escala del plano.
  // Guardar la geometría inicial una vez permite buscar cualquier fotograma sin acumular cambios.
  function part(group, name) { return group.querySelector('[data-part="'+name+'"]'); }
  function transform(node, value) { if (node) node.setAttribute('transform', value); }
  function bone(group) {
    var wrist=group.nextElementSibling;
    if(wrist && wrist.dataset.part==='tool') wrist=wrist.nextElementSibling;
    return {points:group.dataset.bones.split(' ').map(Number), paths:group.children,
      wrist:group.dataset.joint==='elbow' ? wrist : null};
  }
  function bend(b, shoulderY, ex, ey, x, y, angle) {
    var p=b.points;
    var d='M'+p[0]+' '+shoulderY+'L'+ex+' '+ey+'L'+x+' '+y;
    for (var i=0;i<3;i++) b.paths[i].setAttribute('d',d);
    if (b.wrist) transform(b.wrist,translate(x,y)+' rotate('+angle+')');
    else transform(b.paths[3],translate(x-p[4],y-p[5]));
  }
  function viewRig(node) {
    var rot=node.querySelector('[data-rotation]');
    if(!rot)return null;
    return {mode:rot.dataset.rotation,sign:Number(rot.dataset.direction),front:node.querySelector('[data-forward]'),
      views:Array.from(rot.children,function(group){
        return {group:group,rear:group.dataset.view==='back',
          head:group.querySelector('[data-angle-head]'),body:group.querySelector('[data-angle-torso]'),
          eye:group.querySelector('[data-angle-eye]'),mouth:group.querySelector('[data-angle-mouth]'),
          legs:group.querySelectorAll('[data-limb="leg"]'),arms:Array.from(group.querySelectorAll('[data-joint="elbow"]'),bone)};
      })};
  }
  function orient(a,q,walk,stride,rise,tilt,open,sound){
    var r=a.orientation;
    if(!r)return;
    var yaw=r.mode==='back'?2:r.mode==='side'?1:r.mode==='turn'?seg(q,.14,.58,E.io2):2*seg(q,.08,.8,E.io2);
    var side=yaw>=.5 && yaw<1.5, rear=yaw>=1.5;
    r.front.setAttribute('display',yaw<.5?'inline':'none');
    var turn=Math.sin(Math.PI*yaw);
    transform(r.front,'scale('+(1-.24*Math.abs(turn))+' 1)');
    if(yaw<.5){
      var glance=translate(r.sign*turn*4,0);
      transform(a.head,glance+' '+a.head.getAttribute('transform'));
      if(a.accessory)transform(a.accessory,glance+' '+a.accessory.getAttribute('transform'));
    }
    r.views.forEach(function(v){
      var active=v.rear?rear:side;
      v.group.setAttribute('display',active?'inline':'none');
      if(!active)return;
      var shift=v.rear?0:3*Math.cos(yaw*Math.PI/2);
      transform(v.head,translate(shift,rise)+' rotate('+tilt+' 0 16)');
      transform(v.body,translate(0,68)+' scale('+(1+Math.abs(turn)*(rear?-.18:.21))+' '+(1-rise/50)+') '+translate(0,-68));
      transform(v.eye,translate(0,-1)+' scale(1 '+open+') '+translate(0,1));
      if(v.mouth){
        var smile=a.emotion==='smile'?3:(a.emotion==='sad'||a.emotion==='fear')?-2:0;
        var gap=sound?(sound.shape===0?0:sound.level*5):a.emotion==='surprise'?4:a.emotion==='fear'?2:0;
        v.mouth.setAttribute('d','M10 9Q13 '+(9+smile-gap)+' 16 9Q13 '+(9+smile+gap)+' 10 9Z');
        v.mouth.setAttribute('fill',gap>.2?'#602e39':'none');
      }
      for(var i=0;i<2;i++){
        var d=i?1:-1, cycle=walk+i*Math.PI;
        var swing=stride ? Math.cos(cycle) : 0;
        var lift=stride ? Math.max(0,Math.sin(cycle))*(a.action==='corre'?14:8) : 0;
        var hip=d*(rear?11:4), ankle=d*(rear?12:5)-swing*(rear?2:17);
        var y=a.stage[2]-5-lift, knee=(hip+ankle)*.5+lift*.75;
        var path='M'+hip+' 63L'+knee+' '+((63+y)/2-lift*.2)+'L'+ankle+' '+y;
        var leg=v.legs[i].children;
        leg[0].setAttribute('d',path); leg[1].setAttribute('d',path);
        leg[2].setAttribute('d','M'+ankle+' '+y+'h'+(rear?d*6:9));
        var arm=v.arms[i], x=arm.points[4]+swing*(rear?4:18)+turn*d*4;
        bend(arm,30+rise,arm.points[2]+swing*7,48+rise,x,68+rise-6*Math.abs(swing),swing*18);
      }
    });
  }
  var atmosphere=art && art.querySelector('[data-ambient-size]');
  var field=atmosphere && atmosphere.dataset.ambientSize.split(' ').map(Number);
  var weather=atmosphere ? Array.from(atmosphere.querySelectorAll('[data-weather]'),function(el,i){
    return {el:el,kind:el.dataset.weather,p:i*2.39996,drift:(el.dataset.drift||'').split(' ').map(Number)};
  }) : [];
  function animateWeather(t) {
    weather.forEach(function(w){
      var p=w.p, el=w.el, wave=Math.sin(t*1.8+p), breeze=Math.sin(t*1.35);
      var x=w.drift[0],y=w.drift[1],k=w.drift[2];
      switch(w.kind){
        case 'plant':
          transform(el,'skewX('+(5*breeze+3*wave)+')'); break;
        case 'rain':
          var fall=t*92*k, span=field[1]+8;
          transform(el,translate((x+field[0]-(fall*.25)%field[0])%field[0],(y+fall)%span-5)+' scale('+k+')'); break;
        case 'leaf':
          transform(el,translate((x+t*16*k)%(field[0]+6)-3,y+5*wave+3*breeze)+' rotate('+(p*90+t*77)+') scale('+k+' '+(.65+.36*wave)+')'); break;
        case 'ripple':
          transform(el,translate(3*wave,Math.cos(p+t*1.6))+' scale('+(1+.35*breeze)+' 1)');
          el.setAttribute('opacity',.37+.28*Math.sin(t*2+p)); break;
        case 'smoke':
          var u=(t*.21+p/(2*Math.PI))%1;
          transform(el,translate(u*(10+3*wave),-u*38)+' scale('+(.28+u*1.42)+')');
          el.setAttribute('opacity',.48*Math.sin(Math.PI*u)); break;
      }
    });
  }
  var performers = art ? Array.from(art.querySelectorAll('g[class^="k-"] > g[data-performer]'),function (node) {
    var i=Number(node.dataset.performer);
    var hug=art.querySelector('[data-contact="embrace"][data-owner="'+i+'"]');
    var shade=art.querySelector('[data-shadow="'+i+'"],[data-light="contact"][data-owner="'+i+'"]');
    var mouth=part(node,'mouth'), figure=node.querySelector('[data-character-art]');
    var rear=part(node,'rear');
    if(rear && hug) rear.removeAttribute('display');
    return {node:node,i:i,stage:node.dataset.stage.split(' ').map(Number),mirror:figure.parentElement.hasAttribute("transform") && figure.parentElement!==node,orientation:viewRig(node),
      rotation:figure.getAttribute('transform'),angle:figure.transform.baseVal.getItem(0).angle,
      emotion:node.dataset.emotion,leaf:part(node.parentElement,'leaf'),tool:part(node,'tool'),nail:part(node.parentElement,'nail'),
      action:node.dataset.action,unit:Number(node.dataset.unit),
      head:part(node,'head'),accessory:part(node,'accessory'),torso:part(node,'torso'),
      eyes:part(node,'eyes'),brows:part(node,'brows'),mouth:mouth,rest:mouth.getAttribute('d'),
      legs:Array.from(figure.querySelectorAll('[data-joint="knee"]'),bone),
      arms:Array.from(figure.querySelectorAll('[data-joint="elbow"]'),bone),
      shade:shade && wrap(shade,false),hug:hug && wrap(hug,false),
      reach:hug && bone(hug.querySelector('[data-joint="elbow"]'))};
  }) : [];
  // Las proyecciones reutilizan la geometría animada. El apoyo se expresa en
  // coordenadas del lienzo, incluso si el personaje se agacha o sube peldaños.
  function lighting(a) {
    if(!a.shade) return;
    var source=a.shade.__g, ground=source.parentNode;
    var id=art.id+'-light-actor-'+a.i;
    a.node.id=id;
    function layer(tag,attributes,parent) {
      var el=document.createElementNS(NS,tag);
      Object.keys(attributes).forEach(function(k){el.setAttribute(k,attributes[k]);});
      if(parent) parent.appendChild(el);
      else ground.parentNode.insertBefore(el,ground);
      return el;
    }
    var object=(a.action==='pickup'||a.action==='offer') && part(art,'held');
    if(object)object.id=id+'-prop';
    function projection(kind,parent) {
      var plane=layer('g',{'data-projection':kind},parent);
      layer('use',{href:'#'+id,transform:translate(a.stage[0],a.stage[1])+' scale('+a.unit+')'},plane);
      if(object) layer('use',{href:'#'+object.id,'data-projected-object':kind},plane);
      return plane;
    }
    var shadow=projection('shadow');
    shadow.setAttribute('filter','brightness(0)');
    var smooth=source.dataset.floor==='smooth';
    var reflection,mask;
    if(smooth && a.action!=='stairs') {
      var fade=layer('linearGradient',{id:id+'-fade',x1:0,x2:0,y1:0,y2:1});
      layer('stop',{offset:0,'stop-color':'white'},fade);
      layer('stop',{offset:1,'stop-color':'black'},fade);
      mask=layer('mask',{id:id+'-mask',maskUnits:'userSpaceOnUse',x:0,width:art.viewBox.baseVal.width});
      layer('rect',{width:art.viewBox.baseVal.width,fill:'url(#'+id+'-fade)'},mask);
      var group=layer('g',{mask:'url(#'+id+'-mask)'});
      reflection=projection('reflection',group);
    }
    var rim=layer('linearGradient',{id:id+'-rim'});
    layer('stop',{offset:0,'stop-color':'#fff3c2','stop-opacity':.94},rim);
    layer('stop',{offset:.54,'stop-color':'#ffd598','stop-opacity':0},rim);
    layer('stop',{offset:1,'stop-color':'#312f5c','stop-opacity':.55},rim);
    var lit=[a.head,a.torso];
    if(a.orientation)a.orientation.views.forEach(function(v){
      lit.push(v.body);
      if(!v.rear)lit.push(v.head);
    });
    var surfaces=lit.map(function(g){
      return layer('path',{d:g.firstElementChild.getAttribute('d'),fill:'url(#'+id+'-rim)','pointer-events':'none','data-light':'rim'},g);
    });
    a.light={shadow:shadow,reflection:reflection,mask:mask,rim:rim,surfaces:surfaces,
      sign:Number(source.dataset.direction || 1),power:Number(source.dataset.power || .56)};
  }
  performers.forEach(lighting);
  function illuminate(a,x,y,scale,door) {
    var l=a.light;
    if(!l)return;
    var unit=a.unit, width=art.viewBox.baseVal.width;
    var lateral=cl(x/width), depth=cl(y/art.viewBox.baseVal.height);
    var beam=Math.exp(-Math.pow((lateral-.42*depth-.21)/.19,2));
    var power=cl(l.power*(.56+.62*beam)+.44*door);
    var slope=l.sign*(.26+.42*lateral)-.81*door;
    var base=translate(0,y), local=translate(0,-y);
    transform(l.shadow,base+' matrix(1 0 '+(-slope)+' -.19 0 0) '+local);
    l.shadow.setAttribute('opacity',.085+.17*power);
    if(l.reflection) {
      var h=unit*scale*47;
      [l.mask,l.mask.firstElementChild].forEach(function(el){
        el.setAttribute('y',y); el.setAttribute('height',h);
      });
      transform(l.reflection,base+' scale(1 -.52) '+local);
      l.reflection.setAttribute('opacity',.11+.14*power);
    }
    l.rim.setAttribute('gradientTransform','rotate('+180*seg(-slope,-.23,.46,E.io2)+' .5 .5)');
    l.surfaces.forEach(function(el){el.setAttribute('opacity',.08+.35*power);});
  }
  var held=art && part(art,'held');
  var passing=performers.some(function(a){return a.action==='receive';});
  var talking=performers.some(function(a){return a.action==='speak';});
  var voice=cfg.voice, turn=voice ? voice.turn : .5;
  function speechAt(t) {
    var f=Math.max(0,t*voice.hz), i=Math.floor(f), c=voice.curve;
    var now=c[i] || [0,1], next=c[i+1] || [0,1];
    return {level:lerp(now[0],next[0],f-i)/100,shape:now[1]};
  }
  function expression(a,q,t,open,sound,speaker,focus) {
    var emotion=a.emotion, smile=emotion==='smile', sad=emotion==='sad';
    var fear=emotion==='fear', surprise=emotion==='surprise';
    var amount=seg(q,.04,surprise||fear ? .16:.38,E.io2)*(1-.36*seg(q,.76,.24,E.io2));
    var energy=sound && speaker ? sound.level : 0;
    var gaze=focus ? 1.7 : talking || a.hug || a.action==='gaze' || a.action==='offer' || a.action==='receive' || a.action==='listen' ? 0 :
      fear ? 1.9*Math.sin(8*t) : 1.45*(seg(q,.15,.11,E.io2)-2*seg(q,.58,.12,E.io2));
    var down=focus ? 1.35 : sad ? amount*1.3 : 0;
    var wide=1+amount*(surprise ? .52:fear ? .33:smile?-.19:sad?-.12:0);
    transform(a.eyes,translate(gaze,down-1)+' scale(1 '+open*wide+') '+translate(0,1));
    var brow=amount*(surprise?-3:fear?-2:smile?-1:sad?1:0);
    transform(a.brows,translate(0,brow+(voice ? energy*voice.brow : 0)));
    var shape=sound ? sound.shape : 1;
    var level=shape===0 ? 0 : energy;
    if(!sound && talking && speaker) level=.5+.4*Math.sin(17*t);
    var curve=amount*(smile?5:sad?-4:fear?-2:0);
    var gap=Math.max(level*(shape===3?9:6),amount*(surprise?7:fear?3:0)*(speaker && sound?0:1));
    var width=lerp(5,smile?7:surprise?3:5,amount);
    if(level>.04 && shape===2) width=3;
    var y=10-curve*.36;
    var d='M-'+width+' '+y+'Q0 '+(y+curve-gap*.65)+' '+width+' '+y+'Q0 '+(y+curve+gap)+' -'+width+' '+y+'Z';
    if(emotion==='rest' && !sound && !talking) d=a.rest;
    a.mouth.setAttribute('d',d);
    a.mouth.setAttribute('fill',gap>.4?'#602e39':'none');
  }
  var obstacles=art ? Array.from(art.querySelectorAll('[data-obstacle]'),function(el){
    return el.dataset.obstacle.split(' ').map(Number);
  }) : [];
  var forestTrail=art && art.querySelector('use[href$="-bg-bosque"]') && !obstacles.length;
  // Coordenadas del lienzo. Los desvíos se calculan respecto al plano de apoyo.
  function route(a,q) {
    var unit=a.unit, cx=a.stage[0], ground=a.stage[1]+a.stage[2]*unit;
    var width=art.viewBox.baseVal.width, edge=unit*54+width*.035;
    var entering=a.action==='entrando', from=entering ? -unit*52 : Math.min(cx,edge);
    var to=entering ? cx : Math.max(cx,width-edge);
    var u=seg(q,0,entering ? .85 : 1,E.io2), x=lerp(from,to,u);
    // Sin nada que rodear, los pies no dejan la línea de suelo.
    var depth=entering ? 1-u : 0;
    obstacles.forEach(function(o){
      var delta=ground-(o[1]+o[3]);
      if(delta>unit*44 || delta < -unit*55) return;
      var near=cl((o[2]+unit*55-Math.abs(x-o[0]))/(unit*30));
      depth=Math.max(depth,E.io2(near)*cl((delta/unit+22)/42));
    });
    var scale=1-.23*depth, dy=-42*unit*depth;
    if(a.orientation && a.orientation.sign<0) x=width-x;
    if(forestTrail && !entering && (!a.orientation || a.orientation.mode==='back')) {
      if(a.orientation) u=1-u;
      // Eje del sendero de bg-bosque (nature.svg, 240 x 360).
      var v=1-u, height=art.viewBox.baseVal.height;
      x=width*(121*v*v*v+3*55*v*v*u+3*125*v*u*u+137*u*u*u)/240;
      dy=height*lerp(229,328,u)/360-ground;
      scale=lerp(.52,1.10,u);
    }
    if(a.orientation && a.orientation.mode==='back' && !forestTrail){
      x=cx;
      scale=1-.43*u;
      dy=-unit*43*u;
    }
    var offset=(x-cx)/unit;
    transform(a.node,translate(offset,dy/unit+a.stage[2]*(1-scale))+' scale('+scale+')');
    transform(a.shade,translate(x,ground+dy)+' scale('+scale+') '+translate(-cx,-ground));
    illuminate(a,x,ground+dy,scale,0);
    return u;
  }
  function driveCast(t) {
    var local=t, cut=cfg.cut;
    if(cut) t+=cut.offset;
    var q=cut ? (cut.hold ? 1 : cl(t/cut.span)) : cl(t/DUR), pi=Math.PI;
    animateWeather(t);
    var approach=seg(q,.05,.48,E.io2), hug=seg(q,.28,.34,E.io2);
    var give=seg(q,.08,.35,E.io2), take=seg(q,.57,.35,E.io2);
    var transfer=17*(give+take-1), lift=3*Math.sin(pi*(give+take));
    performers.forEach(function(a){
      var side=a.i===0?1:-1, action=a.action;
      var phase=t*2.7+a.i*1.1, breath=Math.sin(phase);
      var speaker=talking ? (a.i===0 ? q<turn : q>=turn) : performers.length===1 && action!=='offer';
      var sound=voice && (talking || speaker) ? speechAt(local) : null;
      var accent=sound && speaker ? sound.level*voice.intensity : 0;
      var door=action==='door', pickup=action==='pickup', stairs=action==='stairs';
      var sit=action==='sit', hammer=action==='hammer';
      var reach=seg(q,.08,.32,E.io2), stand=seg(q,.46,.42,E.io2);
      var settle=sit ? seg(q,.1,.62,E.io2) : pickup ? reach-stand : 0;
      var swingDoor=door ? seg(q,.28,.55,E.io2) : 0;
      var step=stairs ? 3*cl((q-.06)/.88) : 0;
      var level=Math.floor(step), frac=step-level, climb=level+E.io2(frac);
      var dy=(sit?22:38)*settle-14*climb;
      if(door) transform(a.leaf,translate(98,0)+' scale('+(1-.68*swingDoor)+' 1) '+translate(-98,0));
      var stride=action==='corre'||action==='marcha'||action==='entrando';
      var walk=2*pi*(action==='corre'?2.1:1.25)*t;
      var moving=stride && performers.length===1;
      if(moving) {
        var progress=route(a,q);
        walk=2*pi*Math.max(1,Math.round((cut ? cut.span : DUR)*(action==='corre'?2.1:1.25)))*progress;
      }
      var travel=18;
      var dx=a.hug ? -side*travel*(1-approach) : 38*climb+27*swingDoor;
      var bounce=a.hug ? -2*Math.pow(Math.sin(2*pi*approach),2) : stride ? -2.6*Math.abs(Math.sin(walk)) : 0;
      var rise=breath*.85+bounce;
      if(!moving) {
        transform(a.node,translate(dx,dy));
        transform(a.shade,translate(dx*a.unit,-14*climb*a.unit));
        illuminate(a,a.stage[0]+dx*a.unit,a.stage[1]+(a.stage[2]-14*climb)*a.unit,1,swingDoor);
      }
      transform(a.torso,translate(0,68)+' scale(1 '+(1-rise/50)+') '+translate(0,-68));
      var tilt=a.hug ? 6*hug : talking ? (speaker?2:4)*Math.sin(phase*1.7) : 1.6*breath;
      var nod=talking ? (speaker ? .9 : 2.3)*Math.sin(phase*2.1) : 0;
      var faceTime=cut && cut.offset && !cut.continued[a.i] ? cl(local/DUR) : q;
      var feeling=seg(faceTime,.04,.32,E.io2);
      nod+=accent*1.65+settle*3+feeling*(a.emotion==='sad'?3:a.emotion==='surprise'?-2:0);
      tilt+=settle*7+feeling*(a.emotion==='fear'?2*Math.sin(19*t):a.emotion==='sad'?6:0);
      tilt+=accent*Math.sin(phase)*2.2;
      var head=translate(0,rise+nod)+' rotate('+tilt+' 0 19)';
      transform(a.head,head);
      transform(a.accessory,a.rotation+' '+(a.mirror ? translate(0,rise+nod)+' rotate('+(-tilt)+' 0 19)' : head));
      var blink=Math.abs(((t+2.05+a.i*.65)%2.83)-1.415);
      var open=.06+.94*cl(blink/.085);
      expression(a,faceTime,t,open,sound,speaker,door||hammer||pickup||stairs);
      a.legs.forEach(function(b,i){
        var p=b.points, x=p[4], y=p[5], knee=p[2], liftFoot=0;
        var kneeY=p[3];
        if(sit || pickup) {
          y-=dy;
          x+=(i?1:-1)*(sit?6:4)*settle;
          knee+=(i?1:-1)*(sit?9:15)*settle;
          kneeY-=dy*.7;
        } else if(door) {
          var pace=cl(2*swingDoor-(i?0:1));
          x+=27*(E.io2(pace)-swingDoor);
          liftFoot=7*Math.sin(pi*pace);
          knee+=(x-p[4])*.5+liftFoot*.5;
        } else if(stairs) {
          var foot=cl(frac*2-(i?0:1));
          var advance=level+E.io2(foot)-climb;
          x+=38*advance;
          y-=14*advance;
          liftFoot=14*Math.sin(pi*foot);
          knee+=(x-p[4])*.5+liftFoot*.6;
          kneeY-=7*advance;
        } else if(a.hug) {
          // El pie de apoyo permanece fijo en el suelo mientras el otro adelanta.
          var step=cl(2*approach-(i===1?0:1));
          x+=travel*(E.io2(step)-approach);
          liftFoot=7*Math.sin(pi*step);
          knee+=(x-p[4])*.5+liftFoot*.65;
        } else if(stride) {
          var cycle=walk+i*pi;
          x=(i?13:-13)-7*Math.cos(cycle);
          // Compensar la inclinación del cuerpo para nivelar los dos apoyos.
          y-=x*Math.tan(a.angle*pi/180);
          liftFoot=Math.max(0,Math.sin(cycle))*(action==='corre'?16:8);
          knee=(p[0]+x)*.5+liftFoot*.9;
        }
        bend(b,p[1],knee,kneeY-liftFoot*.42,x,y-liftFoot,0);
      });
      a.arms.forEach(function(b,i){
        var p=b.points, x=p[4], y=p[5], ex=p[2], ey=p[3], angle=Number(b.wrist.dataset.angle);
        if(door && i===1) {
          var grip=seg(q,.03,.25,E.io2);
          x=lerp(26,44,grip)+54*.68*swingDoor-dx;
          y=lerp(68,54,grip); ex=29+6*swingDoor; ey=51;
        } else if(pickup && i===1) {
          x=lerp(27,34,reach)+14*stand;
          y=68-25*stand;
          ex=28+5*stand; ey=48+3*stand;
          if(held)transform(held,translate(-6*(1-stand)*a.unit,77*(1-stand)*a.unit));
        } else if(sit) {
          x=(i?1:-1)*lerp(26,31,settle); y=67-5*settle;
        } else if(hammer && i===1) {
          var hits=3*cl((q-.05)/.85), count=Math.floor(hits), f=hits-count;
          var strike=seg(f,.52,.30,E.io2), release=seg(f,.82,.18,E.io2);
          var raise=seg(f,0,.52,E.io2)-strike;
          var impact=strike-release;
          var sink=4*(count+strike);
          angle=24-19*raise+51*impact;
          x=44-4*raise; y=43-19*raise+(sink-5)*impact;
          ex=32; ey=51-11*raise;
          transform(a.tool,translate(x,y)+' rotate('+angle+')');
          transform(a.nail,translate(0,56)+' scale(1 '+(1-sink/14)+') '+translate(0,-56));
        } else if(stairs) {
          x+=9*Math.sin(step*2*pi+i*pi); y-=7*Math.abs(Math.sin(step*pi));
        } else if(a.hug) {
          var fold=seg(q,.12,.38,E.io2);
          x=lerp(27,9,fold); y=lerp(67,35,fold);
          ex=lerp(31,16,fold); ey=lerp(48,39,fold); angle=-90*fold;
        } else if (i===1 && (action==='offer'||action==='receive')) {
          var extend=action==='offer'?1-(passing?take:0):give;
          var offset=action==='offer'?17*(give-1):-17*take;
          x=lerp(27,48+offset,extend);
          y=lerp(67,43+(passing?lift:2*breath),extend);
          ex=lerp(29,32+offset*.25,extend);
          ey=lerp(48,51,extend);
          angle=80*(1-extend);
          if(held && action==='offer') transform(held,translate(passing?transfer*a.unit:0,(passing?lift:2*breath)*a.unit));
        } else if (i===1 && action==='levanta-mano') {
          var wave=cl(t*3)*Math.sin(9*t);
          x+=8*wave; y+=1.5*wave*wave; angle=23*wave; ex+=2*wave;
        } else if (i===1 && talking) {
          var active=a.i===0 ? 1-seg(q,turn-.12,.16,E.io2) : seg(q,turn-.04,.16,E.io2);
          x=lerp(27,46+3*breath,active); y=lerp(67,29+5*Math.sin(phase*2)-5*accent,active);
          ex=lerp(28,35,active); ey=lerp(48,44,active); angle=(a.i===0?75:0)-75*active;
        } else if (stride) {
          var swing=Math.sin(walk+i*pi);
          x+=11*swing; y-=9*swing; ex+=6*swing; ey-=4*swing;
        } else if(i===1 && action==='escribe') {
          x+=3*Math.sin(11*t); y+=1.8*Math.sin(19*t);
        } else { y+=rise; ey+=rise; }
        bend(b,p[1]+rise,ex,ey,x,y,angle);
      });
      orient(a,q,walk,stride,rise,tilt,open,sound);
      if(a.hug){
        transform(a.hug,translate(dx*a.unit,0));
        var h=a.reach, v=h.points;
        bend(h,30+rise,lerp(-28,2,hug),lerp(49,v[3],hug)+rise,
          lerp(-26,33,hug),lerp(68,v[5],hug)+rise,-90*hug);
      }
    });
  }
  function frame(t) {
    var H = root.clientHeight;
    actors.forEach(function (w, i) {
      var d = 0.05 + i * 0.12, k = seg(t, d, 0.55, E.back), o = seg(t, d, 0.25, E.lin);
      var dy = 0, s = k;
      // Lo que venía de la toma anterior no vuelve a entrar; lo nuevo nunca arranca invisible.
      if (ent === 'none' || w.__g.hasAttribute('data-present')) { s = 1; o = 1; }
      else if (ent === 'fade') { s = 1; o = seg(t, d, 0.5, E.out3); }
      else if (ent === 'rise') { dy = (1 - seg(t, d, 0.6, E.out5)) * H * 0.04; s = 0.92 + 0.08 * k; }
      if (ent !== 'none' && !w.__g.hasAttribute('data-present')) {
        o = 0.35 + 0.65 * o;
        if (ent !== 'fade' && ent !== 'rise') s = 0.8 + 0.2 * s;
      }
      var e = 1;
      if (w === hero) {
        if (emph === 'pop') e = 1 + 0.06 * Math.sin(Math.PI * cl((t - (d + 0.5)) / 0.5));
        else if (emph === 'breathe') e = 1 + 0.015 * Math.sin(2 * Math.PI * Math.max(0, t - d - 0.5) / 2.4);
        else if (emph === 'hop') dy -= H * 0.012 * Math.abs(Math.sin(Math.PI * Math.max(0, t - d - 0.6)));
      }
      put(w, s * e, dy, o);
    });
    lines.forEach(function (l, i) {
      var d = 0.1 + i * 0.1;
      l.style.opacity = seg(t, d, 0.35, E.lin);
      l.style.transform = 'translateY(' + ((1 - seg(t, d, 0.5, E.out5)) * H * 0.02).toFixed(2) + 'px)';
    });
    var cd = 0.25 + lines.length * 0.1;
    if (chip) chip.style.opacity = seg(t, cd, 0.3, E.lin);
    labels.forEach(function (l) { l.style.opacity = seg(t, 0.5, 0.3, E.lin); });
    tracks.forEach(function (T) { applyTrack(T, t); });
    camera(t);
    driveRig(t);
    driveCast(t);
  }
  window.__setTime = function (t) { frame(t); return t; };
  window.__anim = {
    duration: DUR,
    actors: actors.length,
    tracks: tracks.length,
    ready: (document.fonts ? document.fonts.ready : Promise.resolve()).then(function () { frame(0); return true; })
  };
})();
