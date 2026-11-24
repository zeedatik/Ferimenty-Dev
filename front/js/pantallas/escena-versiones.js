// Versiones de la imagen de una escena (contrato v9): comparar antes y después y volver atrás.
import * as api from "../nucleo/api.js";
import { h, reemplazar, boton, aviso, anunciar, confirmar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { fechaRelativa } from "../nucleo/formato.js";

const MOTIVO = {
  regenerada: "Regenerada con el modelo", plantilla: "Plantilla de respaldo", spec_manual: "Spec editada a mano",
  prompt_editado: "Prompt editado", rehecha: "Escena rehecha", narracion_editada: "Narración editada", restaurada: "Antes de restaurar otra versión",
};

const archivo = (png) => png.ruta.replace(/^png\//, "");
const urlPng = (id, png) => api.mediaUrl(id, "png", archivo(png), png.sha256.slice(0, 10));

function figura(id, titulo, png, clase) {
  return h("figure", { class: "compare__item" },
    png ? h("img", { src: urlPng(id, png), alt: titulo, width: png.ancho, height: png.alto, loading: "lazy", class: clase }) : h("p", { class: "viewer__empty" }, "Sin imagen"),
    h("figcaption", { class: "text-small" }, titulo));
}

/**
 * seccionVersiones({ id, beat, vista, bloqueado, clase, alRevertir() })
 * `vista` es la respuesta de GET .../prompt. Muestra «Antes» y «Después» y la lista de versiones.
 */
export function seccionVersiones({ id, beat, vista, bloqueado, clase, alRevertir }) {
  const revs = vista.revisions || [];
  const actual = vista.png;
  let elegida = revs.find((r) => r.png)?.n ?? null; // por defecto, la más reciente: el «antes» del último cambio
  const cont = h("div", { class: "versions__body" });
  const det = h("details", { class: "versions", open: revs.length > 0 }, h("summary", null, `Versiones de la imagen (${revs.length} anterior${revs.length === 1 ? "" : "es"})`), cont);

  const volver = async (r) => {
    if (!(await confirmar({ titulo: "Volver a esta versión", texto: `La imagen actual quedará guardada como una versión más y podrás volver a ella. Después reensambla el video para ver el cambio.`, aceptar: "Volver a esta versión" }))) return;
    try {
      const out = await api.revertirImagen(id, beat.id, r.n);
      anunciar("Imagen restaurada");
      alRevertir?.(out);
    } catch (e) { reemplazar(cont, aviso("error", mensajeError(e))); }
  };

  const pintar = () => {
    const sel = revs.find((r) => r.n === elegida);
    reemplazar(cont,
      !revs.length ? h("p", { class: "text-soft" }, "Todavía no hay versiones anteriores. Cada vez que regeneres la imagen de esta escena, la anterior se guarda aquí.") : null,
      sel ? h("div", { class: "compare", role: "group", "aria-label": "Comparación antes y después" },
        figura(id, `Antes · versión ${sel.n} (${MOTIVO[sel.motivo] || sel.motivo})`, sel.png, clase),
        figura(id, "Después · imagen actual", actual, clase)) : null,
      revs.length ? h("ul", { role: "list", class: "version-list" }, revs.map((r) => h("li", { class: "version" },
        r.png ? h("img", { src: urlPng(id, r.png), alt: "", width: 54, height: 96, loading: "lazy", class: "version__thumb" }) : h("span", { class: "thumb__empty" }, "Sin imagen"),
        h("div", { class: "version__info" },
          h("p", null, h("strong", null, `Versión ${r.n}`), " · ", r.titulo),
          h("p", { class: "text-small text-soft" }, `${MOTIVO[r.motivo] || r.motivo} · ${fechaRelativa(r.archivada_en)}`),
          h("div", { class: "row" },
            boton("Comparar", { clase: "button--quiet", disabled: !r.png || r.n === elegida, onclick: () => { elegida = r.n; pintar(); } }),
            boton("Volver a esta versión", { clase: "button--quiet button--volver", ic: "izquierda", disabled: bloqueado || !r.png, onclick: () => volver(r) })))))) : null);
  };
  pintar();
  return det;
}
