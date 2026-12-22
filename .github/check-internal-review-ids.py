#!/usr/bin/env python3
"""Fail when a tracked file carries an identifier of the maintainers' private
review notes (a prefix, a short area code and a number, such as the ones the
notes use for findings).

Comments, docs, changelog fragments and test names describe what the code does;
the private notes are not published, so a reference to one of their entries
tells a reader nothing and leaks how the notes are organised.
"""

import re
import subprocess
import sys

PATTERN = re.compile(r"\b(?:SEC|REL|PERF|DX|RSR)-[A-Z]{1,3}-?[0-9]{1,2}\b")
SELF = ".github/check-internal-review-ids.py"


def main() -> int:
    files = subprocess.run(
        ["git", "ls-files", "-z"], check=True, capture_output=True
    ).stdout.split(b"\0")
    hits = []
    for raw in files:
        name = raw.decode("utf-8", "surrogateescape")
        if not name or name == SELF:
            continue
        try:
            with open(name, "rb") as handle:
                data = handle.read()
        except OSError:
            continue
        if b"\0" in data[:8192]:
            continue
        text = data.decode("utf-8", "replace")
        for number, line in enumerate(text.splitlines(), 1):
            if PATTERN.search(line):
                hits.append(f"{name}:{number}: {line.strip()[:120]}")
    if hits:
        print("Private review identifiers in tracked files (describe the behaviour instead):")
        print("\n".join(hits))
        return 1
    print("No private review identifiers in tracked files.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
