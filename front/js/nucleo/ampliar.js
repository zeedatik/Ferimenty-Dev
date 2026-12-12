// Miniaturas que se abren en un visor de pantalla completa, como el de WhatsApp: fondo oscuro, la imagen grande al
// centro, flechas a los lados, título y descarga arriba, y una tira abajo para saltar a cualquier otra.
// Pasar el mouse solo indica que se puede hacer clic; no hay vista previa flotante.
import { h, icono, anunciar } from "./dom.js";

/**
 * Abre el visor con la lista `[{ url, alt, texto, archivo, bajar }]` empezando en `inicio`.
 * `bajar` es la dirección de descarga y `archivo` el nombre con el que se guarda.
 */
export function abrirVisor(lista, inicio) {
  const previo = document.activeElement;
  let i = inicio;
  const img = h("img", { class: "visor__img", alt: "" });
  const titulo = h("p", { class: "visor__titulo" });
  const cuenta = h("span", { class: "visor__cuenta", "aria-live": "polite" });
  const descarga = h("a", { class: "visor__boton", title: "Descargar", "aria-label": "Descargar esta imagen" }, icono("descarga"));
  const cerrar = h("button", { type: "button", class: "visor__boton", title: "Cerrar", "aria-label": "Cerrar", onclick: () => dlg.close() }, "✕");
  const ant = h("button", { type: "button", class: "visor__flecha visor__flecha--izq", title: "Anterior", "aria-label": "Imagen anterior", onclick: () => ir(i - 1) }, icono("izquierda"));
  const sig = h("button", { type: "button", class: "visor__flecha visor__flecha--der", title: "Siguiente", "aria-label": "Imagen siguiente", onclick: () => ir(i + 1) }, icono("derecha"));
  const tira = h("div", { class: "visor__tira", role: "list" }, lista.map((item, n) =>
    h("button", { type: "button", class: "visor__mini", role: "listitem", "aria-label": `Ver ${item.archivo || n + 1}`, onclick: () => ir(n) },
      h("img", { src: item.url, alt: "", loading: "lazy" }))));
  const escenario = h("div", { class: "visor__escenario" }, ant, img, sig);
  const dlg = h("dialog", { class: "visor-full", "aria-label": "Imagen ampliada" },
    h("div", { class: "visor__marco" },
      h("div", { class: "visor__barra" }, h("div", { class: "visor__quien" }, titulo, cuenta), h("div", { class: "visor__acciones" }, descarga, cerrar)),
      escenario, tira));

  function ir(n) {
    if (n < 0 || n >= lista.length) return;
    i = n;
    pintar();
  }
  function pintar() {
    const item = lista[i];
    img.src = item.url;
    img.alt = item.alt || "";
    titulo.textContent = item.archivo || "Imagen";
    cuenta.textContent = `${i + 1} de ${lista.length}`;
    descarga.href = item.bajar || item.url;
    descarga.download = item.guardarComo || item.archivo || "";
    ant.hidden = i === 0;
    sig.hidden = i === lista.length - 1;
    [].forEach.call(tira.children, (b, n) => {
      b.setAttribute("aria-current", n === i ? "true" : "false");
      if (n === i) b.scrollIntoView({ block: "nearest", inline: "center" });
    });
  }
  dlg.addEventListener("keydown", (e) => {
    if (e.key === "ArrowLeft") { e.preventDefault(); ir(i - 1); }
    else if (e.key === "ArrowRight") { e.preventDefault(); ir(i + 1); }
    else if (e.key === "Home") { e.preventDefault(); ir(0); }
    else if (e.key === "End") { e.preventDefault(); ir(lista.length - 1); }
  });
  // Un clic en el fondo oscuro (no en la imagen ni en los controles) cierra, como en WhatsApp.
  escenario.addEventListener("click", (e) => { if (e.target === escenario) dlg.close(); });
  dlg.addEventListener("close", () => { dlg.remove(); if (previo?.focus) previo.focus(); });
  document.body.append(dlg);
  pintar();
  dlg.showModal();
  // El foco empieza en la imagen y no en un botón, para que no aparezca un aro al abrir.
  escenario.tabIndex = -1;
  escenario.focus({ preventScroll: true });
  anunciar("Imagen ampliada. Usa las flechas para ver las demás y Escape para cerrar.");
}

/** Miniatura en un botón: al hacer clic (o Enter) abre el visor en esa imagen. */
export function miniaturaAmpliable(img, lista, indice) {
  const item = lista[indice];
  const boton = h("button", { type: "button", class: "ampliable", "aria-label": `Ampliar ${item.archivo || item.alt || "imagen"}` }, img);
  boton.addEventListener("click", () => abrirVisor(lista, indice));
  return boton;
}
