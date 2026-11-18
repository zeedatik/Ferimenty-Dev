// index.html: lista de proyectos, estado del sistema y alta de proyecto.
import * as api from "../nucleo/api.js";
import { $, h, icono, reemplazar, aviso, boton, confirmar, anunciar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { infoEstado, fechaRelativa } from "../nucleo/formato.js";
import { iniciarNuevo } from "./nuevo.js";

const lista = $("#lista");
const avisoLista = $("#aviso-lista");

export function insignia(estado) {
  const info = infoEstado(estado);
  return h("span", { class: "badge badge--" + String(estado).toLowerCase() }, icono(info.glifo), h("span", null, info.texto));
}

function esqueleto() {
  return h("ul", { class: "project-list", role: "list", "aria-hidden": "true" },
    ...[1, 2, 3].map(() => h("li", { class: "project skeleton" }, h("span", { class: "skeleton__bar" }), h("span", { class: "skeleton__bar skeleton__bar--short" }))));
}

function fila(p) {
  const abrir = h("a", { class: "project__name", href: `/proyecto.html?id=${encodeURIComponent(p.id)}` }, p.nombre);
  const borrar = boton("Borrar", {
    clase: "button--quiet",
    ic: "borrar",
    "aria-label": `Borrar el proyecto ${p.nombre}`,
    onclick: async () => {
      const si = await confirmar({ titulo: "Borrar proyecto", texto: `Se borrará «${p.nombre}» con su guion, voz, imágenes y videos. No se puede deshacer.`, aceptar: "Borrar" });
      if (!si) return;
      try {
        await api.borrarProyecto(p.id);
        anunciar(`Proyecto ${p.nombre} borrado`);
        await cargar();
      } catch (e) {
        reemplazar(avisoLista, aviso("error", e.status === 409 ? "Este proyecto tiene un trabajo en curso. Ábrelo y cancélalo primero." : mensajeError(e)));
      }
    },
  });
  return h("li", { class: "project" },
    h("div", { class: "project__main" }, abrir, h("p", { class: "text-small text-soft" }, "Actualizado ", fechaRelativa(p.actualizado_en))),
    insignia(p.estado),
    h("div", { class: "project__actions" }, h("a", { class: "button", href: `/proyecto.html?id=${encodeURIComponent(p.id)}` }, "Abrir"), borrar));
}

async function cargar() {
  lista.setAttribute("aria-busy", "true");
  if (!lista.firstChild) reemplazar(lista, esqueleto());
  try {
    const proyectos = await api.listarProyectos();
    reemplazar(avisoLista);
    if (!proyectos.length) {
      reemplazar(lista, h("div", { class: "empty" },
        h("p", { class: "empty__text" }, "Aún no tienes proyectos."),
        boton("Crear el primero", { onclick: () => $("#btn-nuevo").click() })));
    } else {
      reemplazar(lista, h("ul", { class: "project-list", role: "list" }, proyectos.map(fila)));
    }
  } catch (e) {
    const previo = lista.querySelector(".project-list:not([aria-hidden])");
    reemplazar(avisoLista, aviso("error", mensajeError(e), boton("Reintentar", { clase: "button--quiet", onclick: cargar })));
    if (!previo) reemplazar(lista);
  } finally {
    lista.setAttribute("aria-busy", "false");
  }
}

const INSTALAR = {
  ffmpeg: ["ffmpeg", "brew install ffmpeg"],
  chromium: ["Chromium (captura de escenas)", "scripts/install-tools.sh"],
  ollama: ["Ollama (modelo de lenguaje)", "brew install ollama"],
};
const ADAPTADORES = { llm: "Modelo de lenguaje", tts: "Voz", align: "Tiempos de subtítulos", capture: "Captura de escenas", assembler: "Ensamblado de video" };

async function cargarSalud() {
  const cont = $("#salud");
  try {
    const s = await api.salud();
    const tools = Object.entries(s.tools || {});
    const faltan = tools.filter(([, ok]) => !ok);
    reemplazar(cont,
      h("p", { class: "status-line" }, icono(s.status === "ok" ? "hecha" : "error"), h("span", null, s.status === "ok" ? "El servidor responde" : "El servidor tiene problemas"), h("span", { class: "text-soft" }, ` · versión ${s.version}`)),
      h("dl", { class: "facts" }, ...Object.entries(s.adapters || {}).flatMap(([k, v]) => [h("dt", null, ADAPTADORES[k] || k), h("dd", null, v)])),
      h("h3", { class: "subhead" }, "Herramientas"),
      h("ul", { class: "tools", role: "list" }, tools.map(([k, ok]) => {
        const [nombre, cmd] = INSTALAR[k] || [k, null];
        return h("li", { class: "tool" }, icono(ok ? "hecha" : "error"), h("span", null, `${nombre}: ${ok ? "disponible" : "falta"}`),
          !ok && cmd ? h("span", { class: "text-small text-soft" }, " · instálala con ", h("code", null, cmd)) : null);
      })),
      faltan.length ? h("p", { class: "text-small text-soft" }, "Sin estas herramientas algunas etapas no podrán ejecutarse.") : null);
  } catch (e) {
    reemplazar(cont, aviso("error", mensajeError(e), boton("Reintentar", { clase: "button--quiet", onclick: cargarSalud })));
  } finally {
    cont.setAttribute("aria-busy", "false");
  }
}

iniciarNuevo();
cargar();
cargarSalud();
