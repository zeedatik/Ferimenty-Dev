// Unico modulo que habla con el servidor. Cada ruta replica docs/14 §3.8.
// `tests/contract.mjs` comprueba que cada llamada a req(...) coincide con esa tabla.

export const ETAPAS = ["guion", "segmentar", "audio", "imagenes", "ensamblar"];
export const REABRIR_DESDE = ["script", "segment", "voice", "scenes"];
export const TIPOS_MEDIA = ["png", "audio", "renders", "publicacion"];

export class ApiError extends Error {
  constructor(status, code, details) {
    super(code);
    this.name = "ApiError";
    this.status = status;
    this.code = code;
    this.details = details;
  }
}

const enc = encodeURIComponent;

async function req(method, path, { body, crudo, headers, query = "", imagen = false, timeout = 0 } = {}) {
  const init = { method, headers: { Accept: "application/json", ...(headers || {}) } };
  if (timeout) init.signal = AbortSignal.timeout(timeout);
  if (crudo !== undefined) {
    // Cuerpo binario (la muestra de voz): el servidor decide el tipo por el contenido.
    init.headers["Content-Type"] = "application/octet-stream";
    init.body = crudo;
  } else if (body !== undefined) {
    init.headers["Content-Type"] = "application/json";
    init.body = JSON.stringify(body);
  }
  let resp;
  try {
    resp = await fetch(path + query, init);
  } catch (e) {
    throw new ApiError(0, "RED", null);
  }
  if (imagen && resp.ok) return resp.blob();
  const texto = await resp.text();
  let datos = null;
  if (texto) {
    try {
      datos = JSON.parse(texto);
    } catch (e) {
      datos = null;
    }
  }
  if (!resp.ok) {
    throw new ApiError(resp.status, (datos && datos.code) || "HTTP_" + resp.status, datos && datos.details);
  }
  return datos;
}

export const idiomaInterfaz = () => req("GET", "/api/configuracion/idioma", { timeout: 2500 });
export const idiomaInterfazGuardar = (idioma) => req("PUT", "/api/configuracion/idioma", { body: { idioma } });

// ---- catalogos y salud ----
export const animacion3d = () => req("GET", "/api/animacion-3d");
export const animacion3dProyecto = (id) => req("GET", `/api/proyectos/${encodeURIComponent(id)}/animacion-3d`);
export const salud = () => req("GET", "/api/salud");
export const variantes = (id) => req("GET", `/api/proyectos/${enc(id)}/variantes`);
export const crearVariante = (id, cuerpo) => req("POST", `/api/proyectos/${enc(id)}/variantes`, { body: cuerpo });
/** Video, idiomas, portada y trabajo en curso; `huella` cambia aunque el cambio lo haga otro proceso (IA por MCP). */
export const salidas = (id) => req("GET", `/api/proyectos/${enc(id)}/salidas`, { timeout: 8000 });
export const publicacion = (id) => req("GET", `/api/proyectos/${enc(id)}/publicacion`);
export const abrirCarpetaEntrega = () => req("POST", "/api/entrega/abrir", { body: {} });
export const sistema = () => req("GET", "/api/sistema");
export const equipo = () => req("GET", "/api/equipo");
export const sondeoConexiones = () => req("GET", "/api/conexiones/sondeo");
export const presetsEstilo = () => req("GET", "/api/presets-estilo");
export const tonosGuion = () => req("GET", "/api/tonos-guion");
export const restriccionesGuion = () => req("GET", "/api/restricciones-guion");
export const voces = () => req("GET", "/api/voces");
/** URL del WAV de muestra de una voz (se reproduce con <audio>; el servidor lo guarda en disco). */
export const vozPreviewUrl = (id) => `/api/voces/${enc(id)}/preview`;
/** Texto vigente de la atestación (con su huella) y límites de la subida (contrato v14). */
export const vozAtestacion = () => req("GET", "/api/voces/atestacion");
/** Estado del motor de voz: modelo descargado o no, progreso y bytes. */
export const vozModelo = () => req("GET", "/api/voces/modelo");
export const vozModeloDescargar = () => req("POST", "/api/voces/modelo/descargar");
export const vozModeloCancelar = () => req("POST", "/api/voces/modelo/cancelar");
/**
 * Sube la muestra (cuerpo binario) con el consentimiento en la query. Devuelve la voz creada.
 * `datos`: {nombre, atestacion_version, atestacion_sha256, declaraciones:[1..4], mayor_de_edad, texto_muestra?}.
 */
export const clonarVoz = (archivo, datos) => {
  const q = new URLSearchParams({
    nombre: datos.nombre,
    atestacion_version: datos.atestacion_version,
    atestacion_sha256: datos.atestacion_sha256,
    declaraciones: datos.declaraciones.join(","),
    mayor_de_edad: String(datos.mayor_de_edad),
    idioma: datos.idioma || "es",
  });
  if (datos.texto_muestra) q.set("texto_muestra", datos.texto_muestra);
  return req("POST", "/api/voces/propias", { crudo: archivo, query: "?" + q.toString() });
};
/** «Olvidar esta voz»: borra la muestra y todo lo derivado. */
export const olvidarVoz = (id) => req("DELETE", `/api/voces/${enc(id)}`);
// Biblioteca de símbolos (contrato v13): búsqueda por palabras clave en español y vista previa.
export const bibliotecaBuscar = (q, limite = 6) => req("GET", "/api/biblioteca", { query: `?q=${enc(q)}&limite=${limite}` });
export const bibliotecaSvgUrl = (id) => `/api/biblioteca/${enc(id)}/svg`;

// ---- primer arranque (docs/contratos/PRIMER-ARRANQUE.md) ----
/** Estado del primer arranque: documentos, voz, modelo local y si todo está `completo`. */
export const arranque = () => req("GET", "/api/arranque");
export const arranqueAceptarTerminos = (version) => req("POST", "/api/arranque/terminos", { body: { version } });
export const arranqueInstalarModelo = () => req("POST", "/api/arranque/modelo-local/instalar", { body: {} });
export const arranqueCancelarModelo = () => req("POST", "/api/arranque/modelo-local/cancelar", { body: {} });
export const arranqueOmitirModelo = () => req("POST", "/api/arranque/modelo-local/omitir", { body: {} });
export const arranqueInstalarVision = () => req("POST", "/api/arranque/vision-local/instalar", { body: {} });
export const arranqueCancelarVision = () => req("POST", "/api/arranque/vision-local/cancelar", { body: {} });
export const arranqueInstalarDifusion = () => req("POST", "/api/arranque/difusion-local/instalar", { body: {} });
export const arranqueCancelarDifusion = () => req("POST", "/api/arranque/difusion-local/cancelar", { body: {} });
export const arranqueOmitirDifusion = () => req("POST", "/api/arranque/difusion-local/omitir", { body: {} });
export const arranqueOmitirVision = () => req("POST", "/api/arranque/vision-local/omitir", { body: {} });
/** `cliente`: "auto" | "codex" | "claude-code" | "claude-desktop" | "opencode" | "openclaw". */
/** ¿Tu IA de pago está trabajando en este proyecto? Mientras sí, la interfaz no lanza etapas por su cuenta. */
export const controlIa = (id) => req("GET", `/api/proyectos/${enc(id)}/control-ia`);
export const retomarControlIa = (id) => req("DELETE", `/api/proyectos/${enc(id)}/control-ia`);
/** Biblioteca de estilos de dibujo de la persona (la consulta una IA de pago por MCP). */
export const estilos = () => req("GET", "/api/estilos");
export const estiloCrear = (nombre, descripcion) => req("POST", "/api/estilos", { body: { nombre, descripcion } });
export const estiloEditar = (id, nombre, descripcion) => req("PUT", `/api/estilos/${enc(id)}`, { body: { nombre, descripcion } });
export const estiloBorrar = (id) => req("DELETE", `/api/estilos/${enc(id)}`);
export const estiloSubirImagen = (id, archivo) => req("POST", `/api/estilos/${enc(id)}/imagenes`, { crudo: archivo });
export const estiloQuitarImagen = (id, imagen) => req("DELETE", `/api/estilos/${enc(id)}/imagenes/${enc(imagen)}`);
export const estiloImagenUrl = (id, imagen) => `/api/estilos/${enc(id)}/imagenes/${enc(imagen)}`;
export const descargarImagenEstilo = (id, imagen) =>
  req("GET", `/api/estilos/${enc(id)}/imagenes/${enc(imagen)}`, { imagen: true });
/** Modelos locales que ya hay en el equipo (Ollama, LM Studio…) y cuál eligió la persona. */
export const modeloLocalEstado = () => req("GET", "/api/configuracion/modelo-local");
export const modeloLocalElegir = (adapter, base_url, model) => req("PUT", "/api/configuracion/modelo-local", { body: { adapter, base_url, model } });
export const modeloLocalQuitar = () => req("DELETE", "/api/configuracion/modelo-local");
/** Qué clientes de IA hay en este equipo y si ya están conectados (no cambia nada). */
export const arranqueEstadoIa = () => req("POST", "/api/arranque/conectar-ia", { body: { client: "estado" } });
export const arranqueConectarIa = (cliente = "auto", reemplazar = false) => req("POST", "/api/arranque/conectar-ia", { body: { client: cliente, ...(reemplazar ? { replace: true } : {}) } });

// ---- cuenta (docs/18 DD-1 y DD-13): la sesión se inicia solo en el navegador del sistema; la app nunca pide contraseña ----
/** Estado de la cuenta: `{estado, decidido, plan, correo, cuota:{limite,usados,restan,reinicia_en}, origen, conexion, vinculo}`. */
export const cuenta = () => req("GET", "/api/cuenta");
/** Empieza a vincular: el servidor abre el navegador y devuelve `{codigo, url, expira_en, navegador_abierto}` (202). */
export const cuentaVincular = () => req("POST", "/api/cuenta/vincular", { body: {} });
/** Sondeo del vínculo: `{estado: pendiente|vinculada|expirada|error, codigo, expira_en}`. */
export const cuentaVinculo = () => req("GET", "/api/cuenta/vincular");
export const cuentaContinuarSinCuenta = () => req("POST", "/api/cuenta/continuar-sin-cuenta", { body: {} });
export const cuentaCerrarSesion = () => req("POST", "/api/cuenta/cerrar-sesion", { body: {} });
/** `destino`: "cuenta" | "planes". El servidor abre el navegador del sistema y devuelve `{url, navegador_abierto}`. */
export const cuentaAbrirWeb = (destino) => req("POST", "/api/cuenta/abrir-web", { body: { destino } });

// ---- proyectos ----
export const listarProyectos = () => req("GET", "/api/proyectos");
export const crearProyecto = (cuerpo) => req("POST", "/api/proyectos", { body: cuerpo });
export const obtenerProyecto = (id) => req("GET", `/api/proyectos/${enc(id)}`, { timeout: 8000 });
export const actualizarProyecto = (id, parche, version) =>
  req("PATCH", `/api/proyectos/${enc(id)}`, {
    body: parche,
    headers: version == null ? {} : { "If-Match": String(version) },
  });
export const borrarProyecto = (id) => req("DELETE", `/api/proyectos/${enc(id)}`);
export const estadoProyecto = (id) => req("GET", `/api/proyectos/${enc(id)}/estado`, { timeout: 8000 });
export const progreso = (id, despues) =>
  req("GET", `/api/proyectos/${enc(id)}/progreso?despues=${Number(despues) || 0}`, { timeout: 8000 });
export const renders = (id) => req("GET", `/api/proyectos/${enc(id)}/renders`, { timeout: 8000 });
export const exportarFormatos = (id, opciones) => req("POST", `/api/proyectos/${enc(id)}/exportaciones`, { body: opciones });

/** URL del flujo SSE (la abre sse.js con EventSource). */
export const eventosUrl = (id) => `/api/proyectos/${enc(id)}/eventos`;

// ---- etapas del pipeline ----
export function lanzarEtapa(id, etapa) {
  if (!ETAPAS.includes(etapa)) throw new Error("etapa desconocida: " + etapa);
  return req("POST", `/api/proyectos/${enc(id)}/etapas/${etapa}`, { body: {} });
}
export const correrAutomatico = (id, forzarAprobacion = false) =>
  req("POST", `/api/proyectos/${enc(id)}/correr-automatico`, { body: { force_approve: forzarAprobacion } });
export const cancelar = (id) => req("POST", `/api/proyectos/${enc(id)}/cancelar`, { body: {} });
export const aprobarGuion = (id, version) =>
  req("POST", `/api/proyectos/${enc(id)}/guion/aprobar`, { body: { version } });
/** Memoria enriquecida de la versión (solo lectura): `{version, memoria, obsoleta}`. */
export const memoriaGuion = (id, version) =>
  req("GET", `/api/proyectos/${enc(id)}/guion/memoria`, { query: version ? `?version=${Number(version)}` : "" });
/** Vuelve a extraer la memoria sin tocar el texto; devuelve el trabajo (202). */
export const refrescarMemoria = (id, version) =>
  req("POST", `/api/proyectos/${enc(id)}/guion/memoria`, { body: version ? { version } : {} });
export const reabrir = (id, desde) => {
  if (!REABRIR_DESDE.includes(desde)) throw new Error("etapa desconocida: " + desde);
  return req("POST", `/api/proyectos/${enc(id)}/reabrir`, { body: { desde } });
};

// ---- nodos (momentos clave) ----
export const editarNodo = (id, nodo, parche) =>
  req("PATCH", `/api/proyectos/${enc(id)}/nodos/${enc(nodo)}`, { body: parche });
export const agregarNodo = (id, cuerpo) => req("POST", `/api/proyectos/${enc(id)}/nodos`, { body: cuerpo });
export const borrarNodo = (id, nodo) => req("DELETE", `/api/proyectos/${enc(id)}/nodos/${enc(nodo)}`);
export const reordenarNodos = (id, orden) =>
  req("POST", `/api/proyectos/${enc(id)}/nodos/reordenar`, { body: { orden } });
export const regenerarImagen = (id, nodo, modo) =>
  req("POST", `/api/proyectos/${enc(id)}/nodos/${enc(nodo)}/regenerar-imagen`, {
    body: modo ? { modo } : {},
  });
export const regenerarAudio = (id, nodo) =>
  req("POST", `/api/proyectos/${enc(id)}/nodos/${enc(nodo)}/regenerar-audio`, { body: {} });

// ---- escenas ----
export const listarEscenas = (id) => req("GET", `/api/proyectos/${enc(id)}/escenas`);
export const obtenerEscena = (id, nodo) => req("GET", `/api/proyectos/${enc(id)}/escenas/${enc(nodo)}`);
export const obtenerBrief = (id, nodo) => req("GET", `/api/proyectos/${enc(id)}/escenas/${enc(nodo)}/brief`);
export const guardarSpec = (id, nodo, spec, completo = false) =>
  req("PUT", `/api/proyectos/${enc(id)}/escenas/${enc(nodo)}/spec`, {
    body: spec,
    query: completo ? "?nivel=completo" : "",
  });
export const vistaPreviaMovimiento = (id, nodo, tiempos) =>
  req("POST", `/api/proyectos/${enc(id)}/escenas/${enc(nodo)}/movimiento/vista-previa`, { body: { tiempos } });
export const validarEscena = (id, nodo, nivel) =>
  req("POST", `/api/proyectos/${enc(id)}/escenas/${enc(nodo)}/validar`, { body: { nivel } });

// ---- edición por escena (contrato v9) ----
/** Qué generó la imagen: brief, dirección, spec, prompts renderizados y revisiones anteriores. */
export const obtenerPrompt = (id, nodo) => req("GET", `/api/proyectos/${enc(id)}/escenas/${enc(nodo)}/prompt`);
/** Normaliza y valida un borrador de dirección sin guardarlo (los hallazgos son avisos). */
export const validarPrompt = (id, nodo, direction) => req("POST", `/api/proyectos/${enc(id)}/escenas/${enc(nodo)}/prompt/validar`, { body: { direction } });
/** Regenera SOLO la imagen con la dirección editada (202 con job_id). */
export const regenerarConPrompt = (id, nodo, direction) => req("PUT", `/api/proyectos/${enc(id)}/escenas/${enc(nodo)}/prompt`, { body: { direction } });
/** Rehace la escena: {narracion?, imagen?, voz?} (202 con job_id). */
export const rehacerEscena = (id, nodo, que) => req("POST", `/api/proyectos/${enc(id)}/escenas/${enc(nodo)}/rehacer`, { body: que });
/** Cambia el texto narrado: {texto, regenerar_voz?, regenerar_imagen?}. */
export const editarNarracion = (id, nodo, cuerpo) => req("PUT", `/api/proyectos/${enc(id)}/escenas/${enc(nodo)}/narracion`, { body: cuerpo });
/** Voz propia de la escena (null = la del proyecto) y, por defecto, regenera su audio. */
export const cambiarVozEscena = (id, nodo, voiceId, regenerar = true) =>
  req("PUT", `/api/proyectos/${enc(id)}/escenas/${enc(nodo)}/voz`, { body: { voice_id: voiceId, regenerar } });
/** Restaura una revisión anterior de la imagen (síncrono). */
export const revertirImagen = (id, nodo, revision) => req("POST", `/api/proyectos/${enc(id)}/escenas/${enc(nodo)}/imagen/revertir`, { body: { revision } });

// ---- trabajos ----
export const obtenerTrabajo = (jobId) => req("GET", `/api/trabajos/${enc(jobId)}`);

// ---- medios (URL para <img>, <audio>, <video>, <a download>) ----
export function mediaUrl(id, tipo, archivo, version) {
  if (!TIPOS_MEDIA.includes(tipo)) throw new Error("tipo de medio desconocido: " + tipo);
  const q = version ? `?t=${enc(version)}` : "";
  return `/media/proyectos/${enc(id)}/${tipo}/${enc(archivo)}${q}`;
}

/** Imagen de referencia del estilo propio (modos de IA de pago): el cuerpo es el archivo; el servidor valida el tipo. */
export const subirReferenciaEstilo = (id, archivo) =>
  req("POST", `/api/proyectos/${enc(id)}/estilo/referencias`, { crudo: archivo, query: "?nombre=" + enc(archivo.name || "referencia") });
export const quitarReferenciaEstilo = (id, referencia) =>
  req("DELETE", `/api/proyectos/${enc(id)}/estilo/referencias/${enc(referencia)}`);

/** Escenas marcadas para que la IA de pago las mejore: las automáticas (con su motivo) y las de la persona. */
export const marcas = (id) => req("GET", `/api/proyectos/${enc(id)}/marcas`);
export const guardarMarcas = (id, escenas) => req("PUT", `/api/proyectos/${enc(id)}/marcas`, { body: { escenas } });
/** Lo que debe ilustrar la IA externa según el modo del proyecto (solo lectura). */
export const ilustraciones = (id) => req("GET", `/api/proyectos/${enc(id)}/ilustraciones`);
