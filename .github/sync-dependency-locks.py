#!/usr/bin/env python3
"""Synchronize workspace, fuzz, site, and fixture lockfiles and template action pins."""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FUZZ_TARGETS = ROOT / ".github" / "fuzz-targets.json"
PACKAGE_RE = re.compile(r"^[A-Za-z0-9_-]+$")


def discover_manifests(root: Path = ROOT) -> list[Path]:
    """Return every Cargo.toml manifest that owns a committed Cargo.lock."""

    candidates: list[Path] = [
        root / "Cargo.toml",
        root / "site" / "Cargo.toml",
        root / ".github" / "fixtures" / "iot-microbit-v2" / "firmware" / "Cargo.toml",
        root / ".github" / "fixtures" / "iot-microbit-v2" / "vectors" / "Cargo.toml",
    ]
    fuzz_file = root / ".github" / "fuzz-targets.json"
    if fuzz_file.is_file():
        entries = json.loads(fuzz_file.read_text(encoding="utf-8"))
        for dir_name in sorted({entry["dir"] for entry in entries}):
            candidates.append(root / dir_name / "Cargo.toml")

    seen: set[Path] = set()
    manifests: list[Path] = []
    for candidate in candidates:
        if candidate not in seen and candidate.is_file():
            seen.add(candidate)
            manifests.append(candidate)
    return manifests


def discover_fuzz_manifests(root: Path = ROOT) -> list[Path]:
    """Return unique fuzz Cargo.toml manifests listed in fuzz-targets.json."""

    fuzz_file = root / ".github" / "fuzz-targets.json"
    if not fuzz_file.is_file():
        return []
    entries = json.loads(fuzz_file.read_text(encoding="utf-8"))
    manifests: list[Path] = []
    for dir_name in sorted({entry["dir"] for entry in entries}):
        manifest = root / dir_name / "Cargo.toml"
        if manifest.is_file():
            manifests.append(manifest)
    return manifests


def lockfile_has_package(lock_path: Path, package: str) -> bool:
    """Return True if a Cargo.lock file records an entry for `package`."""

    if not lock_path.is_file():
        return False
    pattern = re.compile(rf'(?:^|\n)name = "{re.escape(package)}"(?:\r?\n|$)')
    return pattern.search(lock_path.read_text(encoding="utf-8")) is not None


def plan_commands(
    root: Path,
    package: str | None,
    sync_fuzz: bool,
    sync_action_pins: bool,
) -> list[list[str]]:
    """Build the ordered commands required to refresh locks and template pins."""

    commands: list[list[str]] = []
    if package:
        if PACKAGE_RE.fullmatch(package) is None:
            raise ValueError(f"invalid package name: {package!r}")
        for manifest in discover_manifests(root):
            lock_path = manifest.with_name("Cargo.lock")
            if lockfile_has_package(lock_path, package):
                commands.append(
                    ["cargo", "update", "--manifest-path", str(manifest), "-p", package]
                )
    if sync_fuzz:
        for manifest in discover_fuzz_manifests(root):
            commands.append(
                ["cargo", "metadata", "--manifest-path", str(manifest), "--format-version", "1"]
            )
    if sync_action_pins:
        commands.append(
            [sys.executable, str(root / ".github" / "sync-template-action-pins.py")]
        )
    return commands


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--list", action="store_true", help="list lockfile-bearing Cargo.toml files")
    parser.add_argument("--package", default="", help="update one crate across all matching lockfiles")
    parser.add_argument("--sync-fuzz", action="store_true", help="refresh fuzz lockfile metadata")
    parser.add_argument("--sync-action-pins", action="store_true", help="sync template action pins")
    parser.add_argument("--dry-run", action="store_true", help="print commands without executing them")
    args = parser.parse_args(argv)

    if args.list:
        for manifest in discover_manifests(ROOT):
            print(manifest.relative_to(ROOT).as_posix())
        return 0

    package = args.package.strip() or None
    try:
        commands = plan_commands(ROOT, package, args.sync_fuzz, args.sync_action_pins)
    except ValueError as error:
        print(f"sync-dependency-locks: {error}", file=sys.stderr)
        return 2

    if not commands:
        print("sync-dependency-locks: nothing requested.")
        return 0

    for command in commands:
        print("+", " ".join(command))
        if args.dry_run:
            continue
        stdout = subprocess.DEVNULL if command[:2] == ["cargo", "metadata"] else None
        subprocess.run(command, cwd=ROOT, check=True, stdout=stdout)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
