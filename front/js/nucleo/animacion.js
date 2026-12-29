// Animación 2D o 3D: la tercera opción del motor, su cupo y los motivos por los que no se puede elegir.
import { t, frase, idiomaApp } from "./idioma.js";

/** Valor del selector para «Animado 3D»: el proyecto guarda render_engine=animated_html y animacion=3d. */
export const MOTOR_3D = "animated_3d";

export const valorMotor = (a) => (a.animacion === "3d" && a.render_engine === "animated_html" ? MOTOR_3D : a.render_engine || "static_png");

/** Ajustes que corresponden a lo elegido. `guardados` es null al crear; al editar, sin cambios no se toca la animación. */
export function ajustesMotor(valor, guardados) {
  const render_engine = valor === MOTOR_3D ? "animated_html" : valor;
  if (guardados && valor === valorMotor(guardados)) return { render_engine };
  if (valor === MOTOR_3D) return { render_engine, animacion: "3d" };
  if (valor === "animated_html" || guardados?.animacion) return { render_engine, animacion: "2d" };
  return { render_engine };
}

export const cuandoSeRenueva = (iso) => new Date(iso).toLocaleString(idiomaApp() === "en" ? "en" : "es", { dateStyle: "medium", timeStyle: "short" });

/** `disponibilidad` es la respuesta del servidor (null si no se pudo consultar). */
export function estado3d(disponibilidad, iaLocal) {
  const ayuda = t("Animado 3D: lo anima tu IA de pago conectada por MCP. Gratis 1 video 3D al día; con premium, sin tope.");
  let bloqueo = "";
  if (iaLocal) bloqueo = t("No disponible con solo IA local: el 3D lo anima tu IA de pago.");
  else if (!disponibilidad) bloqueo = t("No se pudo comprobar si el 3D está disponible.");
  else if (disponibilidad.reason === "sin_motor") bloqueo = t("No disponible: este equipo no tiene el motor 3D.");
  else if (disponibilidad.reason === "sin_cuota_configurada") bloqueo = t("No disponible: esta instalación no tiene el cupo 3D configurado.");
  let cupo = "";
  if (!bloqueo) {
    if (disponibilidad.unlimited) cupo = t("Cupo 3D: premium, sin tope.");
    else if (disponibilidad.reason === "cupo_agotado") cupo = frase`El video 3D gratis de hoy ya se usó; se renueva el ${cuandoSeRenueva(disponibilidad.resets_at)}. Puedes elegirlo igual y ensamblarlo entonces.`;
    else cupo = t("Cupo 3D: te queda el video 3D gratis de hoy.");
  }
  return { bloqueada: !!bloqueo, motivo: bloqueo, texto: [ayuda, bloqueo || cupo].join(" ") };
}

/** Desactiva la opción 3D con su motivo. Con 3D elegido muestra su ayuda y cupo; si no, solo por qué no se puede.
 *  `guardada3d`: no cambiar lo ya guardado. */
export function aplicar3d(select, ayuda, disponibilidad, iaLocal, guardada3d = false) {
  const opcion = [...select.options].find((o) => o.value === MOTOR_3D);
  const estado = estado3d(disponibilidad, iaLocal);
  opcion.disabled = estado.bloqueada;
  opcion.textContent = estado.bloqueada ? t("Animado 3D (no disponible)") : t("Animado 3D");
  if (estado.bloqueada && !guardada3d && select.value === MOTOR_3D) select.value = "animated_html";
  const elegido = select.value === MOTOR_3D;
  ayuda.textContent = elegido ? estado.texto : estado.motivo && `${t("Animado 3D")} · ${estado.motivo}`;
  ayuda.hidden = !ayuda.textContent;
}
