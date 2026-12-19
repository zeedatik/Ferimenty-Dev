import { t, frase } from "../nucleo/idioma.js";
// «Conexiones locales»: analiza el equipo (qué modelo conviene) y busca los servidores de modelos que ya
// están abiertos en esta máquina. Solo lectura: no instala ni descarga nada y no muestra rutas ni ids del equipo.
import * as api from "../nucleo/api.js";
import { $, h, reemplazar, aviso } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";

const TIPOS_GPU = { metal: "Apple (memoria unificada)", nvidia: "NVIDIA", amd: "AMD", integrada_o_sin_verificar: "Integrada o sin verificar" };

function pintarEquipo(r) {
  const filas = [
    [t("Sistema"), r.sistema],
    [t("Procesador"), r.cpu ? `${r.cpu}${r.nucleos ? ` · ${r.nucleos} núcleos` : ""}` : t("No se pudo leer")],
    [t("Memoria"), r.ram_gib ? `${r.ram_gib} GB${r.ram_libre_gib ? ` (${r.ram_libre_gib} GB libres)` : ""}` : t("No se pudo leer")],
    [t("Tarjeta gráfica"), r.gpus && r.gpus.length
      ? r.gpus.map((g) => `${g.nombre} · ${TIPOS_GPU[g.tipo] || g.tipo}${g.memoria_gib ? ` · ${g.memoria_gib} GB` : ""}`).join("; ")
      : t("Ninguna utilizable")],
  ];
  const rec = r.recomendacion;
  return [
    h("dl", { class: "facts" }, ...filas.flatMap(([k, v]) => [h("dt", null, k), h("dd", null, v)])),
    rec
      ? aviso(rec.usa_gpu ? "info" : "aviso",
        frase`Modelo recomendado: ${rec.modelo}. Para instalarlo en Ollama: ollama pull ${rec.modelo}.${rec.aviso ? ` ${rec.aviso}` : ""}`)
      : aviso("aviso", t("Con la memoria que se detecta no podemos recomendar un modelo. Prueba un servicio externo o libera memoria.")),
  ];
}

function pintarSondeo(r) {
  if (!r.servidores.length) {
    return [aviso("aviso", t("No encontramos ningún programa de modelos abierto. Abre Ollama, LM Studio u otro y vuelve a buscar."))];
  }
  return [h("ul", { class: "tools", role: "list" }, r.servidores.map((s) =>
    h("li", { class: "tool" }, h("span", null,
      `${s.nombre} · ${s.url} · ${s.modelos.length ? `${s.modelos.length} modelo(s): ${s.modelos.slice(0, 5).join(", ")}` : "sin modelos descargados"}`))))];
}

async function ejecutar(boton, destino, tarea, pintar) {
  boton.disabled = true;
  destino.setAttribute("aria-busy", "true");
  try {
    reemplazar(destino, ...pintar(await tarea()));
  } catch (e) {
    reemplazar(destino, aviso("error", mensajeError(e)));
  } finally {
    destino.setAttribute("aria-busy", "false");
    boton.disabled = false;
  }
}

const bEquipo = $("#btn-equipo");
const bSondeo = $("#btn-sondeo");
if (bEquipo && bSondeo) {
  bEquipo.addEventListener("click", () => ejecutar(bEquipo, $("#equipo-resultado"), api.equipo, pintarEquipo));
  bSondeo.addEventListener("click", () => ejecutar(bSondeo, $("#sondeo-resultado"), api.sondeoConexiones, pintarSondeo));
}
