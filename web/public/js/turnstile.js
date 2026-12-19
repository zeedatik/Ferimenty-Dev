import { ApiError, turnstileSiteKey } from './api.js';

// El sitio de producción sirve la clave pública del widget desde el mismo origen.
let widgetApi;
let config;

function loadWidget() {
  widgetApi ??= new Promise((resolve, reject) => {
    const script = document.createElement('script');
    script.src = 'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit';
    script.onload = () => window.turnstile.ready(() => resolve(window.turnstile));
    script.onerror = () => reject(new Error('No se pudo cargar la verificación.'));
    document.head.append(script);
  });
  return widgetApi;
}

export function challenge(form) {
  config ??= turnstileSiteKey();
  const widget = config.then(async (key) => {
    if (!key) return null;
    const turnstile = await loadWidget();
    const container = document.createElement('div');
    form.querySelector('button[type=submit]').before(container);
    return { turnstile, id: turnstile.render(container, { sitekey: key, action: 'ferimenty' }) };
  });
  // Permite que el formulario presente un error en su propio aviso si falla la carga.
  widget.catch(() => {});
  return {
    async token(fallback) {
      const current = await widget;
      if (!current) return fallback;
      const token = current.turnstile.getResponse(current.id);
      if (!token) throw new ApiError(400, { code: 'captcha_pendiente' });
      return token;
    },
    async reset() {
      const current = await widget.catch(() => null);
      if (current) current.turnstile.reset(current.id);
    },
  };
}
