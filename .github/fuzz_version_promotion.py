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
KEY_ASSIGN_RE = re.compile(r"^\s*([A-Za-z0-9_-]+)\s*=")
PKG_VERSION_RE = re.compile(r'^(\s*version\s*=\s*)"([^"]+)"(.*)$')
LOCK_NAME_RE = re.compile(r'(?m)^name = "([^"]+)"\s*$')
LOCK_SOURCE_RE = re.compile(r"(?m)^source\s*=")
LOCK_VERSION_RE = re.compile(r'(?m)^(version = )"([^"]+)"(\s*)$')


def normalized_blob_digest(data: bytes) -> str:
    """Return a SHA-256 content identity for normalized manifest or lock bytes."""
    return hashlib.sha256(data).hexdigest()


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


def _parse_toml_bytes(raw: bytes) -> tuple[str, dict] | None:
    try:
        text = raw.decode("utf-8")
        return text, tomllib.loads(text)
    except (UnicodeDecodeError, tomllib.TOMLDecodeError):
        return None


def _verify_toml_rewrite(candidate: str, expected: dict, raw: bytes) -> bytes:
    try:
        after = tomllib.loads(candidate)
    except tomllib.TOMLDecodeError:
        return raw
    if after != expected:
        return raw
    return candidate.encode("utf-8")


def _iter_dependency_tables(manifest: dict):
    for section in DEP_SECTIONS:
        table = manifest.get(section)
        if isinstance(table, dict):
            yield table
    targets = manifest.get("target")
    if isinstance(targets, dict):
        for cfg_table in targets.values():
            if isinstance(cfg_table, dict):
                yield from _iter_target_dep_tables(cfg_table)


def _iter_target_dep_tables(cfg_table: dict):
    for section in DEP_SECTIONS:
        table = cfg_table.get(section)
        if isinstance(table, dict):
            yield table


def _collect_table_path_deps(table: dict, *, require_eq: bool) -> dict[str, tuple[str, str]]:
    found: dict[str, tuple[str, str]] = {}
    for name, spec in table.items():
        if not isinstance(spec, dict) or not isinstance(spec.get("path"), str):
            continue
        ver = spec.get("version")
        if require_eq and (not isinstance(ver, str) or not ver.startswith("=")):
            continue
        pair = canonical_internal_version(ver, allow_eq_prefix=True)
        if pair is not None:
            found[name] = pair
    return found


def strip_manifest_internal_prereleases(manifest: dict) -> dict:
    """Canonicalize `[package].version` and internal path-dep versions in a dict."""
    updated = copy.deepcopy(manifest)
    package = updated.get("package")
    if isinstance(package, dict):
        pair = canonical_internal_version(package.get("version"), allow_eq_prefix=False)
        if pair is not None:
            package["version"] = pair[1]
    for table in _iter_dependency_tables(updated):
        for name, (_, new_ver) in _collect_table_path_deps(table, require_eq=False).items():
            table[name]["version"] = new_ver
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


def _rewrite_keyed_dep_line(line: str, pairs: dict[str, tuple[str, str]]) -> str:
    match = KEY_ASSIGN_RE.match(line)
    if match is None or match.group(1) not in pairs:
        return line
    old_ver, new_ver = pairs[match.group(1)]
    return line.replace(f'"{old_ver}"', f'"{new_ver}"', 1)


def _rewrite_package_version_line(line: str, pkg_pair: tuple[str, str]) -> str:
    stripped = line.rstrip("\r\n")
    match = PKG_VERSION_RE.match(stripped)
    if match is None or match.group(2) != pkg_pair[0]:
        return line
    ending = line[len(stripped) :]
    return f'{match.group(1)}"{pkg_pair[1]}"{match.group(3)}{ending}'


def normalize_root_manifest(raw: bytes) -> bytes:
    """Canonicalize internal `=X.Y.Z-(alpha|beta|rc).N` workspace path deps only."""
    parsed = _parse_toml_bytes(raw)
    if parsed is None:
        return raw
    text, before = parsed
    workspace = before.get("workspace")
    ws_deps = workspace.get("dependencies") if isinstance(workspace, dict) else None
    if not isinstance(ws_deps, dict):
        return raw
    internal = _collect_table_path_deps(ws_deps, require_eq=True)
    if not internal:
        return raw

    section: str | None = None
    out_lines: list[str] = []
    for line in text.splitlines(keepends=True):
        header = _section_header(line)
        if header is not None:
            section = header
        elif section == "workspace.dependencies":
            line = _rewrite_keyed_dep_line(line, internal)
        out_lines.append(line)

    expected = copy.deepcopy(before)
    for name, (_, new_ver) in internal.items():
        expected["workspace"]["dependencies"][name]["version"] = new_ver
    return _verify_toml_rewrite("".join(out_lines), expected, raw)


def normalize_crate_manifest(raw: bytes) -> bytes:
    """Canonicalize `[package].version` and internal path-dep versions in a crate."""
    parsed = _parse_toml_bytes(raw)
    if parsed is None:
        return raw
    text, before = parsed
    package = before.get("package")
    pkg_pair = (
        canonical_internal_version(package.get("version"), allow_eq_prefix=False)
        if isinstance(package, dict)
        else None
    )
    dep_pairs: dict[str, tuple[str, str]] = {}
    for table in _iter_dependency_tables(before):
        dep_pairs.update(_collect_table_path_deps(table, require_eq=False))
    if pkg_pair is None and not dep_pairs:
        return raw

    candidate = _rewrite_crate_lines(text, pkg_pair, dep_pairs)
    expected = strip_manifest_internal_prereleases(before)
    return _verify_toml_rewrite(candidate, expected, raw)


def _rewrite_crate_lines(
    text: str,
    pkg_pair: tuple[str, str] | None,
    dep_pairs: dict[str, tuple[str, str]],
) -> str:
    section: str | None = None
    out_lines: list[str] = []
    for line in text.splitlines(keepends=True):
        header = _section_header(line)
        if header is not None:
            section = header
        elif section == "package" and pkg_pair is not None:
            line = _rewrite_package_version_line(line, pkg_pair)
        elif dep_pairs and _is_dependency_section(section):
            line = _rewrite_keyed_dep_line(line, dep_pairs)
        out_lines.append(line)
    return "".join(out_lines)


def _collect_unsourced_lock_replacements(packages: list) -> dict[str, tuple[str, str]] | None:
    name_counts: dict[str, int] = {}
    sourced_names: set[str] = set()
    candidates: dict[str, tuple[str, str]] = {}
    for pkg in packages:
        if not isinstance(pkg, dict) or not isinstance(pkg.get("name"), str):
            return None
        name = pkg["name"]
        name_counts[name] = name_counts.get(name, 0) + 1
        if "source" in pkg:
            sourced_names.add(name)
            continue
        pair = canonical_internal_version(pkg.get("version"), allow_eq_prefix=False)
        if pair is not None:
            candidates[name] = pair
    # Ambiguous or registry-backed names never qualify for version normalization.
    return {
        name: pair
        for name, pair in candidates.items()
        if name not in sourced_names and name_counts.get(name) == 1
    }


def _replace_block_version(block: str, old_ver: str, new_ver: str) -> str:
    def _rewrite_match(match: re.Match[str]) -> str:
        if match.group(2) != old_ver:
            return match.group(0)
        return f'{match.group(1)}"{new_ver}"{match.group(3)}'

    return LOCK_VERSION_RE.sub(_rewrite_match, block, count=1)


def _rewrite_lock_block(block: str, replacements: dict[str, tuple[str, str]]) -> str:
    if not block.startswith("[[package]]"):
        return block
    name_match = LOCK_NAME_RE.search(block)
    if name_match is not None and LOCK_SOURCE_RE.search(block) is None:
        pkg_name = name_match.group(1)
        if pkg_name in replacements:
            old_ver, new_ver = replacements[pkg_name]
            block = _replace_block_version(block, old_ver, new_ver)
    for dep_name, (old_ver, new_ver) in replacements.items():
        block = block.replace(f'"{dep_name} {old_ver}"', f'"{dep_name} {new_ver}"')
    return block


def _rewrite_lock_dep_entry(dep: object, replacements: dict[str, tuple[str, str]]) -> object:
    if not isinstance(dep, str) or " " not in dep:
        return dep
    dep_name, dep_ver = dep.split(" ", 1)
    pair = replacements.get(dep_name)
    if pair is None or dep_ver != pair[0]:
        return dep
    return f"{dep_name} {pair[1]}"


def _expected_lock_doc(before: dict, replacements: dict[str, tuple[str, str]]) -> dict:
    expected = copy.deepcopy(before)
    for pkg in expected["package"]:
        pkg_name = pkg["name"]
        if "source" not in pkg and pkg_name in replacements:
            pkg["version"] = replacements[pkg_name][1]
        deps = pkg.get("dependencies")
        if isinstance(deps, list):
            pkg["dependencies"] = [_rewrite_lock_dep_entry(dep, replacements) for dep in deps]
    return expected


def normalize_fuzz_lockfile(raw: bytes) -> bytes:
    """Canonicalize unsourced workspace package versions in `*/fuzz/Cargo.lock`."""
    parsed = _parse_toml_bytes(raw)
    if parsed is None:
        return raw
    text, before = parsed
    packages = before.get("package")
    if not isinstance(packages, list) or not packages:
        return raw
    replacements = _collect_unsourced_lock_replacements(packages)
    if not replacements:
        return raw

    blocks = re.split(r"(?m)(?=^\[\[package\]\]\s*$)", text)
    candidate = "".join(_rewrite_lock_block(block, replacements) for block in blocks)
    expected = _expected_lock_doc(before, replacements)
    return _verify_toml_rewrite(candidate, expected, raw)
