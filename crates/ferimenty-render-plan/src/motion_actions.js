/* Acciones con papeles. Se añade solo cuando la escena trae alguna: sin ellas el HTML no cambia.
   Envuelve a window.__setTime y, después de cada fotograma del motor, coloca a quienes actúan.
   Todo es función del tiempo: el estado se calcula desde cero en cada fotograma.
   Configuración: window.__acciones = {duration, steps:[{tipo, modo, quien, que, desde, hacia, con}]},
   con cada papel como {cast:i} o {prop:id, n}. */
(function () {
  var cfg = window.__acciones || {};
  var base = window.__setTime;
  var art = document.querySelector('svg.art');
  if (!base || !art || !cfg.steps) return;
  var NS = 'http://www.w3.org/2000/svg';
  var DUR = cfg.duration > 0 ? cfg.duration : 4;
  var view = art.viewBox.baseVal;
  function cl(x) { return x < 0 ? 0 : x > 1 ? 1 : x; }
  function io(x) { return x < 0.5 ? 2 * x * x : 1 - Math.pow(-2 * x + 2, 2) / 2; }
  function span(u, a, b) { return io(cl((u - a) / (b - a))); }
  function lerp(a, b, k) { return a + (b - a) * k; }
  function toArt(node) { return art.getScreenCTM().inverse().multiply(node.getScreenCTM()); }
  function at(m, x, y) { return new DOMPoint(x, y).matrixTransform(m); }
  function box(node) {
    var b = node.getBBox(), m = toArt(node);
    var p = [at(m, b.x, b.y), at(m, b.x + b.width, b.y), at(m, b.x, b.y + b.height), at(m, b.x + b.width, b.y + b.height)];
    var xs = p.map(function (q) { return q.x; }), ys = p.map(function (q) { return q.y; });
    var l = Math.min.apply(null, xs), r = Math.max.apply(null, xs);
    var t = Math.min.apply(null, ys), d = Math.max.apply(null, ys);
    return { x: (l + r) / 2, y: (t + d) / 2, w: r - l, h: d - t, top: t, bottom: d };
  }
  function wrap(node) {
    var w = document.createElementNS(NS, 'g');
    node.parentNode.insertBefore(w, node);
    w.appendChild(node);
    return w;
  }
  var found = {};
  function propUses(node) {
    return Array.prototype.filter.call(node.querySelectorAll('use'), function (u) {
      var href = u.getAttribute('href') || '';
      return /-p-/.test(href) && !/-sh$/.test(href);
    });
  }
  function person(i) {
    var node = art.querySelector('g[class^="k-"] > g[data-performer="' + i + '"]');
    if (!node) return null;
    var figure = node.querySelector('[data-character-art]') || node;
    var limbs = function (kind) {
      return Array.prototype.map.call(figure.querySelectorAll('[data-joint="' + kind + '"]'), function (g) {
        var wrist = g.nextElementSibling;
        if (wrist && wrist.dataset.part === 'tool') wrist = wrist.nextElementSibling;
        return { g: g, p: g.dataset.bones.split(' ').map(Number), wrist: kind === 'elbow' ? wrist : null };
      });
    };
    var legs = limbs('knee'), arms = limbs('elbow');
    var upper = [];
    Array.prototype.slice.call(figure.children).forEach(function (c) {
      if (c.dataset.joint !== 'knee' && !c.querySelector('[data-joint="knee"]')) upper.push(wrap(c));
    });
    var id = art.id + '-light-actor-' + i;
    var shades = Array.prototype.filter.call(art.querySelectorAll('[data-projection] use'), function (u) {
      return u.getAttribute('href') === '#' + id;
    }).map(function (u) { return wrap(u.parentNode); });
    Array.prototype.forEach.call(art.querySelectorAll('[data-shadow="' + i + '"],[data-light="contact"][data-owner="' + i + '"]'), function (s) { shades.push(wrap(s)); });
    var outer = node.parentNode;
    while (outer.parentNode !== art && !propUses(outer.parentNode).length &&
      outer.parentNode.querySelectorAll('[data-performer]').length === 1) outer = outer.parentNode;
    var holder = wrap(outer);
    return { cast: true, w: holder, node: node, legs: legs, arms: arms, upper: upper, shades: shades,
      unit: Number(node.dataset.unit) || 1, box: box(holder) };
  }
  function thing(ref) {
    var uses = propUses(art).filter(function (u) { return u.getAttribute('href').endsWith('-p-' + ref.prop); });
    if (!uses.length) return null;
    var node = uses[ref.n] || uses[0];
    while (node.parentNode !== art) {
      var others = propUses(node.parentNode).filter(function (u) { return u.getAttribute('href') !== node.getAttribute('href') && !u.getAttribute('href').endsWith('-p-' + ref.prop); });
      if (others.length || node.parentNode.querySelector('[data-performer]')) break;
      node = node.parentNode;
    }
    var below = node.previousElementSibling;
    var shadow = below && below.tagName === 'ellipse' && below.getAttribute('fill') === 'var(--ink)' ? below : null;
    var holder = wrap(node);
    // Una persona dibujada de una pieza actúa como persona, sin articulaciones que mover.
    if (ref.figure) {
      return { cast: true, figure: true, w: holder, legs: [], arms: [], upper: [],
        shades: shadow ? [wrap(shadow)] : [], unit: 1, box: box(holder) };
    }
    return { cast: false, w: holder, shadow: shadow, box: box(holder) };
  }
  function element(ref) {
    if (!ref) return null;
    var key = 'cast' in ref ? 'c' + ref.cast : 'p' + ref.prop + ':' + ref.n;
    if (!(key in found)) found[key] = 'cast' in ref ? person(ref.cast) : thing(ref);
    return found[key];
  }
  var steps = cfg.steps.map(function (s) {
    return { tipo: s.tipo, modo: s.modo, quien: element(s.quien), que: element(s.que),
      desde: element(s.desde), hacia: element(s.hacia), con: element(s.con) };
  });
  var all = Object.keys(found).map(function (k) { return found[k]; }).filter(Boolean);
  // Lo que va en la mano cabe en ella; quien entrega con un dibujo suelta lo que ya traía.
  var HANDLED = ['trasladar', 'entregar', 'meter', 'sacar'];
  cfg.steps.forEach(function (s, i) {
    var step = steps[i], a = step.quien || step.hacia, o = step.que;
    if (!a || !a.cast || !o || o.cast || HANDLED.indexOf(s.tipo) < 0 || s.modo === 'empujar') return;
    var f = Math.min(1, a.box.h * 0.38 / Math.max(o.box.h, o.box.w));
    o.base = f;
    o.box = { x: o.box.x, y: o.box.bottom - o.box.h * f / 2, w: o.box.w * f, h: o.box.h * f,
      top: o.box.bottom - o.box.h * f, bottom: o.box.bottom };
    if (step.quien && step.quien.figure && s.quien.hide) {
      propUses(step.quien.w).forEach(function (u) { u.style.cssText += s.quien.hide; });
    }
  });
  // Lo que se mueve pasa delante: en la mano no puede quedar tapado por quien lo lleva.
  steps.forEach(function (s) {
    [s.que, s.con].forEach(function (e) { if (e && !e.cast) art.appendChild(e.w); });
  });
  var edge = view.width * 0.04;
  function inside(e, x) { return Math.max(edge + e.box.w / 2, Math.min(view.width - edge - e.box.w / 2, x)); }
  function now(e) { return { x: e.box.x + e.d.x, y: e.box.y + e.d.y }; }
  function place(e, x, y) { e.d.x = x - e.box.x; e.d.y = y - e.box.y; }
  // Sitio junto a otro, por el lado desde el que se llega.
  function beside(e, other, from) {
    var o = now(other), side = from <= o.x ? -1 : 1;
    var gap = (e.box.w + other.box.w) * (e.cast && other.cast ? 0.42 : 0.5);
    var x = o.x + side * gap;
    if (x !== inside(e, x)) x = o.x - side * gap;
    return inside(e, x);
  }
  function roomier(e) {
    return now(e).x < view.width / 2 ? inside(e, view.width) : inside(e, 0);
  }
  function walk(p, x, u) {
    var from = now(p).x, to = inside(p, x), here = lerp(from, to, u);
    place(p, here, now(p).y);
    if (Math.abs(to - from) > 1 && u > 0 && u < 1) p.gait = Math.PI * 2 * Math.abs(here - from) / (p.unit * 30);
  }
  // Punto del lienzo donde queda la mano al extender el brazo hacia `dir`.
  function handPoint(p, dir, low) {
    var arm = pick(p, dir);
    if (!arm) return { x: now(p).x + dir * p.box.w * 0.45, y: now(p).y + p.box.h * 0.08 };
    var m = toArt(arm.g), len = reach(arm);
    var sh = at(m, arm.p[0], arm.p[1]);
    var k = Math.hypot(m.a, m.b);
    return { x: sh.x + p.d.x + dir * len * k * (low ? 0.45 : 0.8), y: sh.y + p.d.y + len * k * (low ? 0.85 : 0.35) };
  }
  function reach(arm) {
    var p = arm.p;
    return Math.hypot(p[2] - p[0], p[3] - p[1]) + Math.hypot(p[4] - p[2], p[5] - p[3]);
  }
  function pick(p, dir) {
    var best = null, most = -Infinity;
    p.arms.forEach(function (a) {
      var x = at(toArt(a.g), a.p[0], a.p[1]).x * dir;
      if (x > most) { most = x; best = a; }
    });
    return best;
  }
  function give(p, point, dir, crouch) {
    var arm = pick(p, dir);
    if (arm) p.hands.push({ arm: arm, x: point.x, y: point.y });
    p.crouch = Math.max(p.crouch, crouch || 0);
  }
  // La cosa en la mano: asoma hacia delante y la mano toca su borde.
  function carried(o, hand, dir) { place(o, hand.x + dir * o.box.w * 0.3, hand.y - o.box.h * 0.2); }
  // Cuánto hay que agacharse para tocar algo bajo.
  function lower(p, o) {
    var hand = handPoint(p, 1, true);
    var short = (o.box.top + o.d.y + o.box.h * 0.25) - hand.y;
    return Math.max(0, Math.min(20, short / p.unit));
  }
  var ground = {};
  var acts = {
    trasladar: function (s, u) {
      var a = s.quien, o = s.que, to = s.hacia;
      var mover = a || o;
      if (!mover) return;
      if (!o || o === a) {
        walkOrSlide(a, to ? beside(a, to, now(a).x) : roomier(a), span(u, 0.08, 0.85));
        return;
      }
      var start = now(o);
      var goal = to ? { x: now(to).x, y: now(to).y } : { x: roomier(o), y: start.y };
      var dir = goal.x >= start.x ? 1 : -1;
      var floor = o.box.y + o.d.y;
      var end = { x: to ? beside(o, to, start.x) : goal.x, y: floor };
      if (!a || !a.cast) {
        var k = span(u, 0.1, 0.85);
        place(o, lerp(start.x, end.x, k), lerp(start.y, end.y, k));
        if (a) place(a, now(a).x + (lerp(start.x, end.x, k) - start.x), now(a).y);
        return;
      }
      // Lo que ya está en el aire se levanta desde el suelo y se queda en la mano.
      var floating = !to && start.y + o.box.h / 2 < a.box.top + a.box.h * 0.5;
      if (floating) { start.y = a.box.bottom - o.box.h / 2; place(o, start.x, start.y); }
      var reachX = handPoint(a, dir, s.modo === 'empujar').x - now(a).x;
      var near = start.x - dir * o.box.w * 0.45 - reachX;
      // Sin sitio detrás de la cosa, se la aparta del borde desde el principio: no se la tapa.
      var room = inside(a, near) - near;
      start.x += room;
      near += room;
      end.x = inside(o, end.x + (to ? 0 : room));
      place(o, start.x, start.y);
      walk(a, near, span(u, 0.04, 0.3));
      if (u < 0.3) return;
      if (s.modo === 'empujar') {
        var c = lower(a, o), m = span(u, 0.38, 0.88), shift = lerp(start.x, end.x, m) - start.x;
        walk(a, inside(a, near) + shift, 1);
        a.gait = m > 0 && m < 1 ? Math.PI * 2 * Math.abs(shift) / (a.unit * 30) : null;
        place(o, start.x + shift, start.y);
        give(a, { x: start.x + shift - dir * o.box.w * 0.45, y: Math.max(o.box.top + o.d.y + o.box.h * 0.3, handPoint(a, dir, false).y) }, dir, c * span(u, 0.3, 0.38));
        return;
      }
      var held = handPoint(a, dir, false);
      if (s.modo === 'lanzar') {
        var swing = span(u, 0.3, 0.45), fly = span(u, 0.45, 0.82);
        var grip = { x: held.x - dir * a.box.w * 0.25 * (1 - swing), y: held.y - a.box.h * 0.12 * swing };
        if (fly <= 0) { carried(o, grip, dir); give(a, grip, dir); return; }
        var release = { x: grip.x + dir * o.box.w * 0.3, y: grip.y - o.box.h * 0.2 };
        var target = to ? { x: now(to).x, y: Math.min(now(to).y, floor) } : end;
        place(o, lerp(release.x, target.x, fly), lerp(release.y, target.y, fly) - view.height * 0.12 * Math.sin(Math.PI * fly));
        give(a, { x: grip.x + dir * a.box.w * 0.1, y: grip.y }, dir);
        return;
      }
      var lift = span(u, 0.3, 0.42), go = span(u, 0.42, 0.82), drop = to ? span(u, 0.85, 0.95) : 0;
      var there = to ? beside(a, to, now(a).x) : floating ? near : roomier(a);
      var crouch = lower(a, o) * (span(u, 0.3, 0.36) - span(u, 0.36, 0.44));
      if (go > 0) walk(a, there, go);
      var hand = handPoint(a, dir, false);
      var picked = { x: hand.x + dir * o.box.w * 0.3, y: hand.y - o.box.h * 0.2 };
      place(o, lerp(start.x, picked.x, lift), lerp(start.y, picked.y, lift));
      if (drop > 0) place(o, lerp(picked.x, end.x, drop), lerp(picked.y, end.y, drop));
      if (drop < 0.6) give(a, lift < 1 ? { x: lerp(hand.x, start.x, 1 - lift), y: lerp(hand.y, start.y, 1 - lift) } : hand, dir, crouch);
    },
    entregar: function (s, u) {
      var a = s.quien, o = s.que, b = s.hacia;
      if (!a || !o || !b) return acts.trasladar(s, u);
      var dir = now(b).x >= now(a).x ? 1 : -1;
      // Entre los dos queda sitio para la cosa: así se ve en qué mano está.
      if (a.cast) walk(a, inside(a, now(b).x - dir * ((a.box.w + b.box.w) * 0.42 + o.box.w * 0.6)), span(u, 0.06, 0.36));
      var offer = span(u, 0.34, 0.5), pass = span(u, 0.5, 0.66), away = span(u, 0.68, 0.95);
      // Ya con ella, quien la recibe se aparta.
      if (b.cast && away > 0) walk(b, now(b).x + dir * b.box.w * 0.7, away);
      var mine = a.cast ? handPoint(a, dir, false) : now(a);
      var theirs = b.cast ? handPoint(b, -dir, false) : now(b);
      // Las dos manos se encuentran a medio camino.
      var meet = a.cast && b.cast ? { x: (mine.x + theirs.x) / 2, y: (mine.y + theirs.y) / 2 } : theirs;
      var from = { x: lerp(mine.x, meet.x, offer), y: lerp(mine.y, meet.y, offer) };
      var held = { x: lerp(meet.x, theirs.x, away), y: lerp(meet.y, theirs.y, away) };
      var first = { x: from.x + dir * o.box.w * 0.3, y: from.y - o.box.h * 0.2 };
      var last = b.cast ? { x: held.x - dir * o.box.w * 0.3, y: held.y - o.box.h * 0.2 } : { x: meet.x, y: meet.y };
      place(o, lerp(first.x, last.x, pass), lerp(first.y, last.y, pass));
      if (a.cast && u < 0.72) give(a, from, dir);
      if (b.cast && offer > 0) give(b, u < 0.68 ? { x: lerp(theirs.x, meet.x, offer), y: lerp(theirs.y, meet.y, offer) } : held, -dir);
    },
    cruzar: function (s, u) {
      var a = s.quien || s.que, wall = s.quien ? (s.que || s.hacia || s.desde) : (s.hacia || s.desde);
      if (!a) return;
      var start = now(a), k = span(u, 0.12, 0.85);
      var mid = wall ? now(wall).x : view.width / 2;
      var side = start.x <= mid ? 1 : -1;
      var clear = wall ? (wall.box.w + a.box.w) / 2 : a.box.w;
      // El obstáculo va en medio: así hay un antes y un después a cada lado.
      if (wall) { mid = view.width / 2; place(wall, mid, now(wall).y); }
      start.x = inside(a, mid - side * clear * 1.1);
      var end = inside(a, mid + side * clear * 1.1);
      var feet = a.box.bottom + a.d.y;
      var high = wall ? Math.max(0, feet - (wall.box.top + wall.d.y)) + view.height * 0.06 : view.height * 0.16;
      place(a, lerp(start.x, end, k), start.y - high * Math.sin(Math.PI * k));
      if (a.cast && k > 0 && k < 1) a.tuck = Math.sin(Math.PI * k);
    },
    meter: function (s, u) {
      var o = s.que, in_ = s.hacia;
      if (!o || !in_) return;
      var start = now(o), c = now(in_);
      var mouth = in_.box.top + in_.d.y;
      var move = span(u, 0.35, 0.7), sink = span(u, 0.7, 0.9);
      var x = lerp(start.x, c.x, move), y = lerp(start.y, mouth - o.box.h * 0.3, move) - view.height * 0.08 * Math.sin(Math.PI * move);
      if (s.quien && s.quien.cast) {
        var dir = c.x >= start.x ? 1 : -1;
        var offset = handPoint(s.quien, dir, false).x - now(s.quien).x + dir * o.box.w * 0.3;
        var near = start.x - offset;
        walk(s.quien, near, span(u, 0.04, 0.3));
        if (move > 0) {
          walk(s.quien, lerp(near, c.x - offset - dir * in_.box.w * 0.5, move), 1);
          if (move < 1) s.quien.gait = Math.PI * 4 * move;
        }
        if (move < 1) give(s.quien, { x: x - dir * o.box.w * 0.3, y: y + o.box.h * 0.2 }, dir);
      }
      place(o, x, lerp(y, c.y, sink));
      o.s *= 1 - 0.5 * sink;
      o.o *= 1 - sink;
    },
    sacar: function (s, u) {
      var o = s.que, from = s.desde || s.hacia;
      if (!o || !from) return;
      var home = now(o), c = now(from);
      var rise = span(u, 0.15, 0.45), out = span(u, 0.45, 0.8);
      var mouth = from.box.top + from.d.y - o.box.h * 0.4;
      var x = lerp(c.x, home.x, out), y = lerp(lerp(c.y, mouth, rise), home.y, out);
      o.o *= cl(rise * 2);
      o.s *= lerp(0.5, 1, rise);
      if (s.quien && s.quien.cast) {
        var dir = c.x >= now(s.quien).x ? 1 : -1;
        var hand = handPoint(s.quien, dir, false);
        x = lerp(c.x, hand.x + dir * o.box.w * 0.3, out);
        y = lerp(lerp(c.y, mouth, rise), hand.y - o.box.h * 0.2, out);
        give(s.quien, out < 1 ? { x: lerp(hand.x, x, rise * (1 - out)), y: lerp(hand.y, y, rise * (1 - out)) } : hand, dir);
      }
      place(o, x, y);
    },
    juntar: function (s, u) { meetOrPart(s, u, false); },
    separar: function (s, u) { meetOrPart(s, u, true); },
    cambiar: function (s, u) {
      var o = s.que || s.quien, to = s.hacia;
      if (!o) return;
      var k = span(u, 0.35, 0.65);
      if (!to) { o.s *= 1 + 0.12 * Math.sin(Math.PI * k); return; }
      place(to, now(o).x, now(o).y + (o.box.h - to.box.h) / 2);
      o.o *= 1 - k;
      to.o *= k;
    },
    aparecer: function (s, u) {
      var o = s.que || s.quien;
      if (!o) return;
      var k = span(u, 0.25, 0.6);
      o.o *= k;
      o.s *= lerp(0.4, 1, k);
    },
    crecer: function (s, u) {
      var o = s.que || s.quien;
      if (o) o.s *= lerp(1, 1.45, span(u, 0.15, 0.85));
    },
    // Movimientos propios de una persona, sin papeles.
    andar: function (s, u) {
      if (s.quien) walkOrSlide(s.quien, roomier(s.quien), span(u, 0.08, 0.9));
    },
    saltar: function (s, u) {
      var a = s.quien;
      if (!a) return;
      var hop = Math.abs(Math.sin(Math.PI * 2 * cl((u - 0.1) / 0.8)));
      place(a, now(a).x, now(a).y - view.height * 0.07 * hop);
      a.tuck = hop * 0.6;
    },
    caer: function (s, u) {
      var a = s.quien;
      if (!a) return;
      var k = cl((u - 0.2) / 0.4);
      a.tilt = (now(a).x < view.width / 2 ? 1 : -1) * 82 * k * k;
    },
    mecer: function (s, u) {
      if (s.quien) s.quien.tilt = 9 * Math.sin(Math.PI * 4 * u);
    }
  };
  function walkOrSlide(e, x, k) {
    if (e.cast) return walk(e, x, k);
    place(e, lerp(now(e).x, x, k), now(e).y);
  }
  function meetOrPart(s, u, apart) {
    var two = [s.que, s.hacia, s.desde, s.quien].filter(function (e, i, list) { return e && list.indexOf(e) === i; });
    if (two.length < 2) return;
    var a = two[0], b = two[1];
    var k = span(u, 0.15, 0.8);
    var left = now(a).x <= now(b).x ? a : b, right = left === a ? b : a;
    var gap = (a.box.w + b.box.w) / 2;
    // Siempre hay recorrido: separarse empieza juntos y juntarse empieza lejos.
    var near = gap * 0.95, far = Math.max(near, Math.min(view.width - edge * 2 - gap, gap * 2.6));
    var width = lerp(apart ? near : far, apart ? far : near, k);
    var centre = view.width / 2;
    if (k > 0 && k < 1) {
      if (left.cast) left.gait = Math.PI * 2 * Math.abs(far - near) * k / (left.unit * 60);
      if (right.cast) right.gait = Math.PI * 2 * Math.abs(far - near) * k / (right.unit * 60);
    }
    place(left, inside(left, centre - width / 2), now(left).y);
    place(right, inside(right, centre + width / 2), now(right).y);
  }
  function transform(e) {
    var parent = toArt(e.w.parentNode);
    var cx = e.box.x, cy = e.box.bottom;
    var t = art.createSVGMatrix().translate(e.d.x + cx, e.d.y + cy).rotate(e.tilt).scale(e.s * (e.base || 1)).translate(-cx, -cy);
    var m = parent.inverse().multiply(t).multiply(parent);
    return 'matrix(' + [m.a, m.b, m.c, m.d, m.e, m.f].map(function (v) { return v.toFixed(5); }).join(' ') + ')';
  }
  function bend(arm, target) {
    var p = arm.p, m = toArt(arm.g).inverse();
    var goal = at(m, target.x, target.y);
    var l = Math.hypot(p[2] - p[0], p[3] - p[1]), r = Math.hypot(p[4] - p[2], p[5] - p[3]);
    var x = goal.x - p[0], y = goal.y - p[1];
    var h = Math.max(Math.abs(l - r) + 0.01, Math.min(l + r - 0.01, Math.hypot(x, y)));
    var angle = Math.atan2(y, x);
    var open = Math.acos(Math.max(-1, Math.min(1, (h * h + l * l - r * r) / (2 * h * l))));
    var side = p[0] < 0 ? 1 : -1;
    var ex = p[0] + l * Math.cos(angle + side * open), ey = p[1] + l * Math.sin(angle + side * open);
    var v = Math.atan2(p[1] + h * Math.sin(angle) - ey, p[0] + h * Math.cos(angle) - ex);
    var hx = ex + r * Math.cos(v), hy = ey + r * Math.sin(v);
    var d = 'M' + p[0] + ' ' + p[1] + 'L' + ex.toFixed(2) + ' ' + ey.toFixed(2) + 'L' + hx.toFixed(2) + ' ' + hy.toFixed(2);
    for (var i = 0; i < 3; i++) arm.g.children[i].setAttribute('d', d);
    if (arm.wrist) arm.wrist.setAttribute('transform', 'translate(' + hx.toFixed(2) + ' ' + hy.toFixed(2) + ')');
  }
  function legs(p) {
    var down = p.crouch;
    if (p.gait === null && !down && !p.tuck) return;
    p.legs.forEach(function (leg, i) {
      var b = leg.p, x = b[4], y = b[5], kx = b[2], ky = b[3];
      if (p.gait !== null) {
        var cycle = p.gait + i * Math.PI, up = Math.max(0, Math.sin(cycle)) * 10;
        x = (i ? 13 : -13) - 7 * Math.cos(cycle);
        y -= up;
        kx = (b[0] + x) * 0.5 + up * 0.9;
        ky -= up * 0.4;
      }
      if (p.tuck) { y -= 22 * p.tuck; kx += (i ? 12 : -12) * p.tuck; ky -= 8 * p.tuck; }
      if (down) { kx += (i ? 0.45 : -0.45) * down; ky += down * 0.5; }
      var d = 'M' + b[0] + ' ' + (b[1] + down) + 'L' + kx.toFixed(2) + ' ' + ky.toFixed(2) + 'L' + x.toFixed(2) + ' ' + y.toFixed(2);
      for (var j = 0; j < 3; j++) leg.g.children[j].setAttribute('d', d);
      leg.g.children[3].removeAttribute('transform');
      leg.g.children[3].setAttribute('d', 'M' + x.toFixed(2) + ' ' + y.toFixed(2) + 'h' + (i ? 7 : -7));
    });
  }
  function apply(t) {
    var q = cl(t / DUR);
    all.forEach(function (e) {
      e.d = { x: 0, y: 0 }; e.s = 1; e.o = 1; e.tilt = 0;
      e.w.removeAttribute('transform');
      if (e.cast) e.upper.forEach(function (w) { w.removeAttribute('transform'); });
    });
    var part = 1 / steps.length;
    steps.forEach(function (s, i) {
      var u = cl((q - i * part) / part);
      if (i > 0 && u <= 0) return;
      // Las manos y las piernas son del paso en curso; el sitio se acumula.
      all.forEach(function (e) { e.hands = []; e.gait = null; e.crouch = 0; e.tuck = 0; });
      var act = acts[s.tipo];
      if (act) act(s, u);
    });
    all.forEach(function (e) {
      e.w.setAttribute('transform', transform(e));
      e.w.style.opacity = e.o.toFixed(4);
      // La sombra suelta se quedaría atrás.
      if (e.shadow) e.shadow.style.display = Math.abs(e.d.x) + Math.abs(e.d.y) > 1 || e.o < 0.5 ? 'none' : '';
      if (!e.cast) return;
      e.shades.forEach(function (w) { w.setAttribute('transform', 'translate(' + e.d.x.toFixed(2) + ' 0)'); });
      e.upper.forEach(function (w) { w.setAttribute('transform', 'translate(0 ' + e.crouch.toFixed(2) + ')'); });
      legs(e);
    });
    // Los brazos se resuelven al final, con todo ya en su sitio.
    all.forEach(function (e) {
      (e.hands || []).forEach(function (h) { bend(h.arm, h); });
    });
  }
  window.__setTime = function (t) { base(t); apply(t); return t; };
  if (window.__anim) {
    var ready = window.__anim.ready;
    window.__anim.ready = ready.then(function () { apply(0); return true; });
  }
})();
