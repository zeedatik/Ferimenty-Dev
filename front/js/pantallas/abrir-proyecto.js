// Entrada independiente del grafo de módulos. Si falla la descarga de una
// dependencia, el enlace estático conserva la URL completa, incluido el id.
(() => {
  const cabecera = document.getElementById("cabecera");
  const aviso = () => {
    if (cabecera.getAttribute("aria-busy") === "true") {
      cabecera.textContent = document.documentElement.lang === "en"
        ? "Unable to load the project. Select Refresh to retry."
        : "No se pudo cargar el proyecto. Pulsa Actualizar para reintentar.";
    }
  };
  const limite = setTimeout(aviso, 20000);
  import("./pipeline.js").then(({ listo }) => listo).catch((error) => {
    console.error("proyecto.html", error);
    aviso();
  }).finally(() => clearTimeout(limite));
})();
