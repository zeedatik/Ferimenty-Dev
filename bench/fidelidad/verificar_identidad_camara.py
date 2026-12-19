"""Verifica la autoría y la dirección automática del caso I01 con un modelo local."""
import json
from pathlib import Path
import sys


def comprobar(directorio):
    filas = (directorio / "resultados.jsonl").read_text(encoding="utf-8").splitlines()
    resultado = json.loads(filas[0])
    if resultado["origen"] != "llm" or resultado["fallback"] or not resultado["informe"]["ok"]:
        raise ValueError("El modelo no completó la escena válida sin respaldo")
    escena = json.loads((directorio / "specs/I01.json").read_text(encoding="utf-8"))
    ines, = escena["cast"]
    aspecto = ines["look"]
    esperado = {"hair": "tied", "hair_color": "brown", "garment": "coat", "garment_color": "yellow"}
    if any(aspecto.get(k) != v for k, v in esperado.items()) or ines.get("outfit") != "gafas":
        raise ValueError(f"Identidad inesperada de Inés {ines}")
    if ines["expression"] != "scared" or escena.get("viewpoint") != "turn-left":
        raise ValueError("Faltó el miedo o el giro hacia la izquierda")
    if escena["camera"] != {"move": "push-in", "amount": 2, "anchor": "focus"}:
        raise ValueError(f"Cámara inesperada {escena['camera']}")
    plano = escena["composition"]
    if plano["shot"] != "primer-plano" or plano["anchor"] != "third-right":
        raise ValueError(f"Plano inesperado {plano}")
    foco = escena["framing"]["focus"]
    if not (0.5 < foco["x"] < 1 and 0 < foco["y"] < 1):
        raise ValueError(f"Foco inesperado {foco}")
    if not (directorio / "png/I01.png").is_file():
        raise ValueError("No se encontró la captura del caso I01")
    print("I01 OK. Identidad, miedo, giro, plano y foco verificados.")
    for aviso in resultado["informe"]["warnings"]:
        print(aviso["code"], aviso["message"])


if __name__ == "__main__":
    comprobar(Path(sys.argv[1]))
