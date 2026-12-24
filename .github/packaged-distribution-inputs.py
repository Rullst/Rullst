#!/usr/bin/env python3
"""Whether a pull request changes a file the packaged-distribution job copies.

The job builds the release archives and compiles tests, fixtures and a README
of this repository against them outside the workspace. It takes about 20
minutes, so an ordinary pull request runs it only when one of those files, or
a script the job calls, changes. The files are read from the job's scripts, so
a new copy needs no second list; a copy this parser does not understand is an
error (test-packaged-distribution-inputs.py runs on every pull request).

Writes `packaged_inputs=true|false` to $GITHUB_OUTPUT. When the comparison
fails, the job runs.
"""

from __future__ import annotations

import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ".github/test-packaged-distribution.sh"
# The scripts of the job in ci.yml that come before it.
JOB_SCRIPTS = (".github/package-release.sh", ".github/audit-packages.sh")

LOOP = re.compile(r"for ([a-z_]+) in ([A-Za-z0-9_ -]+); do")
REPOSITORY = re.compile(r'"\$repository_root/([^"]+)"(\*\.rs)?')
ARCHIVE = re.compile(r'"\$packages_dir/([a-z-]+)-\$\{version\}/([^"]+)"')


def inputs(text: str) -> set[str]:
    """Patterns of the repository files `text` copies or runs: a path, or a
    directory followed by `/`."""
    found: set[str] = set()
    names: dict[str, list[str]] = {}
    for number, line in enumerate(text.splitlines(), 1):
        line = line.strip()
        if loop := LOOP.fullmatch(line):
            names[loop[1]] = loop[2].split()
            continue
        copies = re.match(r"cp( -R)? ", line)
        if not copies and not re.match(r"(bash|python3|node) \"\$repository_root/", line):
            continue
        source = line[copies.end():] if copies else line.split(" ", 1)[1]
        if match := REPOSITORY.match(source):
            path = match[1] if match[2] is None else match[1].rstrip("/") + "/"
            if copies and copies[1]:
                path = path.rstrip("/") + "/"
        elif match := ARCHIVE.match(source):
            path = f"{match[1]}/{match[2]}"
        elif copies and not source.startswith('"$repository_root') and not source.startswith('"$packages_dir'):
            continue  # a file the job made itself
        else:
            raise ValueError(f"line {number}: unknown input: {line}")
        variables = re.findall(r"\$\{?([a-z_]+)\}?", path)
        if len(variables) > 1 or any(name not in names for name in variables):
            raise ValueError(f"line {number}: unknown variable: {line}")
        for value in names[variables[0]] if variables else [""]:
            found.add(re.sub(r"\$\{?[a-z_]+\}?", value, path))
    return found


def all_inputs(root: Path = ROOT) -> set[str]:
    found = {SCRIPT, *JOB_SCRIPTS}
    pending = [SCRIPT]
    while pending:
        for path in inputs((root / pending.pop()).read_text(encoding="utf-8")) - found:
            found.add(path)
            if path.endswith(".sh"):
                pending.append(path)
    return found


def touches(changed: list[str], patterns: set[str]) -> list[str]:
    return [path for path in changed
            if any(path == item or item.endswith("/") and path.startswith(item) for item in patterns)]


def main() -> int:
    required = True
    try:
        # The pull-request merge commit and its base parent.
        changed = subprocess.run(["git", "diff", "--name-only", "--no-renames", "HEAD^1", "HEAD"], cwd=ROOT,
                                 check=True, capture_output=True, text=True).stdout.splitlines()
        hits = touches(changed, all_inputs())
        required = bool(hits)
        print("\n".join(hits) or "No input of the packaged distribution changed.")
    except (subprocess.CalledProcessError, OSError, ValueError) as error:
        print(f"::warning::{error}; the packaged-distribution job runs.")
    if output := os.environ.get("GITHUB_OUTPUT"):
        with open(output, "a", encoding="utf-8") as file:
            file.write(f"packaged_inputs={str(required).lower()}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
