// Carrusel de versiones del guion con puntuacion del critico y aprobacion.
import { h, icono, reemplazar, boton, confirmar } from "../nucleo/dom.js";

let indice = null;
let cantidadPrevia = 0;

const num = (n) => String(n).replace(".", ",");

/**
 * renderGuion(contenedor, proyecto, estado, { aprobar(version), reescribir(), generar() })
 * El texto del guion y los comentarios se insertan SIEMPRE como texto (textContent).
 */
export function renderGuion(cont, proyecto, estado, acciones) {
  const versiones = proyecto.guion.versiones;
  const activo = !!estado.job_activo;

  if (!versiones.length) {
    indice = null; cantidadPrevia = 0;
    reemplazar(cont, h("div", { class: "empty" },
      h("p", { class: "empty__text" }, "Aún no hay guion."),
      proyecto.estado === "BORRADOR" ? boton("Generar guion", { disabled: activo, onclick: acciones.generar }) : null));
    return;
  }
  if (indice === null || versiones.length !== cantidadPrevia) {
    indice = versiones.length - 1; cantidadPrevia = versiones.length;
  }
  indice = Math.min(Math.max(indice, 0), versiones.length - 1);
  const v = versiones[indice];
  const umbral = proyecto.ajustes.umbral_aprobacion_guion;
  const puntuadas = versiones.filter((x) => x.feedback);
  const mejor = puntuadas.length > 1 ? Math.max(...puntuadas.map((x) => x.feedback.score)) : null;
  const esMejor = mejor !== null && v.feedback && v.feedback.score === mejor;
  const aprobada = proyecto.guion.version_aprobada === v.version;
  const bajoUmbral = v.feedback && v.feedback.score < umbral;
  const puedeAprobar = proyecto.estado === "GUION_GENERADO" && !activo;

  const ir = (d) => { indice += d; renderGuion(cont, proyecto, estado, acciones); cont.querySelector(d < 0 ? "[data-prev]" : "[data-next]")?.focus(); };

  reemplazar(cont, h("div", { class: "carousel", role: "group", "aria-roledescription": "carrusel", "aria-label": "Versiones del guion" },
    h("div", { class: "carousel__bar" },
      h("button", { type: "button", class: "button button--quiet button--icon", "data-prev": true, "aria-label": "Versión anterior", disabled: indice === 0, onclick: () => ir(-1) }, icono("izquierda")),
      h("p", { class: "carousel__title" }, `Versión ${v.version} de ${versiones.length}`),
      h("button", { type: "button", class: "button button--quiet button--icon", "data-next": true, "aria-label": "Versión siguiente", disabled: indice === versiones.length - 1, onclick: () => ir(1) }, icono("derecha")),
      h("div", { class: "carousel__tags" },
        v.feedback ? h("span", { class: "score" }, h("strong", null, num(v.feedback.score)), " / 10") : h("span", { class: "text-soft" }, "Sin evaluar"),
        esMejor ? h("span", { class: "tag" }, icono("hecha"), "Mejor puntuación") : null,
        aprobada ? h("span", { class: "tag tag--solid" }, icono("hecha"), "Aprobada") : null)),
    h("div", { class: "script-text", tabindex: "0", "aria-label": `Texto de la versión ${v.version}` }, v.texto),
    v.feedback ? h("div", { class: "critic" }, h("h3", { class: "subhead" }, "Comentarios del crítico"), h("p", null, v.feedback.comentarios)) : null,
    bajoUmbral ? h("div", { class: "notice notice--warn", role: "status" }, icono("aviso"), h("p", null, `Esta versión está por debajo del umbral (${num(umbral)}).`)) : null,
    puedeAprobar ? h("div", { class: "row" },
      boton("Aprobar esta versión", { onclick: async () => {
        if (bajoUmbral) {
          const si = await confirmar({ titulo: "Aprobar por debajo del umbral", texto: `La puntuación es ${num(v.feedback.score)} y el umbral es ${num(umbral)}. ¿Aprobar de todos modos?`, aceptar: "Aprobar" });
          if (!si) return;
        }
        acciones.aprobar(v.version);
      } }),
      boton("Pedir otra reescritura", { clase: "button--quiet", onclick: acciones.reescribir })) : null));
}
