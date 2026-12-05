"""Pruebas de trace_tokens.py con una traza sintética."""
import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("trace_tokens", Path(__file__).with_name("trace_tokens.py"))
tt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tt)


def row(role, scope, tin, tout, system=3000, user=7000, error=False):
    response = {"error": "x"} if error else {"content": "{}", "tokens_in": tin, "tokens_out": tout,
                                              "truncated": False, "context_used": (tin + tout) / 8192}
    return {"role": role, "scope": scope, "model": "m", "request": {"system_chars": system, "user_chars": user},
            "response": response}


class TraceTokens(unittest.TestCase):
    def test_summary_flags_budget_cache_and_errors(self):
        rows = [row("scene_director", "b01", 2000, 300), row("scene_director", "b02", 2400, 700),
                row("scene_director", "b03", 100, 50), row("scene_director", None, 0, 0, error=True),
                row("segmenter", "b01", 2500, 300)]
        s = tt.summarize(rows)["scene_director"]
        self.assertEqual((s["llamadas"], s["con_error"], s["posible_cache"], s["sin_plano"]), (4, 1, 1, 1))
        self.assertEqual(s["tokens_in_max"], 2400)
        self.assertEqual(s["fuera_de_presupuesto"], {"tokens_in": 1, "tokens_out": 1})
        self.assertIsNone(tt.summarize(rows)["segmenter"]["presupuesto"])

    def test_split_is_proportional_to_chars_and_adds_up(self):
        system, user = tt.split_tokens(row("scene_director", "b01", 2000, 1, system=3000, user=7000))
        self.assertEqual((system, user), (600, 1400))

    def test_metrics_report_keeps_the_largest_attempt_per_role(self):
        rows = [row("scene_director", "b01", 1500, 100), row("scene_director", "b01", 2000, 300)]
        report = tt.metrics_report(rows, "f01", 2)
        self.assertEqual(report["shots"]["b01"]["prompt_tokens"]["scene_director"], [600, 1400, 300])
        self.assertEqual(report["run"], {"case_set": "f01", "model": "m", "run": 2})

    def test_main_reads_a_directory_and_writes_metrics(self):
        with tempfile.TemporaryDirectory() as d:
            directory = Path(d)
            (directory / "llm-trace.jsonl").write_text(json.dumps(row("scene_author", "b01", 2000, 500)) + "\n")
            out = directory / "m.json"
            tt.main([str(directory), "--metrics", str(out)])
            self.assertIn("b01", json.loads(out.read_text())["shots"])


if __name__ == "__main__":
    unittest.main()
