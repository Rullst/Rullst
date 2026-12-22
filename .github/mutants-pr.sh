#!/usr/bin/env bash
# Mutation testing of the Rust lines a pull request changes (mutants-pr.yml).
#
#   mutants-pr.sh list      JSON inventory of the changed-line mutants
#   mutants-pr.sh run K/N   test shard K of N of that inventory
#
# The diff base defaults to HEAD^1, the base-branch parent of the merge commit
# GitHub checks out for a pull request; MUTANTS_PR_BASE overrides it locally.
#
# Two passes share the inventory, and `run K/N` tests shard K of N of each:
# - the workspace pass tests a mutant with its package's whole test suite. It
#   skips cargo-rullst, whose integration suites build generated projects and
#   are too slow to rerun per mutant;
# - the CLI pass mutates only the cargo-rullst files listed in
#   mutants-pr-cli.txt and tests them with the CLI's library unit tests, as a
#   targeted mutants.yml run with test_scope=lib does.
set -euo pipefail

root=$(git rev-parse --show-toplevel)
base="${MUTANTS_PR_BASE:-HEAD^1}"
scratch="${RUNNER_TEMP:-${TMPDIR:?set TMPDIR}}"
diff_file="$scratch/mutants-pr.diff"
git -C "$root" diff --no-ext-diff --no-renames "$base" HEAD -- '*.rs' > "$diff_file"

entries() {
  grep -vE '^[[:space:]]*(#|$)' "$1" || true
}

shared=(--workspace --all-features --in-diff "$diff_file")
while IFS= read -r glob; do
  shared+=(--exclude "$glob")
done < <(entries "$root/.github/mutants-pr-exclude.txt")
# Accepted equivalents (docs/src/mutation-testing.md) are listed by their exact
# cargo-mutants name, `file:line:col: description`. A line that moves is mutated
# again.
while IFS= read -r name; do
  escaped=$(printf '%s' "$name" | sed -e 's/[][\.*+?(){}|^$]/\\&/g')
  shared+=(--exclude-re "^${escaped}\$")
done < <(entries "$root/.github/mutants-pr-equivalents.txt")

workspace=(cargo mutants "${shared[@]}" --exclude 'cargo-rullst/**')
cli_files=()
while IFS= read -r path; do
  cli_files+=(--file "$path")
done < <(entries "$root/.github/mutants-pr-cli.txt")
# Without a --file, cargo-mutants would mutate every file, so an empty list
# disables the CLI pass.
cli=()
if [ "${#cli_files[@]}" -gt 0 ]; then
  cli=(cargo mutants "${shared[@]}" "${cli_files[@]}")
fi

# Prints how many mutants a pass lists, optionally within one shard.
count() {
  "$@" --list --json | jq -s 'map(length) | add // 0'
}

case "${1:-}" in
  list)
    "${workspace[@]}" --list --json
    if [ "${#cli[@]}" -gt 0 ]; then
      "${cli[@]}" --list --json
    fi
    ;;
  run)
    if [[ ! "${2:-}" =~ ^[0-9]+/[1-9][0-9]*$ ]]; then
      echo "usage: $0 run K/N" >&2
      exit 2
    fi
    # Explicit bounds, as a targeted mutants.yml run sets them. cargo-mutants
    # applies --timeout to the unmutated baseline too, so it must exceed the
    # slowest baseline a hosted runner takes; see "Pull-request gate
    # timeouts" in docs/src/mutation-testing.md for the measurements.
    # Workspace pass: baselines took up to 77 s of tests.
    bounds=(--in-place --shard "$2" --timeout 300 --build-timeout 300)
    # CLI pass (`cargo test --lib` of cargo-rullst, every feature): baselines
    # took 112-309 s and twice exceeded 300 s; 900 s is about three times
    # the slowest, and still stops a mutant that loops forever in 15 minutes.
    cli_bounds=(--in-place --shard "$2" --timeout 900 --build-timeout 300)
    # Assigned first, so a failed listing stops the script (set -e) instead
    # of skipping its pass.
    workspace_count=$(count "${workspace[@]}" --shard "$2")
    cli_count=0
    if [ "${#cli[@]}" -gt 0 ]; then
      cli_count=$(count "${cli[@]}" --shard "$2")
    fi
    statuses=()
    if [ "$workspace_count" -gt 0 ]; then
      set +e
      "${workspace[@]}" "${bounds[@]}"
      statuses+=("$?")
      set -e
    fi
    if [ "$cli_count" -gt 0 ]; then
      # A second run would rename the workspace pass's mutants.out, so the
      # CLI pass writes elsewhere and its lists are appended to mutants.out,
      # which mutants-pr.yml reads and uploads.
      cli_output="$scratch/mutants-pr-cli"
      rm -rf "$cli_output"
      set +e
      "${cli[@]}" "${cli_bounds[@]}" --output "$cli_output" -- --lib
      statuses+=("$?")
      set -e
      mkdir -p "$root/mutants.out"
      for list in caught missed timeout unviable; do
        if [ -f "$cli_output/mutants.out/$list.txt" ]; then
          cat "$cli_output/mutants.out/$list.txt" >> "$root/mutants.out/$list.txt"
        fi
      done
      cp -R "$cli_output/mutants.out" "$root/mutants.out/cli"
    fi
    # cargo-mutants exits 0 when every mutant is caught or unviable, 2 when
    # one is missed and 3 when one timed out; anything else is a failure.
    result=0
    for status in "${statuses[@]}"; do
      case "$status" in
        0) ;;
        2) result=2 ;;
        3) if [ "$result" -eq 0 ]; then result=3; fi ;;
        *) exit "$status" ;;
      esac
    done
    # With both a timeout and a missed mutant cargo-mutants exits 3, so the
    # list of missed mutants decides, not the status.
    if [ "$result" -ne 0 ] && [ -s "$root/mutants.out/missed.txt" ]; then
      result=2
    fi
    exit "$result"
    ;;
  *)
    echo "usage: $0 list | run K/N" >&2
    exit 2
    ;;
esac
