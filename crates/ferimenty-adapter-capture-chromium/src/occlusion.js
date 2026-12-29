// Caras tapadas, medidas sobre lo que Chromium pinta. Lee #fy-faces; sin él no hace nada. Devuelve avisos con la
// forma de ValidationIssue. `t` es la fracción de la escena (null en la imagen estática).
((t) => {
  const data = document.getElementById("fy-faces");
  const art = document.querySelector("svg.art");
  if (!data || !art) return [];
  const cfg = JSON.parse(data.textContent);
  // Fracción de la cara tapada a partir de la que se avisa y opacidad que cuenta como tapar.
  const COVERED = 0.25, OPAQUE = 0.6;
  // Igual que en Rust: sin acentos y con `dashHead` separado como `dash-head`.
  const plain = s => String(s).replace(/(\p{Ll})(\p{Lu})/gu, "$1-$2").toLowerCase()
    .normalize("NFD").replace(/[\u0300-\u036f]/g, "");
  const belongs = (id, key) => {
    const v = plain(id);
    return v === key || v.startsWith(key + "-") || v.startsWith(key + "_");
  };
  const link = el => el.tagName === "use"
    ? (el.getAttribute("href") || el.getAttribute("xlink:href") || "").replace(/^#/, "") : "";
  const byId = id => id ? art.querySelector("#" + CSS.escape(id)) : null;
  const drawn = [...art.querySelectorAll("*")].filter(el => !el.closest("defs,clipPath,mask,pattern"));
  // Propio: dentro de su raíz, o con su nombre en el id (ana-gafas, manos-ana).
  const named = (id, c) => id && c.keys.some(k => belongs(id, k) || plain(id).split(/[-_]/).includes(k));
  const ownedBy = (el, c) => {
    if (byId(c.root)?.contains(el)) return true;
    for (let n = el; n && n !== art; n = n.parentElement) {
      if (named(n.id, c) || named(link(n), c)) return true;
    }
    return false;
  };
  function opacityOf(el) {
    let value = 1;
    for (let n = el; n && n !== art; n = n.parentElement) {
      const s = getComputedStyle(n);
      // Las mezclas (screen, overlay…) son luz, no un objeto delante.
      if (s.display === "none" || s.visibility === "hidden" || s.mixBlendMode !== "normal") return 0;
      value *= Number(s.opacity);
    }
    return value;
  }
  function paintAlpha(paint, opacity) {
    if (!paint || paint === "none") return 0;
    const url = paint.match(/url\(["']?#([^"')]+)/);
    let alpha = 1;
    if (url) {
      let gradient = byId(url[1]);
      for (let i = 0; gradient && !gradient.querySelector("stop") && i < 4; i++)
        gradient = byId((gradient.getAttribute("href") || "").replace(/^#/, ""));
      const stops = [...(gradient?.querySelectorAll("stop") || [])];
      if (stops.length) alpha = stops.reduce((sum, stop) => sum + Number(getComputedStyle(stop).stopOpacity), 0) / stops.length;
    } else {
      const rgba = paint.match(/rgba\([^)]*,\s*([.0-9]+)\)/);
      if (rgba) alpha = Number(rgba[1]);
    }
    return alpha * Number(opacity);
  }
  const bench = document.createElementNS("http://www.w3.org/2000/svg", "g");
  bench.setAttribute("visibility", "hidden");
  art.appendChild(bench);
  const probes = new Map();
  // Opacidad que `node` (también lo que instancia un <use>) deja en el punto, con su geometría real.
  function alphaAt(node, parent, point, depth) {
    if (depth > 12 || node.tagName === "defs") return 0;
    const s = getComputedStyle(node);
    if (s.display === "none" || s.mixBlendMode !== "normal") return 0;
    const own = node.transform?.baseVal.consolidate();
    let matrix = own ? parent.multiply(own.matrix) : parent;
    const opacity = Number(s.opacity);
    if (node.tagName === "use") {
      matrix = matrix.translate(node.x.baseVal.value, node.y.baseVal.value);
      const target = byId(link(node));
      return target ? opacity * alphaAt(target, matrix, point, depth + 1) : 0;
    }
    if (node instanceof SVGGeometryElement) {
      let probe = probes.get(node);
      if (!probe) {
        probe = node.cloneNode(false);
        probe.removeAttribute("id");
        probe.removeAttribute("transform");
        bench.appendChild(probe);
        probes.set(node, probe);
      }
      const local = point.matrixTransform(matrix.inverse());
      if (!Number.isFinite(local.x + local.y)) return 0;
      const fill = probe.isPointInFill(local) ? paintAlpha(s.fill, s.fillOpacity) : 0;
      const stroke = probe.isPointInStroke(local) ? paintAlpha(s.stroke, s.strokeOpacity) : 0;
      return opacity * Math.max(fill, stroke);
    }
    let clear = 1;
    for (const child of node.children) clear *= 1 - alphaAt(child, matrix, point, depth + 1);
    return opacity * (1 - clear);
  }
  // La mayor forma redondeada de un dibujo (también dentro de <use>): la cabeza, sin pelo ni orejas.
  function roundest(node, parent, depth, out) {
    if (depth > 12) return;
    const own = node.transform?.baseVal.consolidate();
    let matrix = own ? parent.multiply(own.matrix) : parent;
    if (node.tagName === "use") {
      const target = byId(link(node));
      if (target) roundest(target, matrix.translate(node.x.baseVal.value, node.y.baseVal.value), depth + 1, out);
      return;
    }
    if (node.tagName === "circle" || node.tagName === "ellipse") {
      const circle = node.tagName === "circle";
      const r = circle ? node.r.baseVal.value : node.rx.baseVal.value;
      const q = circle ? r : node.ry.baseVal.value;
      const center = new DOMPoint(node.cx.baseVal.value, node.cy.baseVal.value).matrixTransform(matrix);
      const rx = r * Math.hypot(matrix.a, matrix.b), ry = q * Math.hypot(matrix.c, matrix.d);
      if (rx / ry > 0.6 && rx / ry < 1.6 && Number(getComputedStyle(node).opacity) >= 0.5) out.push({x: center.x, y: center.y, rx, ry});
    }
    for (const child of node.children) roundest(child, matrix, depth + 1, out);
  }
  function headIn(el, whole) {
    const parent = el.parentElement.getScreenCTM();
    if (!parent) return null;
    const found = [];
    roundest(el, parent, 0, found);
    const box = el.getBoundingClientRect();
    // En una figura entera la cabeza está arriba y no es diminuta.
    return found
      .filter(h => !whole || (h.y < box.top + box.height * 0.55 && h.rx > box.width * 0.1))
      .sort((a, b) => b.rx * b.ry - a.rx * a.ry)[0] || null;
  }
  // La cara: la del rig, una pieza llamada como cabeza o cara, o la cabeza dentro de la figura entera.
  function faceOf(c) {
    const declared = byId(c.face);
    if (declared) return {el: declared, whole: false};
    const names = el => [el.id, link(el)].filter(Boolean).map(plain);
    const mine = drawn.filter(el => el.parentElement && ownedBy(el, c));
    for (const pattern of [/(^|[-_])(cabeza|head)([-_]|$)/, /(^|[-_])(cara|face|rostro)([-_]|$)/]) {
      const el = mine.find(e => names(e).some(n => pattern.test(n) && !/pelo|cabello|hair/.test(n)) && opacityOf(e) >= 0.5);
      if (el) return {el, whole: false};
    }
    const el = mine.find(e => names(e).some(n => c.keys.includes(n)) && (e.tagName === "use" || e.tagName === "g"));
    return el ? {el, whole: true} : null;
  }
  const accessory = /(^|[-_])(pelo|cabello|hair|gafas|lentes|glasses|casco|helmet|gorra|gorro|sombrero|hat|barba|beard|bigote|corona|capucha|venda|mascara|antifaz)([-_]|$)/;
  const warnings = [];
  for (const c of cfg.faces) {
    const face = faceOf(c);
    if (!face || opacityOf(face.el) < 0.5) continue;
    const box = face.el.getBoundingClientRect();
    if (!(box.width > 8 && box.height > 8)) continue;
    const head = headIn(face.el, face.whole);
    // Sin una forma de cabeza, de una figura entera no se sabe dónde está la cara.
    if (!head && face.whole) continue;
    // La caja de una cabeza incluye el pelo arriba: la cara queda algo por debajo del centro.
    const cx = head ? head.x : box.left + box.width / 2;
    const cy = head ? head.y : box.top + box.height * 0.58;
    const rx = head ? head.rx * 0.8 : box.width * 0.32;
    const ry = head ? head.ry * 0.8 : box.height * 0.3;
    const points = [];
    for (let i = 0; i < 6; i++) for (let j = 0; j < 6; j++) {
      const u = (i - 2.5) / 2.75, v = (j - 2.5) / 2.75;
      if (u * u + v * v <= 1) points.push({x: cx + u * rx, y: cy + v * ry, mouth: false});
    }
    // La boca es pequeña: algo puede taparla sin llegar a cubrir un cuarto de la cara.
    if (head) for (let k = -2; k <= 2; k++)
      points.push({x: head.x + k * 0.08 * head.rx, y: head.y + 0.52 * head.ry, mouth: true});
    const hits = new Map(), mouth = new Map();
    let total = 0;
    for (const {x, y, mouth: lips} of points) {
      if (x < 0 || y < 0 || x >= innerWidth || y >= innerHeight) continue;
      if (!lips) total++;
      const here = new Map();
      for (const el of document.elementsFromPoint(x, y)) {
        if (el === art || !art.contains(el) || el.contains(face.el) || face.el.contains(el)) continue;
        // Solo lo que pinta: un grupo ya cuenta por sus formas.
        if (!(el instanceof SVGGeometryElement || el instanceof SVGUseElement)) continue;
        // En SVG se pinta en orden de documento: solo tapa lo que va después de la cara.
        if (!(face.el.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING)) continue;
        if (ownedBy(el, c)) continue;
        const holder = link(el) ? el : el.closest("[id]");
        const piece = holder && holder !== art ? link(holder) || holder.id : el.tagName;
        const other = cfg.faces.some(o => o !== c && ownedBy(el, o));
        if (!other && accessory.test(plain(piece))) continue;
        const excused = t !== null && cfg.contacts.some(k =>
          k.occluded.some(w => t >= w[0] && t <= w[1]) &&
          [k.source, k.target].some(id => { const n = byId(id); return n && (ownedBy(n, c) || el.contains(n)); }));
        if (excused) continue;
        const parent = el.parentElement.getScreenCTM();
        if (!parent) continue;
        const alpha = alphaAt(el, parent, new DOMPoint(x, y), 0) * opacityOf(el.parentElement);
        here.set(piece, 1 - (1 - (here.get(piece) || 0)) * (1 - alpha));
      }
      const tally = lips ? mouth : hits;
      for (const [piece, alpha] of here)
        if (alpha >= OPAQUE) tally.set(piece, (tally.get(piece) || 0) + 1);
    }
    if (total < 12) continue;
    const when = t === null ? "en la imagen estática" : "en t=" + t.toFixed(2);
    const warn = message => warnings.push({
      code: "art_face_covered",
      path: "/svg",
      message,
      hint: "Pinta esa pieza antes del personaje o apártala de la cara. Si es intencional, dilo en el plan o en rig.contacts.occluded.",
      fix: null
    });
    for (const [piece, count] of hits) {
      const fraction = count / total;
      if (fraction >= COVERED) warn(`«${piece}» tapa el ${Math.round(fraction * 100)} % de la cara de «${c.who}» ${when}.`);
    }
    for (const [piece, count] of mouth)
      if (count >= 4 && (hits.get(piece) || 0) / total < COVERED)
        warn(`«${piece}» tapa la boca de «${c.who}» ${when} (${count} de 5 puntos).`);
  }
  bench.remove();
  return warnings;
})
