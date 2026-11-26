// Prompt de la imagen de una escena (contrato v9): ver y editar la dirección que recibió el autor,
// validarla (los hallazgos son avisos, nunca impiden regenerar) y regenerar SOLO esa imagen.
import * as api from "../nucleo/api.js";
import { h, icono, reemplazar, boton, aviso, anunciar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";

const TAMANOS = { small: "Pequeño", medium: "Mediano", large: "Grande" };
const NOTA_MAX = 400;
const IMAGEN_MAX = 600;
const KIND = { outfit: "atuendo", pose: "pose", prop: "objeto", cast: "personaje", bg: "fondo" };

const campo = (id, etiqueta, control, ayuda) =>
  h("div", { class: "field" }, h("label", { for: id }, etiqueta), control, ayuda ? h("p", { class: "field__help" }, ayuda) : null);

/** Borrador inicial: la dirección vigente o, si la escena no tiene, uno armado con lo que hay. */
function borrador(vista) {
  const d = vista.direction;
  if (d) return { ...d, cast: (d.cast || []).map((c) => ({ ...c })), props: [...(d.props || [])] };
  const titulo = vista.spec?.title?.text || "";
  return { action: "", focal_point: "", composition: "", title: titulo, cast: [], props: [] };
}

const ES_SIMBOLO = /^ic-[a-z0-9-]+$/;
const etiquetaDe = (texto) => texto.replace(/\s*@(?:ic-[a-z0-9-]+|dibujo)\s*$/, "").trim();
const COMO = { lexico: "palabras clave", embedding: "significado" };

/** Fija el símbolo `id` para el elemento `etiqueta` dentro de la línea del prompt de la imagen. */
export function fijarSimbolo(linea, etiqueta, id) {
  const esc = etiqueta.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const re = new RegExp(`(${esc})(\\s*@(?:ic-[a-z0-9-]+|dibujo))?(?=\\s*[,.]|\\s*$)`);
  return re.test(linea) ? linea.replace(re, `$1 @${id}`) : linea;
}

/** Panel para elegir otro símbolo de la biblioteca: busca por palabra y devuelve el id elegido. */
function panelSimbolos(e, alElegir) {
  const q = h("input", { type: "text", maxlength: 60, "aria-label": `Buscar un símbolo para «${etiquetaDe(e.text)}»` });
  q.value = etiquetaDe(e.text);
  const lista = h("ul", { role: "list", class: "simbolos" });
  const buscar = async () => {
    let r;
    try { r = await api.bibliotecaBuscar(q.value.trim() || etiquetaDe(e.text), 8); } catch (x) { return reemplazar(lista, h("li", null, mensajeError(x))); }
    const s = r.simbolos || [];
    reemplazar(lista, s.length ? s.map((x) => h("li", null,
      h("button", { type: "button", class: "simbolo", onclick: () => alElegir(e, x.id), "aria-label": `Usar ${x.label}` },
        h("img", { src: api.bibliotecaSvgUrl(x.id), alt: "", width: 40, height: 40, class: "simbolo__img" }), h("span", null, x.label))))
      : [h("li", { class: "text-soft" }, "Sin coincidencias: prueba con otra palabra.")]);
  };
  q.addEventListener("keydown", (ev) => { if (ev.key === "Enter") { ev.preventDefault(); buscar(); } });
  const alt = (e.alternatives || []).filter((id) => ES_SIMBOLO.test(id));
  if (alt.length) reemplazar(lista, alt.map((id) => h("li", null,
    h("button", { type: "button", class: "simbolo", onclick: () => alElegir(e, id), "aria-label": `Usar ${id.slice(3).replace(/-/g, " ")}` },
      h("img", { src: api.bibliotecaSvgUrl(id), alt: "", width: 40, height: 40, class: "simbolo__img" }), h("span", null, id.slice(3).replace(/-/g, " "))))));
  return h("div", { class: "simbolos__panel" }, h("div", { class: "field" }, h("label", null, "Buscar otro símbolo"), q),
    boton("Buscar", { clase: "button--quiet", onclick: buscar }), lista);
}

/** «Lo que se dibujará»: cada elemento obligatorio y el símbolo al que Rust lo resolvió (catálogo propio o biblioteca). */
function pintarResuelto(cont, va, { bloqueado, alElegir } = {}) {
  const r = va?.resolved || [];
  if (!r.length) return reemplazar(cont);
  const fila = (e) => {
    const lib = ES_SIMBOLO.test(e.id || "");
    const abierto = h("div", { class: "simbolos__abierto" });
    const cambiar = !bloqueado && alElegir
      ? boton(lib ? "Cambiar el símbolo" : "Elegir un símbolo", { clase: "button--quiet", onclick: () => reemplazar(abierto, abierto.firstChild ? null : panelSimbolos(e, alElegir)) })
      : null;
    if (!e.kind) {
      return h("li", { class: "issue issue--warn" }, icono("aviso"), h("div", null,
        h("p", null, `${etiquetaDe(e.text)}: ${e.via === "drawing" ? "dibujo libre pedido" : "fuera de la biblioteca. El modelo local puede intentar dibujarlo."}`), cambiar, abierto));
    }
    const origen = e.via === "user" ? "elegido por ti" : lib ? `biblioteca, por ${COMO[e.how] || "palabras clave"}${e.score != null ? " " + e.score + " %" : ""}` : KIND[e.kind] || e.kind;
    return h("li", { class: "issue" }, lib ? h("img", { src: api.bibliotecaSvgUrl(e.id), alt: "", width: 40, height: 40, class: "simbolo__img" }) : icono("hecha"),
      h("div", null, h("p", null, `${etiquetaDe(e.text)} → `, h("span", { class: "mono" }, e.id), ` (${origen})`), cambiar, abierto));
  };
  reemplazar(cont, h("div", { class: "resuelto" },
    h("h4", { class: "subhead" }, "Lo que se dibujará"),
    h("ul", { role: "list", class: "issues" }, r.map(fila))));
}

function pintarAvisos(cont, avisos) {
  if (!avisos?.length) return reemplazar(cont, h("p", { class: "status-line", role: "status" }, icono("hecha"), h("span", null, "Sin avisos: la dirección cumple las reglas del validador.")));
  reemplazar(cont, h("div", { role: "status" },
    h("h4", { class: "subhead" }, `${avisos.length} aviso${avisos.length === 1 ? "" : "s"} (no impiden regenerar)`),
    h("ul", { role: "list", class: "issues" }, avisos.map((i) => h("li", { class: "issue issue--warn" }, icono("aviso"),
      h("div", null, h("p", null, h("strong", null, i.code), h("span", { class: "mono" }, i.path ? " " + i.path : ""), " · ", i.message),
        i.hint ? h("p", { class: "text-small text-soft" }, "Sugerencia: " + i.hint) : null))))));
}

/**
 * seccionPrompt({ id, beat, bloqueado, alRegenerar(job_id), alVista(vista) })
 * `alVista` recibe la vista cargada (revisiones) para que el editor pinte las versiones.
 */
export function seccionPrompt({ id, beat, bloqueado, alRegenerar, alVista }) {
  const cont = h("div", { class: "prompt__body" }, h("p", { class: "text-soft", role: "status" }, "Cargando el prompt..."));
  const det = h("details", { class: "prompt", open: true }, h("summary", null, "Prompt de la imagen"), cont);

  async function cargar() {
    let vista;
    try { vista = await api.obtenerPrompt(id, beat.id); }
    catch (e) { return reemplazar(cont, aviso("error", mensajeError(e))); }
    alVista?.(vista);
    const d = borrador(vista);
    const f = {
      title: h("input", { id: "pr-titulo", type: "text", maxlength: 120, disabled: bloqueado }),
      action: h("textarea", { id: "pr-accion", rows: 2, maxlength: 600, disabled: bloqueado }),
      focal: h("textarea", { id: "pr-foco", rows: 2, maxlength: 600, disabled: bloqueado }),
      comp: h("textarea", { id: "pr-composicion", rows: 2, maxlength: 600, disabled: bloqueado }),
      emphasis: h("input", { id: "pr-jerarquia", type: "text", maxlength: 600, disabled: bloqueado }),
      mood: h("input", { id: "pr-tono", type: "text", maxlength: 600, disabled: bloqueado }),
      data: h("input", { id: "pr-dato", type: "text", maxlength: 300, disabled: bloqueado }),
      props: h("input", { id: "pr-props", type: "text", maxlength: 300, disabled: bloqueado }),
      note: h("textarea", { id: "pr-nota", rows: 3, maxlength: NOTA_MAX, disabled: bloqueado }),
      imagen: h("textarea", { id: "pr-imagen", rows: 3, maxlength: IMAGEN_MAX, disabled: bloqueado }),
    };
    f.imagen.value = vista.image_prompt || "";
    const resuelto = h("div", { class: "prompt__resuelto", "aria-live": "polite" });
    const elegir = (e, id) => {
      f.imagen.value = fijarSimbolo(f.imagen.value, etiquetaDe(e.text), id);
      document.getElementById("btn-pr-validar")?.click();
    };
    const opcionesResuelto = { bloqueado, alElegir: elegir };
    pintarResuelto(resuelto, d.visual_action, opcionesResuelto);
    f.title.value = d.title || ""; f.action.value = d.action; f.focal.value = d.focal_point; f.comp.value = d.composition;
    f.emphasis.value = d.emphasis || ""; f.mood.value = d.mood || ""; f.data.value = d.data_point || "";
    f.props.value = (d.props || []).join(", "); f.note.value = d.user_note || "";

    const filasCast = h("div", { class: "cast-rows" });
    const pintarCast = () => reemplazar(filasCast, d.cast.map((c, i) => {
      const who = h("input", { type: "text", maxlength: 80, "aria-label": `Personaje ${i + 1}`, disabled: bloqueado }); who.value = c.who;
      const intent = h("input", { type: "text", maxlength: 300, "aria-label": `Qué hace el personaje ${i + 1}`, disabled: bloqueado }); intent.value = c.intent;
      const size = h("select", { "aria-label": `Tamaño del personaje ${i + 1}`, disabled: bloqueado }, Object.entries(TAMANOS).map(([v, t]) => h("option", { value: v, selected: c.size === v }, t)));
      who.addEventListener("input", () => { c.who = who.value; });
      intent.addEventListener("input", () => { c.intent = intent.value; });
      size.addEventListener("change", () => { c.size = size.value; });
      return h("div", { class: "cast-row" }, who, intent, size,
        boton("Quitar", { clase: "button--quiet", ic: "borrar", disabled: bloqueado, "aria-label": `Quitar el personaje ${i + 1}`, onclick: () => { d.cast.splice(i, 1); pintarCast(); } }));
    }));
    pintarCast();

    const leer = () => {
      const tx = (el) => el.value.trim();
      const dir = { action: tx(f.action), focal_point: tx(f.focal), composition: tx(f.comp) };
      if (tx(f.title)) dir.title = tx(f.title);
      const cast = d.cast.filter((c) => c.who.trim()).map((c) => ({ who: c.who.trim(), intent: (c.intent || "").trim() || "de frente", size: c.size }));
      if (cast.length) dir.cast = cast;
      const props = tx(f.props).split(",").map((x) => x.trim()).filter(Boolean);
      if (props.length) dir.props = props;
      if (tx(f.emphasis)) dir.emphasis = tx(f.emphasis);
      if (tx(f.data)) dir.data_point = tx(f.data);
      if (tx(f.mood)) dir.mood = tx(f.mood);
      if (tx(f.note)) dir.user_note = tx(f.note).slice(0, NOTA_MAX);
      // El prompt de la imagen (contrato v10) viaja como una línea; Rust la convierte en campos.
      if (tx(f.imagen)) dir.visual_action = { ...(d.visual_action || {}), prompt: tx(f.imagen) };
      return dir;
    };
    const avisos = h("div", { class: "prompt__avisos" });
    const errores = h("div", { role: "alert" });
    const previo = h("pre", { class: "code prompt__texto", tabindex: "0", "aria-label": "Prompt completo que recibe el autor de la escena" });
    previo.textContent = vista.author_prompt || "Esta escena todavía no tiene dirección: al regenerar con tu prompt se creará.";
    const ocupar = async (btn, texto, fn) => {
      const orig = btn.querySelector("span").textContent;
      btn.disabled = true; btn.querySelector("span").textContent = texto;
      reemplazar(errores);
      try { await fn(); } catch (e) { reemplazar(errores, aviso("error", mensajeError(e))); }
      finally { btn.disabled = bloqueado; btn.querySelector("span").textContent = orig; }
    };
    const bValidar = boton("Validar el prompt", { id: "btn-pr-validar", clase: "button--quiet", disabled: bloqueado, onclick: () => ocupar(bValidar, "Validando...", async () => {
      const r = await api.validarPrompt(id, beat.id, leer());
      if (r.image_prompt) f.imagen.value = r.image_prompt;
      if (r.direction?.visual_action) { d.visual_action = r.direction.visual_action; pintarResuelto(resuelto, d.visual_action, opcionesResuelto); }
      pintarAvisos(avisos, r.warnings);
      previo.textContent = r.author_prompt;
      anunciar(r.warnings.length ? `${r.warnings.length} avisos, puedes regenerar igual` : "Prompt sin avisos");
    }) });
    const bRegenerar = boton("Regenerar solo la imagen con este prompt", { id: "btn-pr-regenerar", ic: "refrescar", disabled: bloqueado, onclick: () => ocupar(bRegenerar, "Lanzando...", async () => {
      const r = await api.regenerarConPrompt(id, beat.id, leer());
      pintarAvisos(avisos, r.warnings);
      anunciar("Regenerando la imagen de la escena. Las demás no cambian.");
      alRegenerar?.(r.job_id);
    }) });

    reemplazar(cont,
      vista.direction_stale ? aviso("info", "La dirección se escribió con otro contexto (narración, memoria, tono o estilo cambiaron). Puedes editarla y regenerar.") : null,
      !vista.direction ? aviso("info", vista.scene_authoring === "single"
        ? "Este proyecto usa autoría en una etapa: no hay director de escena, así que no existe un prompt guardado de esta imagen (la spec de abajo es lo que se dibujó). Puedes escribir tú una dirección y regenerar solo esta imagen con el autor de dos etapas; para que las próximas escenas también tengan prompt editable, cambia el proyecto a dos etapas."
        : "Esta escena no tiene dirección guardada (se creó con una spec propia). Escribe una y se usará para regenerar la imagen.") : null,
      h("p", { class: "field__help" }, "Es la dirección que recibe el autor de la escena. Al regenerar solo se rehace esta imagen; la anterior queda en «Versiones» y puedes volver a ella."),
      campo("pr-imagen", "Prompt de la imagen (qué debe verse)", f.imagen, "Ejemplo: «Cítara: vibrar. Mostrar: cítara @dibujo.» Usa @dibujo para pedir dibujo libre aunque haya un símbolo en la biblioteca."),
      resuelto,
      campo("pr-titulo", "Título en pantalla", f.title, "Hasta 7 palabras. Se imprime tal cual, en mayúsculas."),
      campo("pr-accion", "Qué se ve (acción)", f.action),
      campo("pr-foco", "Punto focal", f.focal),
      campo("pr-composicion", "Composición", f.comp),
      h("fieldset", { class: "field fieldset" }, h("legend", null, "Personajes"), filasCast,
        boton("Añadir personaje", { clase: "button--quiet", ic: "mas", disabled: bloqueado, onclick: () => { d.cast.push({ who: "", intent: "", size: "medium" }); pintarCast(); } })),
      campo("pr-props", "Objetos (ids del catálogo, separados por comas)", f.props),
      campo("pr-jerarquia", "Jerarquía (qué se lee primero)", f.emphasis),
      campo("pr-dato", "Dato o cifra destacada", f.data),
      campo("pr-tono", "Tono y estilo", f.mood),
      campo("pr-nota", "Tu indicación para el autor (opcional)", f.note, `Texto libre, hasta ${NOTA_MAX} caracteres. Describe la silueta y los rasgos visibles de cualquier elemento nuevo.`),
      errores,
      h("div", { class: "row" }, bValidar, bRegenerar),
      avisos,
      h("details", { class: "prompt__crudo" }, h("summary", null, "Prompt completo que recibe el autor (solo lectura)"), previo),
      vista.warnings?.length ? h("ul", null, vista.warnings.map((w) => h("li", { class: "text-small text-soft" }, w.message))) : null);
  }
  cargar();
  return det;
}
