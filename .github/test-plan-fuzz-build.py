#!/usr/bin/env python3
"""Check which fuzz packages a changed file selects, on this repository."""

from __future__ import annotations

import importlib.util
from pathlib import Path
import re
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
SPEC = importlib.util.spec_from_file_location("plan_fuzz_build", HERE / "plan-fuzz-build.py")
PLAN = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PLAN)


class PlanFuzzBuild(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.scopes = PLAN.scopes()

    def affected(self, *paths: str) -> list[str]:
        return PLAN.affected(list(paths), self.scopes)

    def test_a_crate_selects_every_fuzz_package_that_builds_it(self):
        self.assertEqual(self.affected("rullst-connect/src/lib.rs"),
                         ["rullst-connect/fuzz", "rullst-nexus/fuzz", "rullst/fuzz"])
        core = self.affected("rullst-core/src/lib.rs")
        self.assertIn("rullst-ai/fuzz", core)
        self.assertNotIn("rullst-iot/fuzz", core)
        self.assertIn("rullst-orm/fuzz", self.affected("rullst-orm-macros/src/models/delete_ops.rs"))

    def test_a_fuzz_package_and_an_included_file_select_it(self):
        self.assertEqual(self.affected("rullst-orm/fuzz/fuzz_targets/fuzz_audit.rs"), ["rullst-orm/fuzz"])
        self.assertEqual(self.affected("rullst-orm/fuzz/Cargo.lock"), ["rullst-orm/fuzz"])
        # Also when the pull request deletes the file.
        scope = PLAN.Scope("a/fuzz")
        scope.files.add("shared/removed.rs")
        self.assertEqual(PLAN.affected(["shared/removed.rs"], {"a/fuzz": scope}), ["a/fuzz"])

    def test_files_outside_the_fuzz_build_select_nothing(self):
        self.assertEqual(self.affected("docs/src/introduction.md", "CHANGELOG.md", "cargo-rullst/src/lib.rs",
                                       "rullst-iot/tests/any.rs", "rullst-iot/examples/any.rs"), [])

    def test_shared_build_files_select_every_package(self):
        for path in ("Cargo.toml", "rust-toolchain.toml", ".github/fuzz_source_scan.py",
                     ".github/actions/setup-rust-ci/action.yml"):
            with self.subTest(path=path):
                self.assertEqual(self.affected(path), sorted(PLAN.directories()))
        self.assertEqual(self.affected("cargo-rullst/Cargo.toml"), [])

    def test_the_workflow_starts_for_every_crate_a_fuzz_package_reaches(self):
        text = (HERE / "workflows/fuzz-build.yml").read_text(encoding="utf-8")
        block = re.search(r"(?m)^    paths:\n((?:      - .+\n)+)", text).group(1)
        patterns = {line.strip()[2:].strip('"') for line in block.splitlines()}
        packages = {path.split("/", 1)[0] for scope in self.scopes.values() for path in scope.packages}
        self.assertLessEqual({f"{name}/**" for name in packages}, patterns)
        self.assertLessEqual({f"{path}/**" if (PLAN.ROOT / path).is_dir() else path for path in PLAN.GLOBAL}, patterns)


if __name__ == "__main__":
    unittest.main()
