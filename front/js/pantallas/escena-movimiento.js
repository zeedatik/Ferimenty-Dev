import { t } from "../nucleo/idioma.js";
// Vista previa del movimiento de una escena: fotogramas de la animación antes de reensamblar el video.
import * as api from "../nucleo/api.js";
import { h, reemplazar, boton, aviso, anunciar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";

/**
 * seccionMovimiento({ id, beat, bloqueado })
 * Pide cinco fotogramas (0, 25, 50, 75 y 100 % de la escena) y los muestra en fila. Solo tiene sentido con el
 * motor animado y una escena con voz, porque la duración sale del audio.
 */
export function seccionMovimiento({ id, beat, bloqueado }) {
  const cont = h("div", { class: "motion-preview__body" });
  const ver = boton(t("Ver el movimiento"), { clase: "button--quiet", disabled: bloqueado, onclick: async () => {
    ver.disabled = true;
    reemplazar(cont, h("p", { class: "text-soft", role: "status" }, t("Preparando los fotogramas...")));
    try {
      const r = await api.vistaPreviaMovimiento(id, beat.id, [0, 0.25, 0.5, 0.75, 1]);
      anunciar(t("Fotogramas listos"));
      reemplazar(cont, h("div", { class: "row", role: "group", "aria-label": t("Fotogramas de la animación") },
        r.fotogramas.map((src, i) => h("figure", { class: "compare__item" },
          h("img", { src, alt: `${Math.round(r.tiempos[i] * 100)} %`, loading: "lazy" }),
          h("figcaption", { class: "text-small" }, `${Math.round(r.tiempos[i] * 100)} %`)))));
    } catch (e) { reemplazar(cont, aviso("error", mensajeError(e))); }
    ver.disabled = bloqueado;
  } });
  return h("details", { class: "motion-preview" },
    h("summary", null, t("Vista previa del movimiento")),
    h("p", { class: "field__help" }, t("Muestra cinco fotogramas de la animación de esta escena para revisar gestos y apoyos sin reensamblar el video. Necesita la voz de la escena.")),
    h("div", { class: "row" }, ver), cont);
}
