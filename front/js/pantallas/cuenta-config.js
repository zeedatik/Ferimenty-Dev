import { frase, t } from "../nucleo/idioma.js";
// configuracion.html (sección «Tu cuenta»; el resto de la pantalla vive en configuracion.js) (docs/18 DD-1, DD-13). La app nunca pide contraseña ni muestra formularios de pago:
// iniciar sesión, administrar la cuenta y ver planes ocurren en el navegador del sistema.
import * as api from "../nucleo/api.js";
import { $, h, reemplazar, aviso, boton, confirmar, anunciar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { flujoVinculo, abrirWeb, enlaceNavegador, nombrePlan, textoCuota, textoRenovacion, MENSAJE_SIN_CONEXION } from "../nucleo/cuenta.js";

const zona = $("#cuenta-zona");
let flujo = null;
let cuenta = null;
let mensajeWeb = null; // resultado de «Administrar» / «Ver planes» para mostrarlo bajo los botones

function filaDato(titulo, valor) {
  return valor ? [h("dt", null, titulo), h("dd", null, valor)] : [];
}

async function irALaWeb(destino, texto) {
  try {
    const r = await abrirWeb(destino);
    mensajeWeb = r.navegador_abierto
      ? h("p", { role: "status", class: "text-soft" }, frase`Abrimos tu navegador para ${texto}. Cuando termines, vuelve aquí y esta pantalla se actualiza sola.`)
      : h("div", { class: "stack", role: "status" }, h("p", null, t("No pudimos abrir tu navegador solo. Ábrelo desde este botón:")), enlaceNavegador(r.url, t("Abrir en tu navegador")));
  } catch {
    mensajeWeb = aviso("warn", MENSAJE_SIN_CONEXION);
  }
  pintar();
}

async function cerrarSesion() {
  const si = await confirmar({
    titulo: t("Cerrar sesión"),
    texto: t("Dejarás de usar tu cuenta en este equipo. Tus proyectos se quedan aquí y podrás crear 1 video al día sin cuenta. Puedes iniciar sesión de nuevo cuando quieras."),
    aceptar: t("Cerrar sesión"),
  });
  if (!si) return;
  try {
    cuenta = await api.cuentaCerrarSesion();
    mensajeWeb = null;
    pintar();
    anunciar(t("Cerraste la sesión"));
  } catch (e) {
    mensajeWeb = aviso("error", mensajeError(e));
    pintar();
  }
}

function pintar() {
  if (flujo) { flujo.destruir(); flujo = null; }
  zona.setAttribute("aria-busy", "false");
  const c = cuenta;
  const vinculada = c.estado === "vinculada";
  const titulo = vinculada ? frase`Sesión iniciada: ${c.correo || "tu cuenta"}`
    : c.estado === "invitado" ? t("Usas Ferimenty sin cuenta")
      : t("Todavía no iniciaste sesión");
  const cuota = textoCuota(c);
  const renov = c.cuota && c.cuota.limite !== null ? textoRenovacion(c) : null;
  flujo = vinculada ? null : flujoVinculo({
    alVincular: async () => { try { cuenta = await api.cuenta(); } catch { /* se verá al recargar */ } mensajeWeb = null; pintar(); },
  });
  reemplazar(zona,
    c.conexion === "sin_conexion" ? aviso("warn", MENSAJE_SIN_CONEXION) : null,
    h("div", { class: "cuenta__estado" },
      h("p", { class: "status-line", id: "cuenta-titulo" }, titulo),
      h("dl", { class: "facts" },
        ...filaDato("Plan", nombrePlan(c.plan)),
        ...filaDato(t("Videos de hoy"), cuota),
        ...filaDato(t("Renovación"), renov))),
    vinculada ? null : h("p", { class: "text-soft" }, "Sin cuenta puedes crear 1 video al día; con una cuenta, 4 al día, y con un plan de pago, sin tope. Al iniciar sesión abrimos tu navegador: tus datos se escriben ahí, nunca en esta ventana."),
    flujo ? flujo.nodo : null,
    h("div", { class: "cuenta__acciones" },
      vinculada ? boton(t("Administrar mi cuenta"), { id: "btn-administrar", onclick: () => irALaWeb("cuenta", "administrar tu cuenta") }) : null,
      boton(t("Ver planes"), { id: "btn-planes", clase: "button--quiet", onclick: () => irALaWeb("planes", "ver los planes") }),
      vinculada ? boton(t("Cerrar sesión"), { id: "btn-cerrar-sesion", clase: "button--quiet", onclick: cerrarSesion }) : null),
    mensajeWeb);
  if (flujo) flujo.retomar(c);
}

async function cargar() {
  try {
    cuenta = await api.cuenta();
    pintar();
  } catch {
    zona.setAttribute("aria-busy", "false");
    reemplazar(zona, aviso("warn", MENSAJE_SIN_CONEXION, boton(t("Reintentar"), { clase: "button--quiet", onclick: cargar })));
  }
}

// Al volver a la ventana (p. ej. tras cambiar de plan en el navegador) se refresca sin molestar si hay un código en pantalla.
async function alVolver() {
  if (document.hidden || !cuenta || (flujo && $("#vinculo-panel"))) return;
  try { cuenta = await api.cuenta(); pintar(); } catch { /* se queda lo que había */ }
}
window.addEventListener("focus", alVolver);
cargar();
