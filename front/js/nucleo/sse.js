// Seguimiento en vivo de un proyecto: SSE con respaldo por polling (docs/14 §3.8, 07 §6).
// - EventSource reconecta solo y reenvia Last-Event-ID.
// - Tras 3 fallos seguidos pasa a sondeo (/progreso?despues=<seq>) con retroceso 2,5 s -> 15 s.
// - Se pausa con la pestana oculta y se reanuda al volver. Los eventos se deduplican por `seq`.
import { eventosUrl, progreso } from "./api.js";

export const TIPOS_EVENTO = [
  "stage_queued", "stage_started", "progress", "warning", "scene_ready", "scene_fallback",
  "scene_stale", "scene_edited", "script_version", "stage_completed", "stage_failed", "stage_canceled", "state_changed",
];

const FALLOS_PARA_SONDEO = 3;
const REINTENTO_SSE_MS = 30000;

/**
 * seguir(id, { desde, onEvento(ev), onConexion(modo) })
 * modo: "conectando" | "en_vivo" | "reconectando" | "sondeo" | "pausado"
 * Devuelve { cerrar(), ultimoSeq() }.
 */
export function seguir(id, { desde = 0, onEvento, onConexion = () => {} }) {
  let ultimo = desde;
  let es = null;
  let fallos = 0;
  let sondeoTimer = null;
  let reintentoTimer = null;
  let espera = 2500;
  let cerrado = false;
  let modo = "";

  const marcar = (m) => {
    if (m !== modo) {
      modo = m;
      onConexion(m);
    }
  };

  function entregar(ev) {
    if (!ev || typeof ev.seq !== "number" || ev.seq <= ultimo) return;
    ultimo = ev.seq;
    onEvento(ev);
  }

  function abrirSse() {
    if (cerrado || typeof EventSource === "undefined") {
      iniciarSondeo();
      return;
    }
    cerrarSse();
    marcar(fallos ? "reconectando" : "conectando");
    es = new EventSource(eventosUrl(id));
    es.onopen = () => {
      fallos = 0;
      detenerSondeo();
      marcar("en_vivo");
    };
    es.onerror = () => {
      fallos += 1;
      const cerradoPorNavegador = es && es.readyState === EventSource.CLOSED; // p. ej. respuesta 503: no reintenta solo
      if (fallos >= FALLOS_PARA_SONDEO) {
        cerrarSse();
        iniciarSondeo();
        clearTimeout(reintentoTimer);
        reintentoTimer = setTimeout(() => {
          fallos = 0;
          abrirSse();
        }, REINTENTO_SSE_MS);
      } else if (cerradoPorNavegador) {
        cerrarSse();
        marcar("reconectando");
        clearTimeout(reintentoTimer);
        reintentoTimer = setTimeout(abrirSse, 800 * fallos);
      } else {
        marcar("reconectando");
      }
    };
    for (const tipo of TIPOS_EVENTO) {
      es.addEventListener(tipo, (m) => {
        try {
          const ev = JSON.parse(m.data);
          ev.seq = typeof ev.seq === "number" ? ev.seq : Number(m.lastEventId);
          entregar(ev);
        } catch (e) {
          /* evento mal formado: se ignora */
        }
      });
    }
  }

  function cerrarSse() {
    if (es) {
      es.onopen = es.onerror = null;
      es.close();
      es = null;
    }
  }

  function detenerSondeo() {
    clearTimeout(sondeoTimer);
    sondeoTimer = null;
    espera = 2500;
  }

  function iniciarSondeo() {
    if (cerrado || sondeoTimer) return;
    marcar("sondeo");
    const ciclo = async () => {
      if (cerrado) return;
      if (document.hidden) {
        sondeoTimer = setTimeout(ciclo, espera);
        return;
      }
      try {
        const r = await progreso(id, ultimo);
        (r.eventos || []).forEach(entregar);
        espera = 2500;
      } catch (e) {
        espera = Math.min(15000, Math.round(espera * 1.6));
      }
      sondeoTimer = setTimeout(ciclo, espera);
    };
    sondeoTimer = setTimeout(ciclo, 0);
  }

  function alCambiarVisibilidad() {
    if (cerrado) return;
    if (document.hidden) {
      cerrarSse();
      clearTimeout(reintentoTimer);
      marcar("pausado");
    } else if (!es) {
      fallos = 0;
      abrirSse();
    }
  }
  document.addEventListener("visibilitychange", alCambiarVisibilidad);

  abrirSse();

  return {
    cerrar() {
      cerrado = true;
      cerrarSse();
      detenerSondeo();
      clearTimeout(reintentoTimer);
      document.removeEventListener("visibilitychange", alCambiarVisibilidad);
    },
    ultimoSeq: () => ultimo,
  };
}
