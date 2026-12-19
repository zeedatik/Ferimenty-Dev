import { idiomaInterfaz, idiomaInterfazGuardar } from "./api.js";
import { textosIngles } from "./textos-en.js";

// La preferencia vive en la carpeta de datos: el puerto loopback cambia al reabrir la app.
const esNavegador = typeof document !== "undefined";
let idioma = "es";
if (esNavegador) {
  try {
    if ((await idiomaInterfaz()).idioma === "en") idioma = "en";
  } catch { /* Si la API no está disponible, se usa el texto original. */ }
}

export const idiomaApp = () => idioma;
export const lengua = (codigo) => String(codigo || "").toLowerCase().split(/[-_]/)[0];
export const t = (texto, ingles) => idioma === "en"
  ? (ingles ?? (Object.hasOwn(textosIngles, texto) ? textosIngles[texto] : texto))
  : texto;

export async function guardarIdioma(nuevo) {
  await idiomaInterfazGuardar(nuevo);
  location.reload();
}

function traducirDocumento() {
  document.documentElement.lang = idioma;
  if (idioma !== "en") return;
  document.title = t(document.title);
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let nodo; (nodo = walker.nextNode());) {
    if (nodo.parentElement.closest("script, style, [translate=no]")) continue;
    // Los textos estáticos se localizan una vez, antes de que se pinten proyectos y datos.
    const original = nodo.data.trim().replace(/\s+/g, " ");
    const traduccion = t(original);
    if (original !== traduccion) nodo.data = nodo.data.replace(/\S[\s\S]*\S|\S/, traduccion);
  }
  for (const nodo of document.querySelectorAll("[aria-label], [title], [placeholder], meta[name=description]")) {
    for (const attr of ["aria-label", "title", "placeholder", "content"]) {
      if (nodo.hasAttribute(attr)) nodo.setAttribute(attr, t(nodo.getAttribute(attr)));
    }
  }
}

if (esNavegador && document.body) traducirDocumento();

/** Traduce una plantilla de interfaz sin traducir ni alterar sus valores interpolados. */
export function frase(partes, ...valores) {
  const clave = partes.join("{…}");
  const texto = idioma === "en" && Object.hasOwn(textosIngles, clave) ? textosIngles[clave] : undefined;
  const segmentos = texto?.split("{…}") ?? partes;
  return segmentos.reduce((resultado, parte, i) => resultado + (i ? String(valores[i - 1]) : "") + parte, "");
}
