#!/usr/bin/env python3
"""List the fuzz packages whose build a pull request can break.

fuzz-build.yml compiles them; the campaigns of fuzzing.yml run by hand before a
release. A package is listed when the pull request changes a crate it reaches
through path dependencies, a file those sources include, or a file every fuzz
build reads. Cargo test, bench and example targets of a crate are not part of
the fuzz build. When the comparison fails, every package is listed.

Writes `directories=<space-separated list>` to $GITHUB_OUTPUT.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess

from fuzz_build_graph import NON_LIBRARY_DIRECTORIES, Graph, Scope
from fuzz_source_scan import under

ROOT = Path(__file__).resolve().parent.parent
INVENTORY = ".github/fuzz-targets.json"
# Read by every fuzz build (the crates inherit dependencies from the root
# manifest), and what decides or runs this check.
GLOBAL = (".cargo", "Cargo.toml", "rust-toolchain.toml", INVENTORY, ".github/actions/setup-rust-ci",
          ".github/fuzz_build_graph.py", ".github/fuzz_source_scan.py", ".github/plan-fuzz-build.py",
          ".github/workflows/fuzz-build.yml")


def git(*args: str, root: Path = ROOT) -> bytes:
    return subprocess.run(["git", *args], cwd=root, check=True, capture_output=True).stdout


def compiled(path: str, scope: Scope) -> bool:
    if any(under(path, item) for item in scope.files):
        return True
    # The innermost package: a fuzz package lies inside the crate it tests, and
    # another crate's fuzz package is not part of this build.
    owner = max((item for item in scope.packages if under(path, item)), key=len, default=None)
    return owner is not None and path[len(owner) + 1:].split("/", 1)[0] not in (*NON_LIBRARY_DIRECTORIES, "fuzz")


def affected(changed: list[str], scopes: dict[str, Scope]) -> list[str]:
    if any(under(path, item) for path in changed for item in GLOBAL):
        return sorted(scopes)
    return sorted(directory for directory, scope in scopes.items()
                  if any(compiled(path, scope) for path in changed))


def scopes(root: Path = ROOT) -> dict[str, Scope]:
    files = {}
    for entry in filter(None, git("ls-tree", "-rz", "HEAD", root=root).split(b"\0")):
        meta, path = entry.split(b"\t", 1)
        mode, _, oid = meta.decode().split()
        files[path.decode()] = (mode, oid)
    return Graph(files, root, directories(root)).scopes()


def directories(root: Path = ROOT) -> set[str]:
    return {item["dir"] for item in json.loads((root / INVENTORY).read_text(encoding="utf-8"))}


def main() -> int:
    selected = sorted(directories())
    try:
        if os.environ.get("GITHUB_EVENT_NAME") == "pull_request":
            # The pull-request merge commit and its base parent.
            changed = git("diff", "--name-only", "--no-renames", "-z", "HEAD^1", "HEAD").decode().split("\0")
            selected = affected([path for path in changed if path], scopes())
    except (subprocess.CalledProcessError, OSError, ValueError, KeyError) as error:
        print(f"::warning::{error}; compiling every fuzz package.")
    print("\n".join(selected) or "No fuzz package builds a changed file.")
    if output := os.environ.get("GITHUB_OUTPUT"):
        with open(output, "a", encoding="utf-8") as file:
            file.write(f"directories={' '.join(selected)}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
