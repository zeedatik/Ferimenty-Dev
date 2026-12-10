// Guardia del primer arranque: si la configuración inicial no está completa, lleva a /arranque.html.
// Si la consulta falla no bloquea nada (se deja pasar). arranque.html no carga este módulo: no hay bucles.
import { arranque } from "./api.js";

(async () => {
  try {
    const estado = await arranque();
    if (estado && estado.completo === false) location.replace("/arranque.html");
  } catch {
    /* sin respuesta: la pantalla sigue funcionando */
  }
})();
