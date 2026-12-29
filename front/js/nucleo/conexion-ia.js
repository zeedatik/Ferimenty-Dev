// Cuando el archivo de una IA no se puede editar sin riesgo, se muestra lo que hay que agregar a mano.
import { frase } from "./idioma.js";
import { h } from "./dom.js";

export const bloqueManual = (x) => h("div", { class: "stack" },
  h("p", null, frase`${x.cliente}: no cambiamos su configuración porque no podemos editarla sin riesgo. Agrega esto en ${x.archivo}`),
  h("pre", { class: "prompt__texto", translate: "no" }, x.bloque));
