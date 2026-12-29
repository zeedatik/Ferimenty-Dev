import { guardarIdioma, idiomaApp, t, frase } from "../nucleo/idioma.js";
// configuracion.html: vincular la IA de pago, ver el modelo local, la voz y los documentos legales.
import * as api from "../nucleo/api.js";
import { $, h, reemplazar, aviso, boton, anunciar, confirmar, dialogo } from "../nucleo/dom.js";
import { iniciarPanelVoz } from "./voz-panel.js";
import { mensajeError } from "../nucleo/errores.js";
import { bloqueManual } from "../nucleo/conexion-ia.js";

const ESTADOS_IA = {
  conectado: t("Conectado"),
  sin_conectar: t("Encontrada, sin conectar"),
  distinto: t("Ya tiene otra configuración con este nombre"),
  no_instalado: t("No la encontramos en este equipo"),
  error: t("No pudimos leer su configuración"),
  manual: t("Hay que agregarlo a mano"),
};
const manuales = new Map();
const reiniciar = new Set();

async function pintarIa() {
  const cont = $("#ia");
  cont.setAttribute("aria-busy", "true");
  try {
    const { clientes } = await api.arranqueEstadoIa();
    const filas = clientes.map((c) => {
      const accion = c.estado === "sin_conectar" ? boton(t("Conectar"), { onclick: () => conectar(c, false) })
        : c.estado === "distinto" ? boton(t("Reemplazar la conexión anterior"), { onclick: () => conectar(c, true) })
        : c.estado === "manual" ? boton(t("Ver cómo agregarlo"), { clase: "button--quiet", onclick: () => conectar(c, false) })
        : c.estado === "error" ? boton(t("Reintentar"), { clase: "button--quiet", onclick: () => conectar(c, false) })
        : null;
      return h("li", { class: "config-fila" },
        h("div", null, h("strong", null, c.cliente), h("p", { class: "text-small text-soft" }, ESTADOS_IA[c.estado] || c.estado)),
        accion);
    });
    reemplazar(cont,
      h("ul", { class: "config-lista", role: "list" }, ...filas),
      ...[...manuales.values()].map(bloqueManual),
      reiniciar.size ? aviso("info", frase`Reinicia ${[...reiniciar].join(" y ")} para que reconozca la conexión.`) : null,
      clientes.every((c) => c.estado === "no_instalado")
        ? aviso("warn", t("No encontramos Codex, Claude Code, Claude Desktop, OpenCode ni OpenClaw en este equipo. Instala el que uses y vuelve aquí.")) : null);
  } catch (e) {
    reemplazar(cont, aviso("error", mensajeError(e), boton(t("Reintentar"), { clase: "button--quiet", onclick: pintarIa })));
  } finally {
    cont.setAttribute("aria-busy", "false");
  }
}

async function conectar(c, reemplazo) {
  try {
    const r = await api.arranqueConectarIa(c.id, reemplazo);
    (r.reiniciar || []).forEach((x) => reiniciar.add(x));
    const manual = (r.resultados || []).find((x) => x.bloque);
    if (manual) manuales.set(c.id, manual);
    else manuales.delete(c.id);
    if (!manual) anunciar(`${c.cliente}: listo`);
  } catch (e) {
    reemplazar($("#ia"), aviso("error", mensajeError(e), boton(t("Reintentar"), { clase: "button--quiet", onclick: pintarIa })));
    return;
  }
  await pintarIa();
}

// Modelos que la persona ya tiene instalados (Ollama, LM Studio, llama.cpp, Jan…): se reconocen solos o se indica el servidor.
const esOllama = (nombre) => /ollama/i.test(nombre || "");
const REINICIAR = t("Cierra Ferimenty con Cmd+Q y ábrela de nuevo para que use este modelo.");
let avisoModelo = null;

async function elegirModelo(adapter, url, modelo) {
  try {
    await api.modeloLocalElegir(adapter, url, modelo);
    avisoModelo = aviso("info", frase`Listo: escribirá con «${modelo}». ${REINICIAR}`);
    anunciar(t("Modelo local elegido"));
  } catch (x) { avisoModelo = aviso("error", mensajeError(x)); }
  pintarMisModelos();
}

async function pintarMisModelos() {
  const cont = $("#mis-modelos");
  cont.setAttribute("aria-busy", "true");
  try {
    const r = await api.modeloLocalEstado();
    const nodos = [];
    if (avisoModelo) nodos.push(avisoModelo);
    if (r.actual) {
      nodos.push(h("p", { class: "status-line" }, frase`Ahora escribe con «${r.actual.model}» (${r.actual.base_url}).`),
        boton(t("Volver al modelo de Ferimenty"), { clase: "button--quiet", onclick: async () => {
          try { await api.modeloLocalQuitar(); avisoModelo = aviso("info", `Listo. ${REINICIAR}`); } catch (x) { avisoModelo = aviso("error", mensajeError(x)); }
          pintarMisModelos();
        } }));
    }
    const con = (r.servidores || []).filter((x) => x.modelos.length);
    if (con.length) {
      nodos.push(h("h3", { class: "subhead" }, t("Modelos que ya tienes en este equipo")));
      for (const sv of con) {
        nodos.push(h("p", { class: "text-small text-soft" }, `${sv.nombre} · ${sv.url}`),
          h("ul", { class: "config-lista", role: "list" }, ...sv.modelos.map((m) => h("li", { class: "config-fila" },
            h("strong", null, m),
            boton(t("Usar para escribir"), { clase: "button--quiet", onclick: () => elegirModelo(esOllama(sv.nombre) ? "ollama" : "openai", sv.url, m) })))));
      }
    } else {
      nodos.push(h("p", { class: "text-soft" }, t("No encontramos modelos abiertos en este equipo. Abre Ollama, LM Studio u otro programa de modelos y pulsa «Buscar de nuevo», o indica su dirección abajo.")));
    }
    nodos.push(boton(t("Buscar de nuevo"), { clase: "button--quiet", onclick: pintarMisModelos }), formularioServidor());
    reemplazar(cont, ...nodos);
  } catch (x) {
    reemplazar(cont, aviso("error", mensajeError(x), boton(t("Reintentar"), { clase: "button--quiet", onclick: pintarMisModelos })));
  } finally {
    cont.setAttribute("aria-busy", "false");
  }
}

function formularioServidor() {
  const url = h("input", { id: "srv-url", class: "input", type: "url", placeholder: "http://127.0.0.1:1234", autocomplete: "off" });
  const modelo = h("input", { id: "srv-modelo", class: "input", type: "text", placeholder: "nombre exacto del modelo", autocomplete: "off" });
  const tipo = h("select", { id: "srv-tipo", class: "input" },
    h("option", { value: "openai" }, "LM Studio, llama.cpp, Jan u otro compatible con OpenAI"),
    h("option", { value: "ollama" }, "Ollama"));
  return h("details", { class: "advanced" },
    h("summary", null, t("Indicar un servidor de modelos a mano")),
    h("div", { class: "stack" },
      h("p", { class: "text-small text-soft" }, "Para un servidor que no apareció arriba. Debe ser de este equipo (http://127.0.0.1…) o una dirección https://."),
      h("label", { for: "srv-tipo" }, t("Tipo de servidor")), tipo,
      h("label", { for: "srv-url" }, t("Dirección")), url,
      h("label", { for: "srv-modelo" }, t("Modelo")), modelo,
      boton(t("Comprobar y usar"), { onclick: () => elegirModelo(tipo.value, url.value, modelo.value) })));
}

const tam = (b) => (b >= 1024 ** 3 ? (b / 1024 ** 3).toFixed(1).replace(".", ",") + " GB" : Math.round(b / 1024 ** 2) + " MB");
let vigia = null;

async function pintarModelo() {
  const cont = $("#modelo");
  cont.setAttribute("aria-busy", "true");
  try {
    const e = await api.arranque();
    const m = e.modelo_local;
    const nodos = [];
    if (m.estado === "listo") nodos.push(h("p", { class: "status-line" }, t("El modelo local está listo.")));
    else if (m.estado === "instalando") {
      nodos.push(h("p", { role: "status" }, frase`Descargando el modelo… ${tam(m.bytes_hechos || 0)} de ${tam(m.bytes_total || 0)}`),
        boton(t("Cancelar la descarga"), { clase: "button--quiet", onclick: async () => { await api.arranqueCancelarModelo().catch(() => {}); pintarModelo(); } }));
    } else {
      if (m.estado === "omitido") nodos.push(h("p", { class: "text-soft" }, t("Elegiste usar solo tu IA de pago.")));
      if (m.estado === "error") nodos.push(aviso("error", t("No se pudo descargar el modelo. Puedes reintentar.")));
      if (m.ollama === "no_instalado") {
        nodos.push(h("p", null, t("Para usar un modelo local necesitas Ollama, un programa gratuito que lo ejecuta. Instálalo desde su página oficial y vuelve aquí.")),
          h("a", { class: "button", href: "https://ollama.com/download", target: "_blank", rel: "noopener noreferrer" }, t("Instalar Ollama (abre su página oficial)")));
      } else {
        nodos.push(boton(t("Descargar el modelo recomendado"), { onclick: async () => {
          try { await api.arranqueInstalarModelo(); anunciar(t("Empezó la descarga del modelo")); } catch (x) { reemplazar(cont, aviso("error", mensajeError(x))); return; }
          pintarModelo();
        } }));
      }
    }
    reemplazar(cont, ...nodos);
    clearTimeout(vigia);
    if (m.estado === "instalando") vigia = setTimeout(pintarModelo, 2000);
  } catch (x) {
    reemplazar(cont, aviso("error", mensajeError(x), boton(t("Reintentar"), { clase: "button--quiet", onclick: pintarModelo })));
  } finally {
    cont.setAttribute("aria-busy", "false");
  }
}

// ---- Mis estilos de dibujo ----
const LIMITE_IMAGENES = 4;

async function pintarEstilos() {
  const cont = $("#estilos");
  cont.setAttribute("aria-busy", "true");
  try {
    const { estilos } = await api.estilos();
    reemplazar(cont,
      estilos.length ? h("div", { class: "stack" }, ...estilos.map(tarjetaEstilo)) : h("p", { class: "text-soft" }, t("Todavía no guardaste ningún estilo.")),
      formularioEstilo());
  } catch (x) {
    reemplazar(cont, aviso("error", mensajeError(x), boton(t("Reintentar"), { clase: "button--quiet", onclick: pintarEstilos })));
  } finally {
    cont.setAttribute("aria-busy", "false");
  }
}

function tarjetaEstilo(e) {
  const error = h("div", { "aria-live": "polite" });
  const subir = h("input", { type: "file", accept: "image/png,image/jpeg,image/webp", id: `est-img-${e.id}`, multiple: true });
  subir.addEventListener("change", async () => {
    const lleno = e.imagenes.length;
    const archivos = [...subir.files].slice(0, Math.max(0, LIMITE_IMAGENES - lleno));
    try { for (const a of archivos) await api.estiloSubirImagen(e.id, a); } catch (x) { reemplazar(error, aviso("error", mensajeError(x))); return; }
    pintarEstilos();
  });
  return h("section", { class: "config-fila config-estilo", "aria-label": e.nombre },
    h("div", { class: "stack" },
      h("strong", null, e.nombre),
      e.descripcion ? h("p", { class: "text-small text-soft" }, e.descripcion) : null,
      h("div", { class: "row" }, ...e.imagenes.map((im) => h("figure", { class: "config-miniatura" },
        h("img", { src: api.estiloImagenUrl(e.id, im.id), alt: frase`Referencia de ${e.nombre}`, loading: "lazy" }),
        boton(t("Quitar"), { clase: "button--quiet", onclick: async () => { try { await api.estiloQuitarImagen(e.id, im.id); } catch (x) { reemplazar(error, aviso("error", mensajeError(x))); return; } pintarEstilos(); } })))),
      e.imagenes.length < LIMITE_IMAGENES
        ? h("div", { class: "field" }, h("label", { for: subir.id }, frase`Añadir imágenes (${e.imagenes.length} de ${LIMITE_IMAGENES}; PNG, JPEG o WebP, hasta 5 MB)`), subir)
        : h("p", { class: "text-small text-soft" }, t("Ya tiene las 4 imágenes.")),
      error),
    h("div", { class: "row" },
      boton(t("Editar"), { clase: "button--quiet", onclick: () => editarEstilo(e) }),
      boton(t("Borrar"), { clase: "button--quiet", ic: "borrar", onclick: async () => {
        if (!(await confirmar({ titulo: t("Borrar este estilo"), texto: frase`«${e.nombre}» y sus imágenes se borran de este equipo.`, aceptar: t("Borrar") }))) return;
        try { await api.estiloBorrar(e.id); anunciar(t("Estilo borrado")); } catch (x) { reemplazar(error, aviso("error", mensajeError(x))); return; }
        pintarEstilos();
      } })));
}

function camposEstilo(e) {
  const nombre = h("input", { type: "text", id: "est-nombre", maxlength: "60", autocomplete: "off", placeholder: t("Mi estilo"), value: e?.nombre || "" });
  const desc = h("textarea", { id: "est-desc", rows: "4", maxlength: "800", placeholder: t("Cómo se ve: trazo, colores, personajes, luz, qué evitar…") });
  desc.value = e?.descripcion || "";
  return { nombre, desc };
}

function formularioEstilo() {
  const { nombre, desc } = camposEstilo();
  const salida = h("div", { "aria-live": "polite" });
  return h("details", { class: "advanced" },
    h("summary", null, t("Guardar un estilo nuevo")),
    h("div", { class: "stack" },
      h("div", { class: "field" }, h("label", { for: "est-nombre" }, t("Nombre")), nombre),
      h("div", { class: "field" }, h("label", { for: "est-desc" }, t("Descripción (hasta 800 caracteres)")), desc),
      boton(t("Guardar estilo"), { onclick: async () => {
        try { await api.estiloCrear(nombre.value, desc.value); anunciar(t("Estilo guardado")); } catch (x) { reemplazar(salida, aviso("error", mensajeError(x))); return; }
        pintarEstilos();
      } }),
      h("p", { class: "text-small text-soft" }, t("Después de guardarlo podrás añadirle imágenes de referencia.")),
      salida));
}

function editarEstilo(e) {
  const { nombre, desc } = camposEstilo(e);
  const salida = h("div", { "aria-live": "polite" });
  const cuerpo = h("div", { class: "stack" },
    h("div", { class: "field" }, h("label", { for: "est-nombre" }, t("Nombre")), nombre),
    h("div", { class: "field" }, h("label", { for: "est-desc" }, t("Descripción (hasta 800 caracteres)")), desc),
    salida,
    h("div", { class: "row dialog__actions" },
      boton(t("Guardar"), { onclick: async () => {
        try { await api.estiloEditar(e.id, nombre.value, desc.value); } catch (x) { reemplazar(salida, aviso("error", mensajeError(x))); return; }
        dlg.close();
        anunciar(t("Estilo actualizado"));
        pintarEstilos();
      } }),
      boton(t("Cancelar"), { clase: "button--quiet", onclick: () => dlg.close() })));
  const dlg = dialogo(t("Editar estilo"), cuerpo);
}

function pintarLegal() {
  const enlace = (nombre, url) => h("li", null, h("a", { class: "text-link", href: url }, nombre));
  if (idiomaApp() === "en") {
    reemplazar($("#legal"),
      h("ul", { role: "list" },
        enlace("User agreement", "/legal/en/user-agreement.html"),
        enlace("Terms and conditions", "/legal/en/terms-and-conditions.html"),
        enlace("Privacy notice", "/legal/en/privacy-notice.html"),
        enlace("Third-party notices", "/legal/en/third-party-notices.html")),
      enlace("Documentos legales en español", "/legal/"));
    return;
  }
  reemplazar($("#legal"),
    h("ul", { role: "list" },
      enlace(t("Acuerdo de usuario"), "/legal/acuerdo-de-usuario.html"),
      enlace(t("Términos y condiciones"), "/legal/terminos-y-condiciones.html"),
      enlace(t("Aviso de privacidad"), "/legal/aviso-de-privacidad.html"),
      enlace(t("Avisos de terceros"), "/legal/avisos-de-terceros.html")),
    h("p", { class: "text-small text-soft" }, t("También en inglés: "), h("a", { class: "text-link", href: "/legal/en/", hreflang: "en", lang: "en" }, "Legal documents (English)")));
}

pintarIa();
pintarMisModelos();
pintarModelo();
iniciarPanelVoz();
pintarEstilos();
pintarLegal();

const idiomaSelect = $("#idioma-app");
idiomaSelect.value = idiomaApp();
idiomaSelect.addEventListener("change", async () => {
  idiomaSelect.disabled = true;
  try {
    await guardarIdioma(idiomaSelect.value);
  } catch {
    idiomaSelect.value = idiomaApp();
    idiomaSelect.disabled = false;
    $("#idioma-estado").textContent = t("No se pudo guardar el idioma. Inténtalo de nuevo.");
  }
});
