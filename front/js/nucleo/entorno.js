// Detecta si el front corre dentro de Ferimenty.app (ventana nativa). El lanzador añade
// «FerimentyApp/<version>» al user-agent del WKWebView; un navegador normal o la futura web no lo
// llevan. Solo marca el documento y muestra una insignia discreta: nunca expone puerto ni URL.

export const enApp = /\bFerimentyApp\//.test(globalThis.navigator?.userAgent || "");

function marcar() {
  document.documentElement.dataset.entorno = enApp ? "local" : "web";
  if (!enApp) return;
  const fila = document.querySelector(".site-header__row");
  if (!fila || fila.querySelector(".entorno")) return;
  const tag = document.createElement("span");
  tag.className = "tag entorno";
  tag.textContent = "Local";
  tag.title = "Ferimenty se ejecuta en este equipo";
  fila.querySelector(".wordmark")?.after(tag);
}

if (typeof document !== "undefined") {
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", marcar);
  else marcar();
}
