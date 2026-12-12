// Botón «Volver» de los documentos legales: regresa a donde estabas (p. ej. la configuración inicial).
const boton = document.getElementById("volver");
if (boton) {
  boton.addEventListener("click", (e) => {
    e.preventDefault();
    if (history.length > 1) history.back();
    else location.href = "/arranque.html";
  });
}
