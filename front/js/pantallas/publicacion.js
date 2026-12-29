import { t, frase } from "../nucleo/idioma.js";
// Publicación del video terminado: título, hashtags y portada que propone tu IA de pago, listos para copiar.
import * as api from "../nucleo/api.js";
import { anunciar, aviso, boton, h, reemplazar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { nombreArchivo } from "../nucleo/formato.js";

async function copiar(texto, avisoEl) {
  try {
    await navigator.clipboard.writeText(texto);
    anunciar(t("Copiado"));
    reemplazar(avisoEl, h("span", { class: "text-small text-soft", role: "status" }, t("Copiado")));
    setTimeout(() => reemplazar(avisoEl), 1800);
  } catch (e) {
    reemplazar(avisoEl, h("span", { class: "text-small field__warn", role: "status" }, t("No pude copiar: selecciona el texto a mano.")));
  }
}

function limites(l) {
  const redes = (l.redes || []).map((r) => `${r.name}: ${r.max_hashtags ?? "?"}`).join(" · ");
  return h("p", { class: "text-small text-soft" },
    frase`Se proponen ${l.hashtags_total} hashtags (${l.hashtags_del_tema} del tema y 1 de gancho): es lo que cabe en todas las redes (${redes}). Los topes cambian seguido; confírmalos en cada red.`);
}

/** Panel «Publicación» del resultado. `proyecto` es el proyecto abierto; `huella` dice qué publicación pinta. */
export function panelPublicacion(proyecto, huella = "") {
  const cuerpo = h("div", { class: "stack" });
  const estado = h("span");
  const pintar = (v) => {
    const g = v.guardada;
    if (!g) {
      reemplazar(cuerpo,
        h("p", { class: "text-soft" }, t("Todavía no hay propuesta. Pídele a tu IA de pago: «propón el título, los hashtags y la portada de este video».")),
        limites(v.limites));
      return;
    }
    const todos = [...g.hashtags, g.hook];
    const avisoT = h("span"); const avisoH = h("span"); const avisoC = h("span"); const avisoD = h("span");
    const portada = v.portada.guardada;
    const version = portada ? portada.sha256.slice(0, 12) : "";
    reemplazar(cuerpo,
      h("div", { class: "stack" },
        h("p", { class: "text-small text-soft" }, t("Título")),
        h("p", { class: "result-pub__title", id: "pub-titulo" }, g.title),
        h("div", { class: "row" }, boton(t("Copiar título"), { clase: "button--quiet", onclick: () => copiar(g.title, avisoT) }), avisoT)),
      g.description ? h("div", { class: "stack" },
        h("p", { class: "text-small text-soft" }, t("Descripción")),
        h("p", { class: "result-pub__text", id: "pub-descripcion" }, g.description),
        h("div", { class: "row" }, boton(t("Copiar descripción"), { clase: "button--quiet", onclick: () => copiar(g.description, avisoD) }), avisoD)) : null,
      h("div", { class: "stack" },
        h("p", { class: "text-small text-soft" }, t("Hashtags (el último es el gancho)")),
        h("p", { id: "pub-hashtags" }, todos.join(" ")),
        h("div", { class: "row" }, boton(t("Copiar hashtags"), { clase: "button--quiet", onclick: () => copiar(todos.join(" "), avisoH) }), avisoH)),
      h("div", { class: "row" }, boton(g.description ? t("Copiar todo") : t("Copiar título y hashtags"), { onclick: () => copiar(g.caption, avisoC) }), avisoC),
      portada
        ? h("div", { class: "stack" },
          h("p", { class: "text-small text-soft" }, t("Portada")),
          h("img", { src: api.mediaUrl(proyecto.id, "publicacion", "portada.png", version), alt: frase`Portada del video ${proyecto.nombre}: ${g.title}`, width: portada.ancho, height: portada.alto, class: "result-pub__cover", loading: "lazy" }),
          h("a", { class: "button button--quiet", href: api.mediaUrl(proyecto.id, "publicacion", "portada.png", version), download: nombreArchivo(proyecto.nombre, "png", "portada") }, h("span", null, t("Descargar portada"))))
        : aviso("info", t("Falta la portada: tu IA de pago puede enviarla.")),
      v.entrega ? h("p", { class: "text-small text-soft" }, frase`También quedó una copia en ${v.entrega}.`) : null,
      limites(v.limites));
  };
  const cargar = async () => {
    try { pintar(await api.publicacion(proyecto.id)); }
    catch (e) { reemplazar(cuerpo, aviso("error", mensajeError(e))); }
  };
  cargar();
  return h("section", { class: "versions", id: "publicacion", "data-huella": huella },
    h("h3", { class: "subhead" }, t("Publicación")),
    cuerpo,
    h("div", { class: "row" }, boton(t("Actualizar"), { clase: "button--quiet", id: "btn-publicacion-actualizar", onclick: cargar }), estado));
}
