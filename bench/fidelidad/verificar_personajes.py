"""Comprueba la continuidad del reparto en las capturas de personajes-local.json."""
import json
from pathlib import Path
import sys


def comprobar(directorio):
    identidad = None
    for plano in ("P01", "P02", "P03"):
        escena = json.loads((directorio / "specs" / f"{plano}.json").read_text(encoding="utf-8"))
        actores = {actor["id"]: actor for actor in escena["cast"]}
        esperados = {"cuerpo", "defensa"} if plano == "P02" else {"cuerpo"}
        if set(actores) != esperados or len(escena["cast"]) != len(esperados):
            raise ValueError(f"{plano} tiene un reparto inesperado {escena['cast']}")
        ines = actores["cuerpo"]
        aspecto = ines["look"]
        if identidad is None:
            identidad = aspecto
        if (aspecto != identidad or aspecto["hair"] != "curly"
                or aspecto.get("hair_color") != "brown" or aspecto.get("garment_color") != "yellow"
                or ines.get("outfit") != "gafas"):
            raise ValueError(f"{plano} cambió el aspecto de Inés {ines}")
        if "defensa" in actores:
            bruno = actores["defensa"]
            if (bruno.get("outfit") == "gafas" or bruno["look"]["variant"] == aspecto["variant"]
                    or bruno["look"].get("garment_color") != "blue"
                    or bruno["look"].get("hair_color") != "black"):
                raise ValueError(f"{plano} cambió el aspecto de Bruno {bruno}")
        if not (directorio / "png" / f"{plano}.png").read_bytes().startswith(b"\x89PNG\r\n\x1a\n"):
            raise ValueError(f"Falta la captura de {plano}")
        print(plano, aspecto["variant"], ines["pose"], ines["expression"], escena["bg"].get("scene"))


if __name__ == "__main__":
    comprobar(Path(sys.argv[1]))
