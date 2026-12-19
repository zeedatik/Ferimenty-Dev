import { t } from "../nucleo/idioma.js";
// «Escenas para mejorar con tu IA»: la app marca sola las escenas con problemas (con su motivo) y la persona puede
// marcar las que quiera. Las marcas las lee la IA de pago cuando mejora las escenas. Aquí solo se ven y se editan.
import * as api from "../nucleo/api.js";
import { h, reemplazar, aviso, boton, anunciar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";

const MOTIVO = {
  placeholder: "El sujeto no se pudo dibujar",
  subject_missing: "Falta el sujeto de la narración",
  repeats: "Se parece a otra escena",
  low_coverage: "El dibujo cubre poco del cuadro",
  manual: t("La marcaste tú"),
};

let enCurso = false;

/** Pinta la sección para el proyecto abierto. No hace nada si todavía no hay escenas con imagen. */
export async function pintarMejorar(proyecto) {
  const seccion = document.querySelector("#seccion-mejorar");
  const hayEscenas = proyecto.beats.some((b) => b.escena);
  seccion.hidden = !hayEscenas;
  if (!hayEscenas || enCurso) return;
  enCurso = true;
  const cont = document.querySelector("#mejorar");
  try {
    const { marcas } = await api.marcas(proyecto.id);
    const porEscena = new Map(marcas.map((m) => [m.beat_id, m]));
    const modo = proyecto.ajustes.ia?.mode || "hibrido";
    const casillas = proyecto.beats.filter((b) => b.escena).map((b) => {
      const marca = porEscena.get(b.id);
      const automatica = marca?.auto === true;
      const input = h("input", { type: "checkbox", name: "mejorar", value: b.id, ...(marca ? { checked: "" } : {}), ...(automatica ? { disabled: "" } : {}) });
      return h("li", { class: "improve-item" },
        h("label", { class: "choice" }, input,
          h("span", null, h("span", { class: "mono" }, b.id), " · ", b.concepto,
            marca ? h("span", { class: "text-soft" }, ` · ${MOTIVO[marca.reason] || marca.reason}${automatica ? " (la app la marcó)" : ""}`) : null)));
    });
    const guardar = boton(t("Guardar marcas"), { onclick: async () => {
      guardar.disabled = true;
      const elegidas = Array.from(cont.querySelectorAll("input[name=mejorar]:checked:not(:disabled)")).map((i) => i.value);
      try {
        await api.guardarMarcas(proyecto.id, elegidas);
        anunciar(t("Marcas guardadas"));
        enCurso = false;
        await pintarMejorar(proyecto);
      } catch (e) {
        reemplazar(cont.querySelector(".improve-status"), aviso("error", mensajeError(e)));
      } finally { guardar.disabled = false; }
    } });
    reemplazar(cont,
      h("p", { class: "text-soft" }, modo === "hibrido"
        ? "Tu IA de pago mejorará solo las escenas marcadas, con la memoria del proyecto. La app marca sola las que tienen problemas y te dice por qué; marca tú las que quieras."
        : "En este modo tu IA de pago ilustra todas las escenas. Las marcas sirven para decirle cuáles cuidar primero."),
      h("p", { class: "text-soft" }, "Todavía no hay una IA de pago vinculada: las marcas se guardan y las usará cuando la vincules en «Conexiones locales»."),
      h("ul", { class: "improve-list", role: "list" }, casillas),
      h("div", { class: "improve-status", role: "status" }),
      h("div", { class: "row" }, guardar));
  } catch (e) {
    reemplazar(cont, aviso("error", mensajeError(e)));
  } finally { enCurso = false; }
}
