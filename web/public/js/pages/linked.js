// /activar/listo/: cuenta regresiva visible y apertura de la app por ferimenty://cuenta-vinculada.
// Sin la marca ?ok=1 (quien llega por su cuenta) la página no promete nada ni redirige.
import { $ } from '../ui.js';
import { ESQUEMA_APP, SEGUNDOS_ESPERA, textoSegundos } from '../codigo.js';

const vieneDeVincular = new URLSearchParams(location.search).get('ok') === '1';
const titulo = $('#titulo-listo'), estado = $('#estado-listo'), regresiva = $('#cuenta-regresiva'), segundos = $('#segundos');
const cancelar = $('#cancelar-auto'), ayuda = $('#ayuda-abrir'), abrir = $('#abrir-app');

function abrirApp() {
  // Si el sistema no tiene quien atienda ferimenty://, el navegador no cambia de página: se queda este aviso.
  try { location.href = ESQUEMA_APP; } catch { /* el botón sigue disponible */ }
}

if (!vieneDeVincular) {
  titulo.textContent = 'Todavía no hay una vinculación reciente';
  estado.querySelector('strong').textContent = 'Para vincular tu app, genera un código en Ferimenty.';
  abrir.hidden = true; ayuda.hidden = true;
  const p = document.createElement('p'), a = document.createElement('a');
  a.href = '/activar/'; a.textContent = 'Escribir un código';
  p.append(a); estado.append(p);
} else {
  let restante = SEGUNDOS_ESPERA, timer = null;
  const parar = () => { if (timer) { clearInterval(timer); timer = null; } };
  const pintar = () => { segundos.textContent = textoSegundos(restante); };
  regresiva.hidden = false; cancelar.hidden = false; pintar();
  timer = setInterval(() => {
    restante -= 1;
    if (restante > 0) { pintar(); return; }
    parar(); cancelar.hidden = true;
    regresiva.textContent = 'Si Ferimenty no se abrió, usa el botón «Abrir Ferimenty».';
    abrirApp();
  }, 1000);
  cancelar.addEventListener('click', () => {
    parar(); cancelar.hidden = true;
    regresiva.textContent = 'Listo, no se abrirá sola. Usa el botón «Abrir Ferimenty» cuando quieras.';
  });
}
