#!/usr/bin/env python3
"""Prepara dos tandas ciegas y una clave privada desde imágenes existentes."""

import argparse
import csv
import json
import random
import secrets
import subprocess
from pathlib import Path

COLUMNS = 3
PER_PAGE = 12
CELL_W, CELL_H, GAP = 270, 300, 8
CRITERIA = ("sujeto", "accion", "objeto_clave", "lugar", "ausencia_de_ajenos")


def montage(frames, output):
    command = ["ffmpeg", "-nostdin", "-v", "error", "-filter_complex_threads", "1"]
    filters, coords = [], []
    for i, frame in enumerate(frames):
        command.extend(["-i", str(frame["png"])])
        filters.append(
            f"[{i}:v]scale={CELL_W}:{CELL_H}:force_original_aspect_ratio=decrease,"
            f"pad={CELL_W}:{CELL_H}:(ow-iw)/2:(oh-ih)/2:color=0x181818,setsar=1[t{i}]"
        )
        coords.append(f"{(i % COLUMNS) * (CELL_W + GAP)}_{(i // COLUMNS) * (CELL_H + GAP)}")
    if len(frames) > 1:
        slots = "".join(f"[t{i}]" for i in range(len(frames)))
        filters.append(f"{slots}xstack=inputs={len(frames)}:layout={'|'.join(coords)}:fill=0x303030[sheet]")
        output_stream = "[sheet]"
    else:
        output_stream = "[t0]"
    command.extend(["-filter_complex", ";".join(filters), "-map", output_stream,
                    "-frames:v", "1", "-threads:v", "1", "-update", "1", str(output)])
    subprocess.run(command, check=True)


def blind_batch(frames, output, label):
    directory = output / label
    directory.mkdir()
    mapping = []
    with (directory / "rubrica.csv").open("w", encoding="utf-8", newline="") as handle:
        fields = ("hoja", "fila", "columna", "narracion", *CRITERIA, "codigo_F1_F10", "nota")
        writer = csv.DictWriter(handle, fieldnames=fields)
        writer.writeheader()
        for start in range(0, len(frames), PER_PAGE):
            page = frames[start:start + PER_PAGE]
            filename = f"hoja-{start // PER_PAGE + 1:02}.png"
            montage(page, directory / filename)
            for i, frame in enumerate(page):
                address = {"hoja": filename, "fila": i // COLUMNS + 1, "columna": i % COLUMNS + 1}
                writer.writerow({**address, "narracion": frame["narracion"]})
                mapping.append({**address, "id": frame["id"], "version": frame["version"]})
    return mapping


def create(manifest, output, seed=None):
    frames = json.loads(manifest.read_text(encoding="utf-8"))
    labels = []
    for frame in frames:
        source = manifest.parent / frame["png"]
        if not source.is_file():
            raise ValueError(f"PNG fuera de la muestra o ausente: {source}")
        frame["png"] = source
        labels.append((frame["id"], frame["version"]))
    if not labels or len(set(labels)) != len(labels):
        raise ValueError("Se requiere una muestra no vacía, con pares id y versión únicos.")
    output.mkdir(parents=True)
    rng = random.Random(seed if seed is not None else secrets.randbits(64))
    first, second = list(frames), list(frames)
    rng.shuffle(first)
    rng.shuffle(second)
    if first == second and len(second) > 1:
        second = second[1:] + second[:1]
    mapping = {
        label: blind_batch(shuffled, output, label)
        for label, shuffled in [("tanda-1", first), ("tanda-2", second)]
    }
    (output / "clave-privada.json").write_text(
        json.dumps(mapping, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path, help="Lista JSON con id, version, narracion y png por cuadro")
    parser.add_argument("output", type=Path, help="Directorio nuevo para ambas tandas y su clave privada")
    parser.add_argument("--seed", type=int, help="Fija el barajado para reproducir una corrida")
    args = parser.parse_args()
    create(args.manifest, args.output, args.seed)


if __name__ == "__main__":
    main()
