"""Pruebas aisladas del traslado de un proyecto entre perfiles SQLite."""
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import runpy
import sqlite3
import tempfile
import unittest

module = runpy.run_path(str(Path(__file__).resolve().parents[1] / "copy-project.py"))
copy_project = module["copy_project"]


class CopyProject(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        base = Path(tmp.name)
        self.root = base / "perfil con espacios"
        self.dest = base / "copia"
        self.folder = self.root / "proyectos/p1"
        self.folder.mkdir(parents=True)
        self.db = self.root / "ferimenty.db"

        def resource(name):
            path = self.folder / name
            path.parent.mkdir(exist_ok=True)
            path.write_bytes(name.encode())
            return dict(ruta=name, sha256=hashlib.sha256(name.encode()).hexdigest())

        beat = dict(id="b1", audio=resource("audio/voz.wav"),
                    escena=dict(png=resource("png/uno.png")),
                    visual_split=dict(scene_after=dict(png=resource("png/dos.png"))))
        self.doc = json.dumps(dict(id="p1", version=7, beats=[beat]))
        with closing(sqlite3.connect(self.db)) as db:
            db.executescript(module["SCHEMA"].read_text(encoding="utf-8"))
            db.execute("PRAGMA user_version=1")
            for project in ("p1", "p2"):
                db.execute("INSERT INTO projects VALUES(?,7,'nombre','estado',1,?)",
                           (project, self.doc))
            db.execute("INSERT INTO jobs VALUES('j','p1','done',0,'{}')")
            db.execute("INSERT INTO events VALUES('p1',1,0,'{}')")
            db.commit()

    def test_reopen_only_selected_project_and_finished_files(self):
        (self.folder / "work").mkdir()
        for name in ["work/cache", "ia-control.json", "png/.uno.10.2.tmp"]:
            (self.folder / name).write_bytes(b"privado")
        copy_project(self.root, "p1", self.dest)
        with closing(sqlite3.connect(self.dest / "ferimenty.db")) as db:
            self.assertEqual(db.execute("PRAGMA user_version").fetchone(), (1,))
            self.assertEqual(db.execute("SELECT id,doc FROM projects").fetchall(), [("p1", self.doc)])
            self.assertEqual(db.execute("SELECT * FROM jobs").fetchall(), [])
            self.assertEqual(db.execute("SELECT * FROM events").fetchall(), [])
        manifest = json.loads((self.dest / "copy-manifest.json").read_text())
        expected = {"audio/voz.wav", "png/uno.png", "png/dos.png"}
        self.assertEqual(set(manifest["files"]), expected)
        target = self.dest / "proyectos/p1"
        self.assertEqual({p.relative_to(target).as_posix() for p in target.rglob("*") if p.is_file()}, expected)

    def test_changed_second_shot_leaves_no_partial_copy(self):
        (self.folder / "png/dos.png").write_bytes(b"otra toma")
        with self.assertRaisesRegex(ValueError, "huella"):
            copy_project(self.root, "p1", self.dest)
        self.assertEqual(list(self.dest.parent.iterdir()), [self.root])

    def test_never_overwrite_or_nest(self):
        self.dest.mkdir()
        for dest in (self.dest, self.root / "anidada"):
            with self.assertRaises(ValueError):
                copy_project(self.root, "p1", dest)

    @unittest.skipUnless(os.name == "posix", "requiere enlaces sin privilegios")
    def test_reject_indirect_resource_and_database(self):
        link = self.folder / "enlace"
        link.symlink_to(self.db)
        with self.assertRaisesRegex(ValueError, "enlace"):
            copy_project(self.root, "p1", self.dest)
        link.unlink()
        self.db.symlink_to(self.db.rename(self.root / "real.db"))
        with self.assertRaisesRegex(ValueError, "indirecta"):
            copy_project(self.root, "p1", self.dest)
        self.assertFalse(self.dest.exists())


if __name__ == "__main__":
    unittest.main()
