#!/usr/bin/env python3
"""Offline tests of .github/check-hot-path-benches.py and its budget."""

from __future__ import annotations

import importlib.util
from pathlib import Path
import re
import tomllib
import unittest

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("check_hot_path_benches", HERE / "check-hot-path-benches.py")
if SPEC is None or SPEC.loader is None:
    raise RuntimeError("cannot import check-hot-path-benches.py")
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)

OUTPUT = """\
Gnuplot not found, using plotters backend
test reference/fnv_table_1mib ... bench:     1,048,576 ns/iter (+/- 2,000)
test waf_body_large/crafted_text_1mib/13.1 ... bench:    94,371,840 ns/iter (+/- 900,000)

test csrf/mask_csrf_token ... bench:         150 ns/iter (+/- 3)
"""


def entry(numerator: str, denominator: str, maximum: float) -> dict:
    return {"numerator": numerator, "denominator": denominator, "max": maximum}


class HotPathBenchesTest(unittest.TestCase):
    def test_parses_bencher_medians_with_thousands_separators(self):
        self.assertEqual(CHECK.parse(OUTPUT), {
            "reference/fnv_table_1mib": 1_048_576.0,
            "waf_body_large/crafted_text_1mib/13.1": 94_371_840.0,
            "csrf/mask_csrf_token": 150.0,
        })

    def test_a_ratio_within_its_limit_passes_and_one_above_fails(self):
        figures = CHECK.parse(OUTPUT)
        ratio = ("waf_body_large/crafted_text_1mib/13.1", "reference/fnv_table_1mib")
        rows, problems = CHECK.verdict(figures, [entry(*ratio, 90.0)])
        self.assertEqual(problems, [])
        self.assertAlmostEqual(rows[0]["value"], 90.0)
        rows, problems = CHECK.verdict(figures, [entry(*ratio, 89.9)])
        self.assertEqual(len(problems), 1)
        self.assertIn("above its limit 89.9 on unknown CPU", problems[0])
        self.assertFalse(rows[0]["ok"])

    def test_a_ratio_without_max_is_only_reported_on_an_uncalibrated_model(self):
        figures = CHECK.parse(OUTPUT)
        ratio = entry("waf_body_large/crafted_text_1mib/13.1", "reference/fnv_table_1mib", 1.0)
        del ratio["max"]
        ratio["cpu"] = {"AMD EPYC 7763 64-Core Processor": 80.0}
        rows, problems = CHECK.verdict(figures, [ratio], "AMD EPYC 9V45 96-Core Processor")
        self.assertEqual(problems, [])
        self.assertIsNone(rows[0]["max"])
        self.assertEqual(rows[0]["source"], "report only: CPU model not calibrated")
        self.assertTrue(rows[0]["ok"])
        report = CHECK.summary(rows, problems, "AMD EPYC 9V45 96-Core Processor", False)
        self.assertIn("1 ratio(s) only reported", report)
        _, problems = CHECK.verdict(figures, [ratio], "AMD EPYC 7763 64-Core Processor")
        self.assertEqual(len(problems), 1)

    def test_a_report_only_ratio_is_never_enforced(self):
        ratio = {"numerator": "a", "denominator": "b", "report_only": True}
        self.assertEqual(CHECK.limits({"ratio": [ratio]}), [ratio])
        rows, problems = CHECK.verdict({"a": 50.0, "b": 1.0}, [ratio], "any")
        self.assertEqual((problems, rows[0]["max"], rows[0]["ok"]), ([], None, True))
        self.assertEqual(rows[0]["source"], "report only: too noisy for a limit")
        self.assertNotIn("only reported", CHECK.summary(rows, problems, "any", False))
        with self.assertRaises(ValueError):
            CHECK.limits({"ratio": [dict(ratio, max=2.0)]})
        with self.assertRaises(ValueError):
            CHECK.limits({"ratio": [dict(ratio, report_only="yes")]})

    def test_a_ratio_below_its_min_fails_on_every_model(self):
        figures = {"a": 2.0, "b": 1.0}
        ratio = dict(entry("a", "b", 3.0), min=2.5)
        rows, problems = CHECK.verdict(figures, [ratio], "any")
        self.assertEqual(problems, ["a / b = 2.000, below its minimum 2.5"])
        self.assertIn("2.5 to 3", CHECK.summary(rows, problems, "any", False))
        _, problems = CHECK.verdict(figures, [dict(ratio, min=1.5)], "any")
        self.assertEqual(problems, [])

    def test_a_cpu_model_limit_replaces_max_on_that_model_only(self):
        figures = CHECK.parse(OUTPUT)
        ratio = entry("waf_body_large/crafted_text_1mib/13.1", "reference/fnv_table_1mib", 99.0)
        ratio["cpu"] = {"AMD EPYC 7763 64-Core Processor": 80.0}
        rows, problems = CHECK.verdict(figures, [ratio], "AMD EPYC 7763 64-Core Processor")
        self.assertEqual(rows[0]["max"], 80.0)
        self.assertEqual(problems, ["waf_body_large/crafted_text_1mib/13.1 / reference/fnv_table_1mib = 90.000, "
                                    "above its limit 80 on AMD EPYC 7763 64-Core Processor"])
        rows, problems = CHECK.verdict(figures, [ratio], "Intel(R) Xeon(R) 6975P-C")
        self.assertEqual((rows[0]["max"], rows[0]["source"], problems), (99.0, "any model", []))

    def test_report_only_enforces_no_limit_but_still_needs_every_benchmark(self):
        figures = CHECK.parse(OUTPUT)
        _, problems = CHECK.verdict(
            figures, [entry("csrf/mask_csrf_token", "reference/fnv_table_1mib", 1e-9)], report_only=True)
        self.assertEqual(problems, [])
        rows, problems = CHECK.verdict(
            figures, [entry("csrf/mask_csrf_token", "reference/rng_base64_64b", 9.0)], report_only=True)
        self.assertEqual(problems, ["csrf/mask_csrf_token / reference/rng_base64_64b: "
                                    "missing reference/rng_base64_64b"])
        self.assertIsNone(rows[0]["value"])

    def test_a_zero_denominator_fails(self):
        _, problems = CHECK.verdict({"a": 5.0, "b": 0.0}, [entry("a", "b", 1.0)])
        self.assertEqual(problems, ["a / b: denominator is 0 ns"])

    def test_suggested_limit_adds_the_margin_and_rounds_up(self):
        self.assertEqual(CHECK.suggested(1.0), 1.1)
        self.assertEqual(CHECK.suggested(90.0), 99.0)
        self.assertEqual(CHECK.suggested(0.8123), 0.894)

    def test_budget_entries_need_every_key_and_a_positive_limit(self):
        with self.assertRaises(ValueError):
            CHECK.limits({})
        with self.assertRaises(ValueError):
            CHECK.limits({"ratio": [{"numerator": "a", "denominator": "b"}]})
        with self.assertRaises(ValueError):
            CHECK.limits({"ratio": [entry("a", "b", 0)]})
        with self.assertRaises(ValueError):
            CHECK.limits({"ratio": [dict(entry("a", "b", 1), cpu={"x": -1})]})
        with self.assertRaises(ValueError):
            CHECK.limits({"ratio": [dict(entry("a", "b", 1), cpu=2)]})
        with self.assertRaises(ValueError):
            CHECK.limits({"ratio": [{"numerator": "a", "denominator": "b", "min": 1.0}]})
        with self.assertRaises(ValueError):
            CHECK.limits({"ratio": [dict(entry("a", "b", 1), min=0)]})

    def test_files_are_read_and_written_in_the_current_directory_only(self):
        self.assertEqual(CHECK.in_current_directory("../../etc/bench.txt"), Path.cwd() / "bench.txt")
        self.assertEqual(CHECK.in_current_directory("bench.txt"), Path.cwd() / "bench.txt")

    def test_cpu_model(self):
        self.assertEqual(CHECK.cpu_model("processor : 0\nmodel name\t: AMD EPYC 7763 64-Core Processor\n"),
                         "AMD EPYC 7763 64-Core Processor")
        self.assertEqual(CHECK.cpu_model("processor : 0\n"), CHECK.UNKNOWN_CPU)

    def test_the_budget_names_only_benchmarks_the_bench_files_define(self):
        """Every ID in the budget is one the two bench files can print."""
        budget = CHECK.limits(tomllib.loads(CHECK.BUDGET.read_text(encoding="utf-8")))
        benches = HERE.parent / "rullst-core" / "benches"
        source = "\n".join((benches / name).read_text(encoding="utf-8")
                           for name in ("waf_bench.rs", "security_baseline_bench.rs"))
        literals = set(re.findall(r'"([A-Za-z0-9_.]+)"', source))
        for item in budget:
            for name in (item["numerator"], item["denominator"]):
                for part in name.split("/"):
                    self.assertIn(part, literals, f"{name}: `{part}` is not in the bench files")


if __name__ == "__main__":
    unittest.main()
