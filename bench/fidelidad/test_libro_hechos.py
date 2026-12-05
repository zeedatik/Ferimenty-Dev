"""Pruebas de libro_hechos.py: extracción determinista y supervivencia por etapa."""
import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("libro_hechos", Path(__file__).with_name("libro_hechos.py"))
lh = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lh)


class Extract(unittest.TestCase):
    def test_colors_counts_sizes_and_absences(self):
        sheet = lh.extract("Una luthier talla un violín de madera clara, no usa clavos sino solo cola, "
                           "pone cuatro cuerdas rojas y toca la nota frente a su aprendiz.")
        self.assertEqual(sheet["subjects"], ["luthier"])
        self.assertIn({"of": "cuerdas", "kind": "count", "value": "4"}, sheet["attributes"])
        self.assertIn({"of": "cuerdas", "kind": "color", "value": "rojas"}, sheet["attributes"])
        self.assertEqual(sheet["absent"], ["clavos"])
        self.assertIsNone(sheet["place"], "«frente a su aprendiz» es una persona, no un lugar")
        self.assertNotIn("clavos", sheet["objects"])

    def test_place_and_proper_names(self):
        sheet = lh.extract("Un ajolote rosado nada en un acuario de museo. Clara lo mira.")
        self.assertEqual(sheet["place"], "acuario")
        self.assertIn("clara", sheet["subjects"])
        self.assertIn({"of": "ajolote", "kind": "color", "value": "rosado"}, sheet["attributes"])

    def test_sin_and_infinitives(self):
        sheet = lh.extract("Sin llave, el doctor abre la puerta. El doctor empieza a mirar el cielo.")
        self.assertEqual(sheet["absent"], ["llave"])
        self.assertNotIn("mirar", sheet["objects"] + sheet["subjects"])

    def test_extraction_is_deterministic(self):
        text = "Un pulpo de ocho brazos toca el piano de cola, sin partitura, en un escenario."
        self.assertEqual(lh.extract(text), lh.extract(text))
        self.assertIn({"of": "brazos", "kind": "count", "value": "8"}, lh.extract(text)["attributes"])


class Survival(unittest.TestCase):
    def project(self):
        beat = {"id": "b01", "texto_narracion": "El pulpo toca el piano con tres tentáculos, sin partitura.",
                "concepto": "octopus plays piano", "escena": {
                    "origen": "llm", "intentos": 1, "estado": "ok",
                    "direction": {"action": "El pulpo toca el piano", "title": "EL PULPO",
                                  "visual_action": {"subject": "pulpo", "verb": "tocar", "must_show": ["piano", "partitura"],
                                                    "resolved": [{"text": "piano", "kind": "prop", "id": "ic-piano", "via": "library"},
                                                                 {"text": "partitura", "kind": "prop", "id": "ic-note", "via": "library"},
                                                                 {"text": "pulpo", "kind": "cast", "id": "defensa", "via": "catalog"}]}},
                    "spec": {"title": {"text": "EL PULPO TOCA"}, "cast": [{"id": "defensa"}], "props": [{"id": "ic-piano"}, {"id": "ic-note"}]},
                    "informe": {"warnings": [{"code": "catalog_gap"}]}}}
        return {"personajes": [{"symbol_id": "defensa", "nombre": "Defensa"}], "beats": [beat]}

    def test_substitution_is_not_survival_and_negation_violation_is_counted(self):
        project = self.project()
        measured = lh.measure_beat(project, project["beats"][0])
        by_word = {f["word"]: f for f in measured["facts"]}
        self.assertTrue(by_word["piano"]["spec"])
        self.assertTrue(by_word["pulpo"]["direction"])
        self.assertTrue(by_word["pulpo"]["spec"], "el título nombra al pulpo")
        self.assertEqual(measured["negation_violations"], ["partitura"])
        metrics = lh.shot_metrics(project, project["beats"][0], measured)
        self.assertEqual(metrics["negation_violations"], 1)
        self.assertTrue(metrics["gap"] and metrics["first_try_valid"])
        self.assertFalse(by_word["pulpo"]["concept"])

    def test_report_and_book_are_written_and_use_the_schema_keys(self):
        with tempfile.TemporaryDirectory() as d:
            source = Path(d) / "pulpo-low.json"
            source.write_text(json.dumps(self.project()))
            lh.main([str(source), "--out", str(Path(d) / "out"), "--model", "m"])
            report = json.loads((Path(d) / "out/metricas.json").read_text())
            schema = json.loads(Path(lh.__file__).with_name("metrics-report.schema.json").read_text())
            shot_keys = set(schema["$defs"]["shot"]["properties"])
            total_keys = set(schema["$defs"]["totals"]["properties"])
            self.assertTrue(set(report["shots"]["pulpo-low/b01"]) <= shot_keys)
            self.assertTrue(set(report["totals"]) <= total_keys)
            self.assertEqual(report["run"]["flags"], [f"extractor={lh.EXTRACTOR_VERSION}"])
            self.assertIn("donde_muere_cada_hecho", json.loads((Path(d) / "out/libro-hechos.json").read_text()))

    def test_projects_with_the_same_file_name_do_not_overwrite_each_other(self):
        with tempfile.TemporaryDirectory() as d:
            paths = []
            for case in ("a", "b"):
                path = Path(d) / case / "proyecto.json"
                path.parent.mkdir()
                path.write_text(json.dumps(Survival().project()))
                paths.append(str(path))
            report, book = lh.build(paths, "x", "m", 1)
            self.assertEqual(sorted(report["shots"]), ["a/proyecto/b01", "b/proyecto/b01"])
            self.assertEqual(sorted(book["idea_en_guion"]), ["a/proyecto", "b/proyecto"])

    def test_a_withdrawn_icon_no_longer_counts_as_drawn(self):
        project = self.project()
        scene = project["beats"][0]["escena"]
        scene["spec"]["props"] = [{"id": "ic-piano"}]  # la guardia retiró «partitura» (ic-note)
        measured = lh.measure_beat(project, project["beats"][0])
        self.assertEqual(measured["negation_violations"], [], "lo retirado ya no viola la negación")
        by_word = {f["word"]: f for f in measured["facts"]}
        self.assertTrue(by_word["piano"]["spec"])
        shown = lh.spec_evidence(project, scene)[0]
        self.assertIn(lh.stem("piano"), shown)
        self.assertNotIn(lh.stem("partitura"), shown, "sigue en visual_action.resolved pero ya no está en la spec")

    def test_the_honest_marker_is_a_fallback_and_content_but_the_subject_is_not_drawn(self):
        project = self.project()
        scene = project["beats"][0]["escena"]
        scene["spec"].update({"cast": [], "props": [], "fragment": None, "title": {"text": "Ilustración pendiente"},
                              "resolution": {"resolved_by": "placeholder",
                                             "placeholder": {"subject": "pulpo", "reason": "sin arte"}}})
        measured = lh.measure_beat(project, project["beats"][0])
        metrics = lh.shot_metrics(project, project["beats"][0], measured)
        self.assertIs(metrics["fallback_honest"], True)
        self.assertIs(metrics["subject_present"], False)
        self.assertIs(metrics["empty_frame"], False)
        self.assertEqual(lh.totals_of({"b01": metrics})["fallback_honest"], 1.0)

    def test_a_missing_subject_without_marker_is_not_honest(self):
        project = self.project()
        scene = project["beats"][0]["escena"]
        scene["spec"].update({"cast": [], "props": [], "title": {"text": "EL PLANO"}})
        metrics = lh.shot_metrics(project, project["beats"][0], lh.measure_beat(project, project["beats"][0]))
        self.assertIs(metrics["subject_present"], False)
        self.assertIs(metrics["fallback_honest"], False)
        self.assertIs(metrics["empty_frame"], True)


if __name__ == "__main__":
    unittest.main()
