/* Ferimenty motion runtime v5 (contrato v15 + pistas de movimiento de la IA). Todo lo visible es función pura del tiempo t en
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
      if (n.tagName === 'g' && /^k-/.test(n.getAttribute('class') || '')) actors.push(wrap(n, true));
      else if (n.tagName === 'use' && /-p-[^-].*$/.test(n.getAttribute('href') || '') && !isShadow(n)) actors.push(wrap(n, false));
    });
  }
  var hero = null;
  var sel = cfg.hero_selector;
  if (sel && art) {
    var el = null;
    try { el = art.querySelector(sel); } catch (e) { el = null; }
    if (el) actors.forEach(function (w) { if (!hero && w.__g === el) hero = w; });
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
  function frame(t) {
    var H = root.clientHeight;
    actors.forEach(function (w, i) {
      var d = 0.05 + i * 0.12, k = seg(t, d, 0.55, E.back), o = seg(t, d, 0.25, E.lin);
      var dy = 0, s = k;
      if (ent === 'none') { s = 1; o = 1; }
      else if (ent === 'fade') { s = 1; o = seg(t, d, 0.5, E.out3); }
      else if (ent === 'rise') { dy = (1 - seg(t, d, 0.6, E.out5)) * H * 0.04; s = 0.92 + 0.08 * k; }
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
  }
  window.__setTime = function (t) { frame(t); return t; };
  window.__anim = {
    duration: DUR,
    actors: actors.length,
    tracks: tracks.length,
    ready: (document.fonts ? document.fonts.ready : Promise.resolve()).then(function () { frame(0); return true; })
  };
})();
