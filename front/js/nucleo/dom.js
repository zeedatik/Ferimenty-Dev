// Utilidades DOM sin innerHTML: todo texto de usuario o de LLM entra por textContent.

import "./entorno.js";

const SVG_NS = "http://www.w3.org/2000/svg";

/** h("button", {class:"button", onclick: fn, "aria-label":"x"}, "texto", otroNodo) */
export function h(tag, props, ...hijos) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (v === null || v === undefined || v === false) continue;
    if (k.startsWith("on") && typeof v === "function") el.addEventListener(k.slice(2), v);
    else if (k === "class") el.className = v;
    else if (k === "text") el.textContent = v;
    else if (v === true) el.setAttribute(k, "");
    else el.setAttribute(k, String(v));
  }
  anexar(el, hijos);
  return el;
}

export function anexar(el, hijos) {
  for (const hijo of hijos.flat(Infinity)) {
    if (hijo === null || hijo === undefined || hijo === false) continue;
    el.append(hijo instanceof Node ? hijo : document.createTextNode(String(hijo)));
  }
  return el;
}

export function vaciar(el) {
  while (el.firstChild) el.removeChild(el.firstChild);
  return el;
}

export function reemplazar(el, ...hijos) {
  vaciar(el);
  return anexar(el, hijos);
}

/** Glifo SVG del sprite. Siempre decorativo: el texto va aparte. */
export function icono(nombre, clase) {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("class", "icon" + (clase ? " " + clase : ""));
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("focusable", "false");
  const use = document.createElementNS(SVG_NS, "use");
  use.setAttribute("href", `/assets/icons/sprite.svg#${nombre}`);
  svg.append(use);
  return svg;
}

export const $ = (sel, raiz = document) => raiz.querySelector(sel);
export const $$ = (sel, raiz = document) => Array.from(raiz.querySelectorAll(sel));

export function parametro(nombre) {
  return new URLSearchParams(location.search).get(nombre);
}

/** Anuncio educado para lectores de pantalla (region role=status de la pagina). */
export function anunciar(mensaje) {
  const r = document.getElementById("anuncios");
  if (!r) return;
  r.textContent = "";
  // Segundo tick: fuerza a releer aunque el texto se repita.
  setTimeout(() => {
    r.textContent = mensaje;
  }, 30);
}

/** Aviso en linea (role=alert para error, role=status para el resto). */
export function aviso(tipo, texto, ...acciones) {
  return h(
    "div",
    { class: "notice notice--" + tipo, role: tipo === "error" ? "alert" : "status" },
    icono(tipo === "error" ? "error" : "aviso"),
    h("p", null, texto),
    acciones.length ? h("div", { class: "notice__actions" }, ...acciones) : null,
  );
}

export function boton(texto, { clase = "", onclick, tipo = "button", ic, ...resto } = {}) {
  return h(
    "button",
    { type: tipo, class: "button " + clase, onclick, ...resto },
    ic ? icono(ic) : null,
    h("span", null, texto),
  );
}

/**
 * Confirmacion con <dialog> nativo. Devuelve Promise<boolean>. Devuelve el foco al disparador.
 */
export function confirmar({ titulo, texto, aceptar = "Aceptar", cancelar = "Cancelar" }) {
  return new Promise((resolve) => {
    const previo = document.activeElement;
    const dlg = h(
      "dialog",
      { class: "dialog", "aria-labelledby": "dlg-titulo" },
      h(
        "form",
        { method: "dialog", class: "dialog__body" },
        h("h2", { id: "dlg-titulo", class: "dialog__title" }, titulo),
        h("p", null, texto),
        h(
          "div",
          { class: "row" },
          h("button", { class: "button", value: "ok" }, aceptar),
          h("button", { class: "button button--quiet", value: "no", autofocus: true }, cancelar),
        ),
      ),
    );
    dlg.addEventListener("close", () => {
      const ok = dlg.returnValue === "ok";
      dlg.remove();
      if (previo && previo.focus) previo.focus();
      resolve(ok);
    });
    document.body.append(dlg);
    dlg.showModal();
  });
}

/** Abre un <dialog> con contenido propio; el llamador cierra con dlg.close(). */
export function dialogo(titulo, cuerpo, { ancho = false } = {}) {
  const previo = document.activeElement;
  const dlg = h(
    "dialog",
    { class: "dialog" + (ancho ? " dialog--wide" : ""), "aria-labelledby": "dlg-titulo" },
    h("div", { class: "dialog__body" }, h("h2", { id: "dlg-titulo", class: "dialog__title" }, titulo), cuerpo),
  );
  dlg.addEventListener("close", () => {
    dlg.remove();
    if (previo && previo.focus) previo.focus();
  });
  document.body.append(dlg);
  dlg.showModal();
  return dlg;
}

export function cambiarTitulo(texto) {
  document.title = texto + " · Ferimenty";
}
