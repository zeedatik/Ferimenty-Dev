import { t, frase } from "../nucleo/idioma.js";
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
  const borrar = boton(t("Borrar"), {
    clase: "button--quiet",
    ic: "borrar",
    "aria-label": frase`Borrar el proyecto ${p.nombre}`,
    onclick: async () => {
      const si = await confirmar({ titulo: t("Borrar proyecto"), texto: frase`Se borrará «${p.nombre}» con su guion, voz, imágenes y videos. No se puede deshacer.`, aceptar: t("Borrar") });
      if (!si) return;
      try {
        await api.borrarProyecto(p.id);
        anunciar(`Proyecto ${p.nombre} borrado`);
        await cargar();
      } catch (e) {
        reemplazar(avisoLista, aviso("error", e.status === 409 ? t("Este proyecto tiene un trabajo en curso. Ábrelo y cancélalo primero.") : mensajeError(e)));
      }
    },
  });
  return h("li", { class: "project" },
    h("div", { class: "project__main" }, abrir, h("p", { class: "text-small text-soft" }, t("Actualizado "), fechaRelativa(p.actualizado_en))),
    insignia(p.estado),
    h("div", { class: "project__actions" }, h("a", { class: "button", href: `/proyecto.html?id=${encodeURIComponent(p.id)}` }, t("Abrir")), borrar));
}

let pintada = "";
/** Una IA puede crear o terminar proyectos desde otro proceso: la lista se mantiene al día sola. */
async function refrescar() {
  if (document.hidden || document.querySelector("dialog[open]") || lista.contains(document.activeElement)) return;
  try { if (JSON.stringify(await api.listarProyectos()) !== pintada) await cargar(); }
  catch { /* sin conexión un momento */ }
}

async function cargar() {
  lista.setAttribute("aria-busy", "true");
  if (!lista.firstChild) reemplazar(lista, esqueleto());
  try {
    const proyectos = await api.listarProyectos();
    reemplazar(avisoLista);
    pintada = JSON.stringify(proyectos);
    if (!proyectos.length) {
      reemplazar(lista, h("div", { class: "empty" },
        h("p", { class: "empty__text" }, t("Aún no tienes proyectos.")),
        boton(t("Crear el primero"), { onclick: () => $("#btn-nuevo").click() })));
    } else {
      reemplazar(lista, h("ul", { class: "project-list", role: "list" }, proyectos.map(fila)));
    }
  } catch (e) {
    const previo = lista.querySelector(".project-list:not([aria-hidden])");
    reemplazar(avisoLista, aviso("error", mensajeError(e), boton(t("Reintentar"), { clase: "button--quiet", onclick: cargar })));
    if (!previo) reemplazar(lista);
  } finally {
    lista.setAttribute("aria-busy", "false");
  }
}

// Estado del sistema en palabras de la persona. No se muestran nombres de motores, versiones, modelos ni rutas
// internas: no le sirven a quien usa la app y solo describen cómo está hecha por dentro.
function diagnosticoLlm(llm) {
  if (!llm) return null;
  const faltan = llm.models.filter((m) => m.required && !m.installed).length;
  return h("div", null,
    h("h3", { class: "subhead" }, t("Modelo local de escritura")),
    h("p", { class: "status-line" }, icono(llm.connected && !faltan ? "hecha" : "error"),
      !llm.connected ? t("No está activo. Si usas solo tu IA de pago no lo necesitas.")
        : faltan ? t("Está activo, pero falta descargar parte del modelo.") : t("Listo")),
    llm.error ? h("p", { class: "text-soft" }, t("Si el problema sigue, vuelve a abrir la app.")) : null);
}

const vozEstado = { listo: t("Modelo instalado"), no_instalado: t("Modelo pendiente de descarga"),
  instalando: t("Instalación en curso"), error: t("Error del motor de voz") };
const comprobar = $("#btn-comprobar-servicios");

async function cargarSalud() {
  const cont = $("#salud");
  cont.setAttribute("aria-busy", "true");
  comprobar.disabled = true;
  try {
    const [s, voz] = await Promise.all([api.sistema(), api.vozModelo().catch(() => null)]);
    const tools = Object.entries(s.tools || {});
    reemplazar(cont,
      h("p", { class: "status-line" }, icono(s.status === "ok" ? "hecha" : "error"), h("span", null, s.status === "ok" ? t("El servidor responde") : t("El servidor tiene problemas")), h("span", { class: "text-soft" }, frase` · versión ${s.version}`)),
      diagnosticoLlm(s.llm),
      voz && vozEstado[voz.estado] ? h("p", { class: "status-line" },
        `Voz · ${vozEstado[voz.estado]}`) : null,
      h("p", { class: "status-line" }, icono(tools.every(([, activo]) => activo) ? "hecha" : "error"),
        tools.every(([, activo]) => activo) ? t("Escenas y video listos") : t("Falta algún componente de escenas o video")));
  } catch (e) {
    reemplazar(cont, aviso("error", mensajeError(e), boton(t("Reintentar"), { clase: "button--quiet", onclick: cargarSalud })));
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
    reemplazar(el, texto, sinVideos ? botonVerPlanes({ clase: "button--quota" }) : null);
  } catch { el.hidden = true; }
}

comprobar.addEventListener("click", cargarSalud);
window.addEventListener("focus", cargarCuota);
iniciarNuevo();
// Una IA puede estar trabajando por fuera: el botón vuelve a pedir la lista, y al volver a esta ventana se actualiza sola.
$("#btn-refrescar")?.addEventListener("click", async (e) => {
  const b = e.currentTarget;
  b.disabled = true;
  try { await cargar(); anunciar(t("Lista actualizada")); } finally { b.disabled = false; }
});
document.addEventListener("visibilitychange", () => { if (!document.hidden) cargar(); });
cargar();
setInterval(refrescar, 8000);
cargarSalud();
cargarCuota();
