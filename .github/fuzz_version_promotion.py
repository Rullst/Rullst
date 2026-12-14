"""Fail-closed normalization for same-version prerelease-to-stable promotions.

When a release candidate promotes to its exact stable version (`X.Y.Z-rc.N` ->
`X.Y.Z`, or `rc.1` -> `rc.2`) with zero Rust source changes and zero external
dependency changes, only the internal `rullst*` version strings inside root
`Cargo.toml`, workspace crate manifests, and `*/fuzz/Cargo.lock` change.
Normalization is text-preserving and re-verified against `tomllib.loads` so any
external dependency, profile, feature, comment, or base-version change still
invalidates fuzz evidence.
"""

from __future__ import annotations

import copy
import hashlib
import re
import tomllib

INTERNAL_PRERELEASE = re.compile(r"^(\d+\.\d+\.\d+)-(?:alpha|beta|rc)\.\d+$")
DEP_SECTIONS = ("dependencies", "dev-dependencies", "build-dependencies")


def git_blob_sha(data: bytes) -> str:
    """Return Git's blob object ID so un-normalized files keep their exact OID."""
    header = f"blob {len(data)}\0".encode("ascii")
    return hashlib.sha1(header + data).hexdigest()


def canonical_internal_version(value: object, *, allow_eq_prefix: bool) -> tuple[str, str] | None:
    """Strip `-(alpha|beta|rc).N` from a single X.Y.Z version string, if present."""
    if not isinstance(value, str):
        return None
    if allow_eq_prefix and value.startswith("="):
        prefix, raw = "=", value[1:]
    else:
        prefix, raw = "", value
    match = INTERNAL_PRERELEASE.fullmatch(raw)
    if match is None:
        return None
    return value, f"{prefix}{match.group(1)}"


def strip_manifest_internal_prereleases(manifest: dict) -> dict:
    """Canonicalize `[package].version` and internal path-dep versions in a dict."""
    updated = copy.deepcopy(manifest)
    package = updated.get("package")
    if isinstance(package, dict):
        pair = canonical_internal_version(package.get("version"), allow_eq_prefix=False)
        if pair is not None:
            package["version"] = pair[1]

    def rewrite_table(table: object) -> None:
        if not isinstance(table, dict):
            return
        for spec in table.values():
            if not isinstance(spec, dict) or not isinstance(spec.get("path"), str):
                continue
            pair = canonical_internal_version(spec.get("version"), allow_eq_prefix=True)
            if pair is not None:
                spec["version"] = pair[1]

    for section in DEP_SECTIONS:
        rewrite_table(updated.get(section))
    targets = updated.get("target")
    if isinstance(targets, dict):
        for cfg_table in targets.values():
            if isinstance(cfg_table, dict):
                for section in DEP_SECTIONS:
                    rewrite_table(cfg_table.get(section))
    return updated


def _section_header(line: str) -> str | None:
    stripped = line.split("#", 1)[0].strip()
    if stripped.startswith("[") and stripped.endswith("]") and not stripped.startswith("[["):
        return stripped[1:-1].strip()
    return None


def _is_dependency_section(section: str | None) -> bool:
    if section is None:
        return False
    if section in DEP_SECTIONS:
        return True
    return section.startswith("target.") and section.rsplit(".", 1)[-1] in DEP_SECTIONS


def normalize_root_manifest(raw: bytes) -> bytes:
    """Canonicalize internal `=X.Y.Z-(alpha|beta|rc).N` workspace path deps only."""
    try:
        text = raw.decode("utf-8")
        before = tomllib.loads(text)
    except (UnicodeDecodeError, tomllib.TOMLDecodeError):
        return raw

    workspace = before.get("workspace")
    ws_deps = workspace.get("dependencies") if isinstance(workspace, dict) else None
    if not isinstance(ws_deps, dict):
        return raw

    internal: dict[str, tuple[str, str]] = {}
    for name, spec in ws_deps.items():
        if not isinstance(spec, dict) or not isinstance(spec.get("path"), str):
            continue
        ver = spec.get("version")
        if not isinstance(ver, str) or not ver.startswith("="):
            continue
        pair = canonical_internal_version(ver, allow_eq_prefix=True)
        if pair is not None:
            internal[name] = pair

    if not internal:
        return raw

    key_pattern = re.compile(r"^\s*([A-Za-z0-9_-]+)\s*=")
    section: str | None = None
    out_lines: list[str] = []
    for line in text.splitlines(keepends=True):
        header = _section_header(line)
        if header is not None:
            section = header
        elif section == "workspace.dependencies":
            match = key_pattern.match(line)
            if match is not None and match.group(1) in internal:
                old_ver, new_ver = internal[match.group(1)]
                line = line.replace(f'"{old_ver}"', f'"{new_ver}"', 1)
        out_lines.append(line)

    candidate = "".join(out_lines)
    expected = copy.deepcopy(before)
    for name, (_, new_ver) in internal.items():
        expected["workspace"]["dependencies"][name]["version"] = new_ver
    try:
        after = tomllib.loads(candidate)
    except tomllib.TOMLDecodeError:
        return raw
    if after != expected:
        return raw
    return candidate.encode("utf-8")


def _collect_crate_path_deps(before: dict) -> dict[str, tuple[str, str]]:
    """Collect path-dependency prerelease versions keyed by dependency crate name."""
    internal: dict[str, tuple[str, str]] = {}

    def scan(table: object) -> None:
        if not isinstance(table, dict):
            return
        for name, spec in table.items():
            if not isinstance(spec, dict) or not isinstance(spec.get("path"), str):
                continue
            pair = canonical_internal_version(spec.get("version"), allow_eq_prefix=True)
            if pair is not None:
                internal[name] = pair

    for section in DEP_SECTIONS:
        scan(before.get(section))
    targets = before.get("target")
    if isinstance(targets, dict):
        for cfg_table in targets.values():
            if isinstance(cfg_table, dict):
                for section in DEP_SECTIONS:
                    scan(cfg_table.get(section))
    return internal


def normalize_crate_manifest(raw: bytes) -> bytes:
    """Canonicalize `[package].version` and internal path-dep versions in a crate."""
    try:
        text = raw.decode("utf-8")
        before = tomllib.loads(text)
    except (UnicodeDecodeError, tomllib.TOMLDecodeError):
        return raw

    package = before.get("package")
    pkg_pair = (
        canonical_internal_version(package.get("version"), allow_eq_prefix=False)
        if isinstance(package, dict)
        else None
    )
    dep_pairs = _collect_crate_path_deps(before)
    if pkg_pair is None and not dep_pairs:
        return raw

    key_pattern = re.compile(r"^\s*([A-Za-z0-9_-]+)\s*=")
    ver_pattern = re.compile(r'^(\s*version\s*=\s*)"([^"]+)"(.*)$')
    section: str | None = None
    out_lines: list[str] = []
    for line in text.splitlines(keepends=True):
        header = _section_header(line)
        if header is not None:
            section = header
        elif section == "package" and pkg_pair is not None:
            match = ver_pattern.match(line.rstrip("\r\n"))
            if match is not None and match.group(2) == pkg_pair[0]:
                ending = line[len(line.rstrip("\r\n")) :]
                line = f'{match.group(1)}"{pkg_pair[1]}"{match.group(3)}{ending}'
        elif _is_dependency_section(section) and dep_pairs:
            match = key_pattern.match(line)
            if match is not None and match.group(1) in dep_pairs:
                old_ver, new_ver = dep_pairs[match.group(1)]
                line = line.replace(f'"{old_ver}"', f'"{new_ver}"', 1)
        out_lines.append(line)

    candidate = "".join(out_lines)
    expected = strip_manifest_internal_prereleases(before)
    try:
        after = tomllib.loads(candidate)
    except tomllib.TOMLDecodeError:
        return raw
    if after != expected:
        return raw
    return candidate.encode("utf-8")


def normalize_fuzz_lockfile(raw: bytes) -> bytes:
    """Canonicalize unsourced workspace package versions in `*/fuzz/Cargo.lock`."""
    try:
        text = raw.decode("utf-8")
        before = tomllib.loads(text)
    except (UnicodeDecodeError, tomllib.TOMLDecodeError):
        return raw

    packages = before.get("package")
    if not isinstance(packages, list) or not packages:
        return raw

    name_counts: dict[str, int] = {}
    sourced_names: set[str] = set()
    candidates: dict[str, tuple[str, str]] = {}
    for pkg in packages:
        if not isinstance(pkg, dict):
            return raw
        name = pkg.get("name")
        if not isinstance(name, str):
            return raw
        name_counts[name] = name_counts.get(name, 0) + 1
        if "source" in pkg:
            sourced_names.add(name)
            continue
        pair = canonical_internal_version(pkg.get("version"), allow_eq_prefix=False)
        if pair is not None:
            candidates[name] = pair

    # Ambiguous or registry-backed names never qualify for version normalization.
    replacements = {
        name: pair
        for name, pair in candidates.items()
        if name not in sourced_names and name_counts.get(name) == 1
    }
    if not replacements:
        return raw

    blocks = re.split(r"(?m)(?=^\[\[package\]\]\s*$)", text)
    name_re = re.compile(r'(?m)^name = "([^"]+)"\s*$')
    has_source_re = re.compile(r"(?m)^source\s*=")
    ver_re = re.compile(r'(?m)^(version = )"([^"]+)"(\s*)$')

    out_blocks: list[str] = []
    for block in blocks:
        if not block.startswith("[[package]]"):
            out_blocks.append(block)
            continue
        name_match = name_re.search(block)
        if name_match is not None and not has_source_re.search(block):
            pkg_name = name_match.group(1)
            if pkg_name in replacements:
                old_ver, new_ver = replacements[pkg_name]
                block = ver_re.sub(
                    lambda m: f'{m.group(1)}"{new_ver}"{m.group(3)}'
                    if m.group(2) == old_ver
                    else m.group(0),
                    block,
                    count=1,
                )
        for dep_name, (old_ver, new_ver) in replacements.items():
            block = block.replace(f'"{dep_name} {old_ver}"', f'"{dep_name} {new_ver}"')
        out_blocks.append(block)

    candidate = "".join(out_blocks)
    expected = copy.deepcopy(before)
    for pkg in expected["package"]:
        pkg_name = pkg["name"]
        if "source" not in pkg and pkg_name in replacements:
            pkg["version"] = replacements[pkg_name][1]
        deps = pkg.get("dependencies")
        if isinstance(deps, list):
            pkg["dependencies"] = [
                (
                    f"{d.split(' ', 1)[0]} {replacements[d.split(' ', 1)[0]][1]}"
                    if isinstance(d, str)
                    and " " in d
                    and d.split(" ", 1)[0] in replacements
                    and d.split(" ", 1)[1] == replacements[d.split(" ", 1)[0]][0]
                    else d
                )
                for d in deps
            ]
    try:
        after = tomllib.loads(candidate)
    except tomllib.TOMLDecodeError:
        return raw
    if after != expected:
        return raw
    return candidate.encode("utf-8")
