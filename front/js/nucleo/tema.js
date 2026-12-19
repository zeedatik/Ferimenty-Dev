// El lanzador inyecta la preferencia guardada antes de cargar los estilos.
(() => {
  const key = "ferimenty.tema";
  const root = document.documentElement;
  const bridge = window.webkit?.messageHandlers?.ferimentyTheme;

  function aplicar(theme) {
    root.dataset.theme = theme === "dark" ? "dark" : "light";
  }

  let stored = window.ferimentyInitialTheme;
  if (!bridge) {
    try { stored = localStorage.getItem(key); } catch { /* almacenamiento deshabilitado */ }
  }
  aplicar(stored);

  document.addEventListener("DOMContentLoaded", () => {
    const button = document.getElementById("tema-oscuro");
    const status = document.getElementById("tema-mensaje");
    const logo = document.querySelector(".site-footer__logo");
    function actualizar() {
      const dark = root.dataset.theme === "dark";
      button.setAttribute("aria-pressed", String(dark));
      if (logo) logo.src = dark ? "/assets/logos/Zeedatik-logo-oscuro.svg" : "/assets/logos/Zeedatik-logo-claro.svg";
    }

    let guardando = false;
    actualizar();
    button.addEventListener("click", async () => {
      if (guardando) return;
      const theme = root.dataset.theme === "dark" ? "light" : "dark";
      if (bridge) {
        guardando = true;
        try {
          await bridge.postMessage(theme);
        } catch {
          status.textContent = root.lang === "en"
            ? "Couldn't save the theme. Try again."
            : "No se pudo guardar el tema. Vuelve a intentarlo.";
          return;
        } finally {
          guardando = false;
        }
      } else {
        try { localStorage.setItem(key, theme); } catch { /* se aplica para esta página */ }
      }
      status.textContent = "";
      aplicar(theme);
      actualizar();
    });
  }, { once: true });
})();
