#!/usr/bin/env python3
"""Copia un proyecto local de Ferimenty a un perfil nuevo, sin trabajos ni cuentas."""
import argparse
from contextlib import closing
import hashlib
import json
from pathlib import Path
import re
import shutil
import sqlite3
import tempfile


def digest(path):
    value = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            value.update(chunk)
    return value.hexdigest()


SCHEMA = Path(__file__).resolve().parents[1] / "crates/ferimenty-adapter-sqlite/src/v1.sql"


def project_files(folder, relative=Path()):
    # iterdir propaga errores de lectura. No recorrer trabajos ni copiar escrituras en curso.
    for path in sorted((folder / relative).iterdir()):
        rel = relative / path.name
        if not relative.parts and path.name in {"work", "ia-control.json"}:
            continue
        if path.is_symlink() or path.resolve(strict=True) != path:
            raise ValueError(f"enlace en {rel}")
        if path.is_dir():
            yield rel, True
            yield from project_files(folder, rel)
        elif not path.is_file():
            raise ValueError(f"archivo especial en {rel}")
        elif not path.name.endswith(".tmp"):
            yield rel, False


def copy_project(root, project, dest):
    if not re.fullmatch(r"[a-zA-Z0-9_-]{1,100}", project):
        raise ValueError("identificador no válido")
    root = root.resolve(strict=True)
    dest = dest.absolute()
    if dest.exists() or dest.is_symlink() or dest.resolve().is_relative_to(root):
        raise ValueError("elige una carpeta nueva fuera del perfil de origen")
    folder = root / "proyectos" / project
    if folder.resolve(strict=True) != folder:
        raise ValueError("directorio del proyecto indirecto")
    query = "SELECT id,version,nombre,estado,actualizado_us,doc FROM projects WHERE id=?"
    source_db = root / "ferimenty.db"
    if source_db.resolve(strict=True) != source_db or not source_db.is_file():
        raise ValueError("base de origen indirecta o no regular")
    database = source_db.as_uri() + "?mode=ro"
    with closing(sqlite3.connect(database, uri=True)) as src, tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        if src.execute("PRAGMA user_version").fetchone() != (1,):
            raise ValueError("versión de base no admitida")
        row = src.execute(query, (project,)).fetchone()
        if not row:
            raise ValueError("el proyecto no está en la base indicada")
        doc = json.loads(row[-1])
        if doc["id"] != project or doc["version"] != row[1]:
            raise ValueError("la revisión del documento no coincide")
        profile = Path(tmp) / "perfil"
        target = profile / "proyectos" / project
        target.mkdir(parents=True, mode=0o700)
        profile.chmod(0o700)
        hashes = {}
        for rel, directory in project_files(folder):
            path = folder / rel
            copied = target / rel
            if directory:
                copied.mkdir()
                continue
            shutil.copyfile(path, copied)
            hashes[rel.as_posix()] = digest(copied)
            if digest(path) != hashes[rel.as_posix()]:
                raise ValueError(f"cambió el recurso {rel}")
        for beat in doc["beats"]:
            scene = beat.get("escena") or {}
            after = (beat.get("visual_split") or {}).get("scene_after") or {}
            for asset in (beat.get("audio"), scene.get("png"), after.get("png")):
                if asset is not None and (asset["ruta"] not in hashes or hashes[asset["ruta"]] != asset["sha256"]):
                    raise ValueError(f"falta un recurso vigente o su huella difiere en {beat['id']}")
        if src.execute(query, (project,)).fetchone() != row:
            raise ValueError("el proyecto cambió durante la copia")
        # Usar solo la migración del repositorio, nunca ejecutar SQL procedente del perfil.
        schema = SCHEMA.read_text(encoding="utf-8")
        db = profile / "ferimenty.db"
        with closing(sqlite3.connect(db)) as dst:
            dst.executescript(schema)
            dst.execute("PRAGMA user_version=1")
            dst.execute("INSERT INTO projects VALUES(?,?,?,?,?,?)", row)
            dst.commit()
        with closing(sqlite3.connect(db.as_uri()+"?mode=ro", uri=True)) as check:
            if check.execute("PRAGMA integrity_check").fetchone() != ("ok",) or check.execute(query, (project,)).fetchone() != row:
                raise ValueError("falló la reapertura")
        result = dict(project_id=project, revision=row[1], scenes=len(doc["beats"]),
                      document_sha256=hashlib.sha256(row[-1].encode()).hexdigest(), files=hashes)
        (profile / "copy-manifest.json").write_text(json.dumps(result, indent=2))
        if dest.exists() or dest.is_symlink():
            raise FileExistsError(dest)
        profile.rename(dest)
        print(f"{project} · revisión {row[1]} · {len(hashes)} archivos verificados")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("project_id")
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    copy_project(args.source, args.project_id, args.destination)
