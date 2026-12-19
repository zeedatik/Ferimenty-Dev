import { t, frase } from "../nucleo/idioma.js";
import * as api from "../nucleo/api.js";
import { anunciar, aviso, boton, h, icono, reemplazar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { FORMATOS } from "../nucleo/formatos.js";
import { nombreArchivo } from "../nucleo/formato.js";

function configurar(proyecto, alEncolar) {
  const checks = Object.entries(FORMATOS).map(([aspecto, formato]) => ({
    aspecto,
    input: h("input", { type: "checkbox", checked: true, "data-aspecto": aspecto }),
    nombre: formato.nombre,
  }));
  const subs = h("input", { type: "checkbox", id: "f-export-subs", checked: proyecto.ajustes.incluir_subtitulos });
  const error = h("div");
  const confirm = boton(t("Exportar MP4"), { tipo: "submit" });
  const cancel = boton(t("Cancelar"), { clase: "button--quiet", onclick: () => dialog.close() });
  const form = h("form", { class: "dialog__form" },
    h("h2", { class: "subhead", id: "titulo-exportacion" }, t("Exportar formatos")),
    h("p", { class: "text-soft" }, t("Se conserva la imagen completa y se usa la voz que ya generaste.")),
    h("fieldset", { class: "field" },
      h("legend", null, t("Formatos del MP4")),
      ...checks.map(({ input, nombre }) => h("label", { class: "choice" }, input, h("span", null, nombre)))),
    h("label", { class: "choice" }, subs, h("span", null, t("Quemar subtítulos en el video"))),
    error, h("div", { class: "row dialog__actions" }, confirm, cancel));
  const dialog = h("dialog", { class: "dialog", "aria-labelledby": "titulo-exportacion" }, form);
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    const formatos = checks.filter(({ input }) => input.checked).map(({ aspecto }) => ({ aspecto }));
    if (!formatos.length) {
      reemplazar(error, aviso("error", t("Selecciona al menos un formato.")));
      return;
    }
    confirm.disabled = true;
    try {
      await api.exportarFormatos(proyecto.id, { formatos, incluir_subtitulos: subs.checked });
      dialog.close();
      anunciar(t("Exportación encolada"));
      await alEncolar();
    } catch (err) {
      reemplazar(error, aviso("error", mensajeError(err)));
      confirm.disabled = false;
    }
  });
  dialog.addEventListener("close", () => dialog.remove(), { once: true });
  document.body.append(dialog);
  dialog.showModal();
}

export function controlesExportacion(proyecto, renders, ocupado, alEncolar) {
  const archivos = renders.flatMap((render) => {
    const match = /^export_(\d+)x(\d+)_[a-zA-Z0-9-]+\.mp4$/.exec(render.nombre);
    if (!match) return [];
    const subtitulos = render.incluir_subtitulos === true ? t("Con subtítulos")
      : render.incluir_subtitulos === false ? t("Sin subtítulos") : t("Subtítulos sin registro");
    return [{ render, etiqueta: frase`Descargar MP4 ${match[1]}×${match[2]} · ${subtitulos}`,
      guardarComo: nombreArchivo(proyecto.nombre, "mp4", `${match[1]}x${match[2]}`, render.incluir_subtitulos === true ? t("con subtítulos") : render.incluir_subtitulos === false ? t("sin subtítulos") : "") }];
  });
  return h("section", { class: "versions" },
    h("h3", { class: "subhead" }, t("Exportaciones")),
    boton(t("Exportar formatos"), { id: "btn-exportar-formatos", ic: "descarga", disabled: ocupado, onclick: () => configurar(proyecto, alEncolar) }),
    archivos.length ? h("ul", { class: "downloads", role: "list" },
      ...archivos.map(({ render, etiqueta, guardarComo }) => h("li", null,
        h("a", { class: "text-link", href: render.url, download: guardarComo }, icono("descarga"), h("span", null, etiqueta))))) : null);
}
