// Funciones puras del traspaso desde la app (sin DOM, para poder probarlas con Node).
// Contrato con la app: https://ferimenty.com/activar/?codigo=ABCD-EFGH y, al terminar, ferimenty://cuenta-vinculada

export const ESQUEMA_APP = 'ferimenty://cuenta-vinculada';
export const SEGUNDOS_ESPERA = 5;

/** Devuelve el código en formato ABCD-EFGH, o null si lo que llegó en `?codigo=` no tiene ese formato. */
export function codigoDeParametro(valor) {
  if (typeof valor !== 'string' || valor.length > 20) return null;
  const limpio = valor.trim().toUpperCase();
  const m = /^([A-Z0-9]{4})-?([A-Z0-9]{4})$/.exec(limpio);
  return m ? `${m[1]}-${m[2]}` : null;
}

/** Texto de la cuenta regresiva: «5 segundos», «1 segundo». */
export function textoSegundos(n) {
  return `${n} ${n === 1 ? 'segundo' : 'segundos'}`;
}
