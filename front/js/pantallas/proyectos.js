// index.html: lista de proyectos, estado del sistema y alta de proyecto.
import * as api from "../nucleo/api.js";
import { $, h, icono, reemplazar, aviso, boton, confirmar, anunciar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { infoEstado, fechaRelativa } from "../nucleo/formato.js";
import { iniciarNuevo } from "./nuevo.js";
import { textoCuotaCorto, botonVerPlanes } from "../nucleo/cuenta.js";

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

const HERRAMIENTAS = {
  ffmpeg: "ffmpeg",
  chromium: "Chromium (captura de escenas)",
  ollama: "Ollama (modelo de lenguaje)",
};
const ADAPTADORES = { llm: "Modelo de lenguaje", tts: "Voz", align: "Tiempos de subtítulos", capture: "Captura de escenas", assembler: "Ensamblado de video" };

function diagnosticoLlm(llm) {
  if (!llm) return null;
  return h("div", null,
    h("h3", { class: "subhead" }, "Modelo de lenguaje"),
    h("p", { class: "status-line" }, icono(llm.connected ? "hecha" : "error"),
      llm.connected ? `Servidor conectado · ${llm.endpoint}` : `El servidor no responde · ${llm.endpoint}`),
    llm.error ? h("p", { class: "text-soft" }, llm.error) : null,
    h("dl", { class: "facts" }, ...llm.models.flatMap(({ role, name, installed, required }) => [
      h("dt", null, role),
      h("dd", null, `${name} · ${llm.connected
        ? installed ? "instalado" : required ? "falta descargar" : "opcional, sin descargar"
        : "sin comprobar"}`),
    ])));
}

const vozEstado = { listo: "Modelo instalado", no_instalado: "Modelo pendiente de descarga",
  instalando: "Instalación en curso", error: "Error del motor de voz" };
const comprobar = $("#btn-comprobar-servicios");

async function cargarSalud() {
  const cont = $("#salud");
  cont.setAttribute("aria-busy", "true");
  comprobar.disabled = true;
  try {
    const [s, voz] = await Promise.all([api.sistema(), api.vozModelo().catch(() => null)]);
    const tools = Object.entries(s.tools || {});
    reemplazar(cont,
      h("p", { class: "status-line" }, icono(s.status === "ok" ? "hecha" : "error"), h("span", null, s.status === "ok" ? "El servidor responde" : "El servidor tiene problemas"), h("span", { class: "text-soft" }, ` · versión ${s.version}`)),
      h("dl", { class: "facts" }, ...Object.entries(s.adapters || {}).flatMap(([k, v]) => [h("dt", null, ADAPTADORES[k] || k), h("dd", null, v)])),
      diagnosticoLlm(s.llm),
      voz && vozEstado[voz.estado] ? h("p", { class: "status-line" },
        `Voz · ${vozEstado[voz.estado]}`) : null,
      h("h3", { class: "subhead" }, "Herramientas del perfil"),
      h("ul", { class: "tools", role: "list" }, tools.map(([k, activo]) =>
        h("li", { class: "tool" }, h("span", null, `${HERRAMIENTAS[k] || k}: ${activo ? "en uso" : "fuera de este perfil"}`)))));
  } catch (e) {
    reemplazar(cont, aviso("error", mensajeError(e), boton("Reintentar", { clase: "button--quiet", onclick: cargarSalud })));
  } finally {
    cont.setAttribute("aria-busy", "false");
    comprobar.disabled = false;
  }
}

// Cuota de hoy junto a «Nuevo proyecto»: solo si hay tope. Si la cuenta no responde, no se muestra nada (nunca bloquea).
async function cargarCuota() {
  const el = $("#cuota-hoy");
  try {
    const c = await api.cuenta();
    const texto = textoCuotaCorto(c);
    el.hidden = !texto;
    if (!texto) return;
    const sinVideos = c.cuota.restan !== null && c.cuota.restan <= 0;
    reemplazar(el, texto, sinVideos ? " " : null, sinVideos ? botonVerPlanes() : null);
  } catch { el.hidden = true; }
}

comprobar.addEventListener("click", cargarSalud);
window.addEventListener("focus", cargarCuota);
iniciarNuevo();
cargar();
cargarSalud();
cargarCuota();
