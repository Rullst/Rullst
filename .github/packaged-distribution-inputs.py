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

from collections.abc import Iterable
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ".github/test-packaged-distribution.sh"
WORKFLOW = ".github/workflows/ci.yml"
JOB = "packaged-distribution"

LOOP = re.compile(r"for ([a-z_]+) in ([A-Za-z0-9_ -]+); do")
REPOSITORY = re.compile(r'"\$repository_root/([^"]+)"(\*\.rs)?')
COPIES = re.compile(r"(?:^|[\s;&|(])(?:cp|mv|ln|install|rsync|tar|cat|dd)\s")
SOURCE = re.compile(r"\$\{?(?:repository_root|packages_dir)\}?/")
ARCHIVE = re.compile(r'"\$packages_dir/([a-z-]+)-\$\{version\}/([^"]+)"')


def inputs(text: str) -> set[str]:
    """Patterns of the repository files `text` copies or runs: a path, or a
    directory followed by `/`."""
    found: set[str] = set()
    names: dict[str, list[str]] = {}
    # A command split with backslashes is read as one line.
    for number, line in enumerate(re.sub(r"\\\n\s*", "", text).splitlines(), 1):
        line = line.strip()
        if loop := LOOP.fullmatch(line):
            names[loop[1]] = loop[2].split()
            continue
        copies = re.match(r"cp( -R)? ", line)
        if not copies and not re.match(r"(bash|python3|node) \"\$repository_root/", line):
            # Any other use of a repository or archive file by a command that
            # copies: `install`, `rsync`, a `cp` after `&&` or with options.
            if not line.startswith("#") and COPIES.search(line) and SOURCE.search(line):
                raise ValueError(f"line {number}: unknown copy: {line}")
            continue
        source = line[copies.end():] if copies else line.split(" ", 1)[1]
        if match := REPOSITORY.match(source):
            path = match[1] if match[2] is None else match[1].rstrip("/") + "/"
            if copies and copies[1]:
                path = path.rstrip("/") + "/"
        elif match := ARCHIVE.match(source):
            path = f"{match[1]}/{match[2]}"
        elif copies and not SOURCE.search(line):
            continue  # a file the job made itself
        else:
            raise ValueError(f"line {number}: unknown input: {line}")
        variables = re.findall(r"\$\{?([a-z_]+)\}?", path)
        if len(variables) > 1 or any(name not in names for name in variables):
            raise ValueError(f"line {number}: unknown variable: {line}")
        for value in names[variables[0]] if variables else [""]:
            found.add(re.sub(r"\$\{?[a-z_]+\}?", value, path))
    return found


def named(text: str, root: Path = ROOT, changed: Iterable[str] = ()) -> set[str]:
    """The files and actions of `.github/` that `text` names, and the modules it
    imports, when they exist or `changed` lists them (a deleted file)."""
    changed = set(changed)
    paths = {match.rstrip(".") for match in re.findall(r"\.github/[A-Za-z0-9_./-]+", text)}
    paths |= {f".github/{module}.py" for module in re.findall(r"(?m)^(?:from|import) ([a-z_]+)", text)}
    found = {path for path in paths if (root / path).is_file() or path in changed}
    directories = {f"{path}/" for path in paths if not path.endswith("/")}
    return found | {path for path in directories
                    if (root / path).is_dir() or any(item.startswith(path) for item in changed)}


def job(workflow: str) -> str:
    """The text of the job in ci.yml, without its comments."""
    body = re.search(rf"(?ms)^  {JOB}:\n(.*?)(?=^  [a-z][a-z0-9-]*:\n|\Z)", workflow)
    if body is None:
        raise ValueError(f"{WORKFLOW} has no {JOB} job")
    return re.sub(r"(?m)^ *#.*\n", "", body[1])


def settings(workflow: str) -> tuple[str, str]:
    """What ci.yml gives the job: its own text and the workflow's `env`."""
    env = re.search(r"(?m)^env:\n((?:[ #].*\n|\n)*)", workflow)
    return job(workflow), re.sub(r"(?m)^ *#.*\n", "", env[1]) if env else ""


def all_inputs(root: Path = ROOT, changed: Iterable[str] = ()) -> set[str]:
    found = named(job((root / WORKFLOW).read_text(encoding="utf-8")), root, changed)
    pending = sorted(found)
    while pending:
        path = pending.pop()
        if not path.endswith((".sh", ".py")) or not (root / path).is_file():
            continue
        text = (root / path).read_text(encoding="utf-8")
        new = named(text, root, changed) | (inputs(text) if path.endswith(".sh") else set())
        pending += sorted(new - found)
        found |= new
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
        hits = touches(changed, all_inputs(changed=changed))
        # ci.yml changes often; only what reaches this job matters here.
        if WORKFLOW in changed:
            before = subprocess.run(["git", "show", f"HEAD^1:{WORKFLOW}"], cwd=ROOT, check=True,
                                    capture_output=True, text=True).stdout
            if settings(before) != settings((ROOT / WORKFLOW).read_text(encoding="utf-8")):
                hits.append(f"{WORKFLOW} ({JOB})")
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
