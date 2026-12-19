import { t } from "./idioma.js";
export const FORMATOS = {
  "9:16": { nombre: t("Vertical 9:16"), ancho: 1080, alto: 1920, vista: "is-vertical" },
  "16:9": { nombre: t("Horizontal 16:9"), ancho: 1920, alto: 1080, vista: "is-wide" },
  "1:1": { nombre: t("Cuadrado 1:1"), ancho: 1080, alto: 1080, vista: "is-square" },
  "4:5": { nombre: t("Vertical 4:5"), ancho: 1080, alto: 1350, vista: "is-portrait" },
};

export function resolucionValida(aspecto, ancho, alto) {
  return [ancho, alto].every((valor) => Number.isInteger(valor) && valor >= 256 && valor <= 3840 && valor % 2 === 0)
    && ancho * FORMATOS[aspecto].alto === alto * FORMATOS[aspecto].ancho;
}
