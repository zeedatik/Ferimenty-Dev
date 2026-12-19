import { idiomaApp, t, frase } from "./idioma.js";
// Cuenta (docs/18 DD-1 y DD-13): textos de cuota y plan, el flujo «Iniciar sesión» con código y el botón de planes.
// La app NUNCA pide contraseña ni muestra formularios de pago: la sesión se inicia solo en el navegador del sistema.
import * as api from "./api.js";
import { h, reemplazar, aviso, boton, anunciar } from "./dom.js";
import { mensajeError, esSinConexion } from "./errores.js";

export const MENSAJE_SIN_CONEXION = t("No pudimos conectar con Ferimenty ahora. Puedes continuar sin cuenta y vincularla después.");
const SONDEO_MS = 2000;
const unidad = (n, uno, varios) => (n === 1 ? uno : varios);

export const nombrePlan = (plan) => (plan === "premium" ? "Premium" : t("Gratis"));

function horaLocal(iso) {
  const t = Date.parse(iso);
  return Number.isNaN(t) ? "" : new Date(t).toLocaleTimeString(idiomaApp() === "en" ? "en-US" : "es-MX", { hour: "2-digit", minute: "2-digit" });
}

/** Cuota de hoy en palabras: «Te queda 1 video hoy», «Sin tope». `null` si no hay datos. */
export function textoCuota(cuenta) {
  const c = cuenta && cuenta.cuota;
  if (!c) return null;
  if (c.limite === null || c.limite === undefined) return t("Sin tope");
  const restan = c.restan ?? Math.max(0, c.limite - c.usados);
  if (restan <= 0) return t("Hoy ya usaste tus videos");
  return idiomaApp() === "en" ? `${restan} ${unidad(restan, "video", "videos")} left today` : `${unidad(restan, "Te queda", "Te quedan")} ${restan} ${unidad(restan, "video", "videos")} hoy`;
}

/** Versión corta para junto al botón «Nuevo proyecto»; `null` si no hay tope. */
export function textoCuotaCorto(cuenta) {
  const c = cuenta && cuenta.cuota;
  if (!c || c.limite === null || c.limite === undefined) return null;
  const restan = c.restan ?? Math.max(0, c.limite - c.usados);
  if (restan <= 0) return t("Hoy ya no te quedan videos");
  return idiomaApp() === "en" ? `${restan} ${unidad(restan, "video", "videos")} left today` : `Hoy ${unidad(restan, "te queda", "te quedan")} ${restan} ${unidad(restan, "video", "videos")}`;
}

export function textoRenovacion(cuenta) {
  const hora = cuenta && cuenta.cuota && horaLocal(cuenta.cuota.reinicia_en);
  return hora ? frase`Se renueva a las ${hora}` : null;
}

/** Abre la web oficial (destino: "cuenta" | "planes") en el navegador del sistema. Devuelve `{url, navegador_abierto}`. */
export const abrirWeb = (destino) => api.cuentaAbrirWeb(destino);

/** Enlace de respaldo cuando el servidor no pudo abrir el navegador. Solo https. */
export function enlaceNavegador(url, texto = t("Abrir en tu navegador")) {
  if (typeof url !== "string" || !url.startsWith("https://")) return null;
  return h("a", { class: "button button--quiet", href: url, target: "_blank", rel: "noopener noreferrer" }, texto, h("span", { class: "sr-only" }, " (se abre en tu navegador)"));
}

const deletrear = (codigo) => String(codigo).split("").map((c) => (c === "-" ? "guion" : c)).join(", ");

// El GET del vínculo no trae la URL: se reconstruye con el origen de la cuenta si tiene forma de dominio.
function urlDeActivacion(cuenta, codigo) {
  const o = String((cuenta && cuenta.origen) || "").trim().replace(/\/+$/, "");
  if (!o || !codigo) return null;
  const base = o.startsWith("https://") ? o : /^[a-z0-9.-]+(:\d+)?$/i.test(o) ? `https://${o}` : null;
  return base ? `${base}/activar/?codigo=${encodeURIComponent(codigo)}` : null;
}

/**
 * Flujo «Iniciar sesión»: pide el código al servidor, lo muestra grande, cuenta atrás y sondea cada ~2 s.
 * Devuelve `{nodo, retomar(cuenta), mostrarVinculada(cuenta), destruir()}`.
 * `alVincular(cuenta)` se llama una vez cuando el vínculo termina bien.
 */
export function flujoVinculo({ alVincular, etiqueta = t("Iniciar sesión"), idBoton = "btn-iniciar-sesion" } = {}) {
  const nodo = h("div", { class: "vinculo" });
  let estado = "inicial";
  let datos = null; // {codigo, url, expira_en, navegador_abierto}
  let error = null;
  let correo = null;
  let sondeo = null;
  let reloj = null;
  let sondeando = false;
  let refResta = null;
  let vivo = true;
  let enfocar = true;

  const parar = () => { clearInterval(sondeo); clearInterval(reloj); sondeo = null; reloj = null; };
  const cambiar = (nuevo) => { estado = nuevo; pintar(); };

  function resta() {
    const fin = Date.parse(datos && datos.expira_en);
    return Number.isNaN(fin) ? null : Math.max(0, Math.ceil((fin - Date.now()) / 1000));
  }
  const mmss = (s) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;

  async function sondear() {
    if (sondeando || estado !== "pendiente") return;
    sondeando = true;
    try {
      const v = await api.cuentaVinculo();
      if (!vivo || estado !== "pendiente" || !v) return;
      if (v.estado === "vinculada") {
        parar();
        let cuenta = null;
        try { cuenta = await api.cuenta(); } catch { /* el correo se verá al recargar */ }
        correo = cuenta && cuenta.correo;
        cambiar("vinculada");
        anunciar(correo ? frase`Cuenta vinculada: ${correo}` : t("Cuenta vinculada"));
        if (alVincular) alVincular(cuenta);
      } else if (v.estado === "expirada") { parar(); cambiar("expirada"); anunciar(t("El código venció")); }
      else if (v.estado === "error") { parar(); error = null; cambiar("error"); }
    } catch { /* un fallo momentáneo: se vuelve a intentar en el próximo ciclo */ }
    finally { sondeando = false; }
  }

  function empezarSondeo() {
    parar();
    sondeo = setInterval(sondear, SONDEO_MS);
    reloj = setInterval(() => {
      const s = resta();
      if (s === null) return;
      if (refResta) refResta.textContent = mmss(s);
      if (s <= 0) { parar(); cambiar("expirada"); anunciar(t("El código venció")); }
    }, 1000);
  }

  // Al volver a la ventana (p. ej. tras iniciar sesión en el navegador) se consulta de inmediato.
  const alVolver = () => { if (estado === "pendiente") sondear(); };
  window.addEventListener("focus", alVolver);
  document.addEventListener("visibilitychange", alVolver);

  async function iniciar() {
    error = null;
    cambiar("iniciando");
    try {
      const r = await api.cuentaVincular();
      datos = { codigo: r.codigo, url: r.url, expira_en: r.expira_en, navegador_abierto: r.navegador_abierto !== false };
      cambiar("pendiente");
      empezarSondeo();
      anunciar(frase`Abrimos tu navegador. Tu código es ${deletrear(datos.codigo)}`);
    } catch (e) {
      error = e;
      cambiar(esSinConexion(e) ? "sin_conexion" : "error");
    }
  }

  const btnIniciar = (texto = etiqueta, clase = "") => boton(texto, { id: idBoton, clase, onclick: iniciar });

  function pintar() {
    if (!vivo) return;
    refResta = null;
    if (estado === "inicial") { reemplazar(nodo, btnIniciar()); return; }
    if (estado === "iniciando") { reemplazar(nodo, h("p", { role: "status", class: "text-soft" }, t("Preparando tu inicio de sesión…"))); return; }
    if (estado === "vinculada") {
      reemplazar(nodo, aviso("info", correo ? frase`Cuenta vinculada: ${correo}` : t("Cuenta vinculada")));
      return;
    }
    if (estado === "expirada") {
      reemplazar(nodo, aviso("warn", t("El código venció. Pide uno nuevo y vuelve a intentarlo."), btnIniciar(t("Intentar de nuevo"), "button--quiet")));
      return;
    }
    if (estado === "sin_conexion") {
      reemplazar(nodo, aviso("warn", MENSAJE_SIN_CONEXION, btnIniciar(t("Intentar de nuevo"), "button--quiet")));
      return;
    }
    if (estado === "error") {
      reemplazar(nodo, aviso("error", error ? mensajeError(error) : t("No pudimos terminar de vincular tu cuenta. Inténtalo otra vez."), btnIniciar(t("Intentar de nuevo"), "button--quiet")));
      return;
    }
    // pendiente
    const abrio = datos.navegador_abierto;
    const enlace = typeof datos.url === "string" && datos.url.startsWith("https://")
      ? h("a", { id: "btn-abrir-de-nuevo", class: "button button--quiet", href: datos.url, target: "_blank", rel: "noopener noreferrer" },
        abrio ? t("Abrir de nuevo") : t("Abrir el navegador"), h("span", { class: "sr-only" }, " (se abre en tu navegador)"))
      : null;
    const s = resta();
    refResta = h("strong", { id: "vinculo-resta" }, s === null ? "" : mmss(s));
    const panel = h("div", { class: "vinculo__panel", id: "vinculo-panel", tabindex: "-1" },
      h("p", null, abrio
        ? t("Abrimos tu navegador. Inicia sesión y escribe este código si te lo pide:")
        : t("No pudimos abrir tu navegador solo. Pulsa el botón, inicia sesión y escribe este código si te lo pide:")),
      h("p", { class: "vinculo__codigo", id: "vinculo-codigo" },
        h("span", { "aria-hidden": "true" }, datos.codigo), h("span", { class: "sr-only" }, frase`Tu código es ${deletrear(datos.codigo)}`)),
      s === null ? null : h("p", { class: "text-small text-soft" }, t("El código vence en "), refResta, "."),
      h("div", { class: "row" }, enlace,
        boton(t("Cancelar"), { clase: "button--quiet", id: "btn-vinculo-cancelar", onclick: () => { parar(); cambiar("inicial"); anunciar(t("Inicio de sesión cancelado")); } })),
      h("p", { class: "text-small text-soft" }, t("Esperamos a que termines en el navegador. Esta pantalla se actualiza sola.")));
    reemplazar(nodo, panel);
    if (enfocar) panel.focus();
    enfocar = true;
  }

  pintar();
  return {
    nodo,
    /** Retoma un vínculo que ya estaba en marcha (p. ej. tras recargar la ventana). */
    retomar(cuenta) {
      const v = cuenta && cuenta.vinculo;
      if (!v || v.estado !== "pendiente") return false;
      datos = { codigo: v.codigo, url: urlDeActivacion(cuenta, v.codigo), expira_en: v.expira_en, navegador_abierto: true };
      if (resta() === 0) return false;
      estado = "pendiente";
      enfocar = false;
      pintar();
      empezarSondeo();
      return true;
    },
    mostrarVinculada(cuenta) { correo = cuenta && cuenta.correo; parar(); cambiar("vinculada"); },
    destruir() { vivo = false; parar(); window.removeEventListener("focus", alVolver); document.removeEventListener("visibilitychange", alVolver); },
  };
}

/** Botón «Ver planes»: abre la web en el navegador del sistema; si no se pudo, deja un enlace https de respaldo. */
export function botonVerPlanes({ clase = "button--quiet" } = {}) {
  const caja = h("span", { class: "row" });
  const poner = (...n) => reemplazar(caja, ...n);
  const crear = () => boton(t("Ver planes"), {
    id: "btn-ver-planes",
    clase,
    onclick: async () => {
      try {
        const r = await abrirWeb("planes");
        if (r.navegador_abierto) anunciar(t("Abrimos tu navegador con los planes"));
        else poner(enlaceNavegador(r.url, t("Abrir los planes en tu navegador")));
      } catch { poner(h("span", { class: "text-small" }, MENSAJE_SIN_CONEXION), crear()); }
    },
  });
  poner(crear());
  return caja;
}
