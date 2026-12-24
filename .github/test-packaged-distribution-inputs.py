#!/usr/bin/env python3
"""Keep the packaged-distribution path filter equal to what the job copies."""

from __future__ import annotations

import importlib.util
from pathlib import Path
import unittest

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("inputs", HERE / "packaged-distribution-inputs.py")
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class PackagedDistributionInputs(unittest.TestCase):
    def test_every_input_exists(self):
        found = MODULE.all_inputs()
        self.assertGreater(len(found), 30)
        for path in found:
            with self.subTest(path=path):
                target = MODULE.ROOT / path
                self.assertTrue(target.is_dir() if path.endswith("/") else target.is_file())

    def test_the_copied_tests_readme_and_helpers_are_inputs(self):
        patterns = MODULE.all_inputs()
        for path in ("rullst-privacy/README.md", "rullst-privacy/tests/consent.rs",
                     "rullst-privacy/tests/consent/postgres/mod.rs", "rullst-auth/tests/email_login/limits.rs",
                     "rullst-auth/tests/api_tokens/new_case.rs", "rullst-core/tests/storage_s3_live.rs",
                     ".github/fixtures/session-facade.rs", ".github/check-mail-postgres.py",
                     ".github/test-labs-package.sh", ".github/media-upload-tests.mjs",
                     ".github/mutation_contract.py", ".github/release-order.json",
                     ".github/release-preflight.jq", ".github/package-release.sh"):
            with self.subTest(path=path):
                self.assertEqual(MODULE.touches([path], patterns), [path])
        for path in ("README.md", "rullst-privacy/src/lib.rs", "rullst-auth/tests/session_registry.rs",
                     "rullst-auth/README.md", "docs/src/spec.md", ".github/fixtures/session-facade.rs.bak"):
            with self.subTest(path=path):
                self.assertEqual(MODULE.touches([path], patterns), [])

    def test_the_job_text_is_compared_without_comments(self):
        workflow = "jobs:\n  a:\n    x: 1\n  packaged-distribution:\n    # why\n    y: 1\n  b:\n    z: 1\n"
        self.assertEqual(MODULE.job(workflow), "    y: 1\n")
        self.assertEqual(MODULE.job(workflow.replace("why", "else").replace("z: 1", "z: 2")), "    y: 1\n")
        with self.assertRaises(ValueError):
            MODULE.job("jobs:\n  a:\n    x: 1\n")

    def test_copies_are_read_from_the_script(self):
        self.assertEqual(MODULE.inputs('for test in one two; do\n'
                                       '  cp "$repository_root/a/$test.rs" "$b/$test.rs"\n'
                                       'cp -R "$repository_root/a/dir" "$b"\n'
                                       'cp "$repository_root/a/globbed/"*.rs "$b"\n'
                                       'cp "$packages_dir/rullst-x-${version}/README.md" "$b"\n'
                                       'cp "$work_dir/made" "$b"\n'),
                         {"a/one.rs", "a/two.rs", "a/dir/", "a/globbed/", "rullst-x/README.md"})
        for line in ('cp "$repository_root/a/$other.rs" "$b"', 'cp "$packages_dir/$crate/README.md" "$b"'):
            with self.subTest(line=line), self.assertRaises(ValueError):
                MODULE.inputs(line)


if __name__ == "__main__":
    unittest.main()
