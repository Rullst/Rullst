#!/usr/bin/env python3
"""Unit tests for .github/sync-dependency-locks.py."""

from __future__ import annotations

import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("sync-dependency-locks.py")
SPEC = importlib.util.spec_from_file_location("sync_dependency_locks", SCRIPT)
if SPEC is None or SPEC.loader is None:
    raise RuntimeError(f"cannot import {SCRIPT}")
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


class SyncDependencyLocksTests(unittest.TestCase):
    def test_discovers_all_repository_manifests(self) -> None:
        root = Path(__file__).resolve().parent.parent
        manifests = {path.relative_to(root).as_posix() for path in MODULE.discover_manifests(root)}
        expected = {
            "Cargo.toml",
            "site/Cargo.toml",
            ".github/fixtures/iot-microbit-v2/firmware/Cargo.toml",
            ".github/fixtures/iot-microbit-v2/vectors/Cargo.toml",
            "rullst/fuzz/Cargo.toml",
            "rullst-security/fuzz/Cargo.toml",
        }
        self.assertLessEqual(expected, manifests)
        self.assertEqual(len(manifests), 15)

    def test_rejects_invalid_package_names(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with self.assertRaises(ValueError):
                MODULE.plan_commands(root, "serde;rm -rf /", False, False)
            with self.assertRaises(ValueError):
                MODULE.plan_commands(root, "../bad", False, False)

    def test_plans_package_update_only_for_matching_locks(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / ".github" / "fuzz-targets.json").parent.mkdir(parents=True)
            (root / ".github" / "fuzz-targets.json").write_text(
                '[{"dir": "crate-a/fuzz", "target": "t"}]\n', encoding="utf-8"
            )
            (root / "Cargo.toml").write_text('[workspace]\n', encoding="utf-8")
            (root / "Cargo.lock").write_text('[[package]]\nname = "qrcode"\n', encoding="utf-8")
            (root / "site").mkdir()
            (root / "site" / "Cargo.toml").write_text('[package]\nname = "s"\n', encoding="utf-8")
            (root / "site" / "Cargo.lock").write_text('[[package]]\nname = "serde"\n', encoding="utf-8")
            (root / "crate-a" / "fuzz").mkdir(parents=True)
            (root / "crate-a" / "fuzz" / "Cargo.toml").write_text('[package]\nname = "f"\n', encoding="utf-8")
            (root / "crate-a" / "fuzz" / "Cargo.lock").write_text(
                '[[package]]\nname = "qrcode"\n', encoding="utf-8"
            )

            commands = MODULE.plan_commands(root, "qrcode", sync_fuzz=True, sync_action_pins=True)
            self.assertEqual(
                commands,
                [
                    ["cargo", "update", "--manifest-path", str(root / "Cargo.toml"), "-p", "qrcode"],
                    [
                        "cargo",
                        "update",
                        "--manifest-path",
                        str(root / "crate-a" / "fuzz" / "Cargo.toml"),
                        "-p",
                        "qrcode",
                    ],
                    [
                        "cargo",
                        "metadata",
                        "--manifest-path",
                        str(root / "crate-a" / "fuzz" / "Cargo.toml"),
                        "--format-version",
                        "1",
                    ],
                    [sys.executable, str(root / ".github" / "sync-template-action-pins.py")],
                ],
            )


if __name__ == "__main__":
    unittest.main()
