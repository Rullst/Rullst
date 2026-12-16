#!/usr/bin/env bash
set -euo pipefail

shard_index=0
shard_count=1
rows_only=false
# --rows-only validates every evidence row (source file, marker, model case)
# without building or running tests; workflow-lint runs it on every PR, so a
# moved test is caught before the post-merge and release runs.
if [[ $# -eq 1 && "$1" == "--rows-only" ]]; then
  rows_only=true
  set --
fi
if [[ $# -ne 0 ]]; then
  if [[ $# -ne 2 || "$1" != "--shard" || ! "$2" =~ ^([0-9]+)/([1-9][0-9]*)$ ]]; then
    echo "usage: $0 [--shard INDEX/COUNT | --rows-only]" >&2
    exit 2
  fi
  shard_index="${BASH_REMATCH[1]}"
  shard_count="${BASH_REMATCH[2]}"
  if (( shard_index >= shard_count )); then
    echo "threat-model shard index must be lower than its count" >&2
    exit 2
  fi
fi

manifest_path=".github/threat-model-release-minimum.json"
model_path="docs/src/threat-models.md"

jq -e '
  .schema_version == 1
  and .model_version == "TM-13.0"
  and (.cases | length > 0)
  and ([.cases[].id] | unique | sort == [
    "ACADEMY-02",
    "ACADEMY-09",
    "ACADEMY-12",
    "AI-01",
    "AI-02",
    "AI-03",
    "AI-05",
    "AI-06",
    "AI-08",
    "AUTH-01",
    "AUTH-02",
    "AUTH-04",
    "AUTH-05",
    "AUTH-06",
    "AUTH-07",
    "CONNECT-24",
    "CORE-01",
    "CORE-02",
    "CORE-03",
    "DEPLOY-05",
    "DEPLOY-06",
    "IOT-01",
    "MAIL-01",
    "MAIL-02",
    "MAIL-03",
    "MESSAGING-01",
    "MESSAGING-02",
    "MESSAGING-03",
    "MESSAGING-04",
    "MESSAGING-05",
    "MESSAGING-06",
    "MONITOR-01",
    "MONITOR-02",
    "MONITOR-04",
    "MONITOR-08",
    "NEXUS-01",
    "NEXUS-02",
    "NEXUS-03",
    "NEXUS-05",
    "NEXUS-06",
    "ORM-01",
    "ORM-02",
    "PAY-01",
    "SEC-07",
    "SEC-16",
    "SEC-33",
    "STUDIO-01",
    "STUDIO-03",
    "STUDIO-04",
    "STUDIO-06",
    "TENANT-02",
    "TENANT-04"
  ])
' "$manifest_path" >/dev/null || {
  echo "Threat-model release-minimum manifest is malformed or incomplete."
  exit 1
}

model_version="$(jq -er '.model_version' "$manifest_path")"
grep -Fq -- "**Model version:** ${model_version}" "$model_path" || {
  echo "Threat-model version ${model_version} is not declared by ${model_path}."
  exit 1
}

executed_tests=()
executed_count=0
evidence_dir="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/rullst-exact-evidence.XXXXXX")"
trap 'rm -rf -- "${evidence_dir:?}"' EXIT

# Keep each selected test in its own Cargo/libtest process with the same
# all-feature graph and hash shard. Validate execution instead of compiling and
# listing the target again before every test. A zero-test or ignored result is
# not evidence, even though libtest itself can return status zero for it.
run_exact_test() {
  local log_path="$evidence_dir/test.log"
  cargo test -p "$crate" --all-features "$@" "$test_filter" -- --exact --color never \
    2>&1 | tee "$log_path"
  python3 .github/assert-exact-rust-test.py "$log_path" "$test_filter"
}

validate_evidence_row() {
  if [[ ! "$case_id" =~ ^[A-Z]+-[0-9]{2}$ \
    || ! "$crate" =~ ^[a-z0-9_-]+$ \
    || ! "$target_kind" =~ ^(lib|integration)$ \
    || ! "$target" =~ ^[a-zA-Z0-9_-]*$ \
    || ! "$test_filter" =~ ^[a-zA-Z0-9_:]+$ \
    || ! "$source" =~ ^[a-zA-Z0-9_./-]+$ \
    || "$source" == *".."* \
    || "$marker" != "TM-${case_id}" ]]; then
    echo "Unsafe or inconsistent threat-model evidence row for ${case_id}."
    exit 1
  fi
  if [ ! -f "$source" ]; then
    echo "Missing threat-model evidence source: ${source}."
    exit 1
  fi
  case_reference="\`${case_id}\`"
  grep -Fq -- "$case_reference" "$model_path" || {
    echo "Threat-model case ${case_id} is not declared by ${model_path}."
    exit 1
  }
  grep -Fq -- "$marker" "$source" || {
    echo "Evidence source ${source} does not reference ${marker}."
    exit 1
  }
  if [[ "$target_kind" == integration && -z "$target" ]]; then
    echo "Integration evidence ${case_id} is missing a target name."
    exit 1
  fi
}

# Validate every row before downloads/builds, including rows in other shards.
# A malformed late row must not waste earlier compilation or execute a partial
# inventory. Capture jq's status directly instead of losing it in substitution.
evidence_rows="$(jq -r '.cases[] | [.id, .crate, .target_kind, .target, .test_filter, .source, .marker] | @tsv' "$manifest_path")"
while IFS=$'\t' read -r case_id crate target_kind target test_filter source marker; do
  validate_evidence_row
done <<<"$evidence_rows"

if [[ "$rows_only" == true ]]; then
  echo "All threat-model evidence rows reference their markers."
  exit 0
fi

# Generated application negatives compile offline. Populate the reviewed lock
# after preflight, without relying on another isolated shard's package cache.
cargo fetch --locked

while IFS=$'\t' read -r case_id crate target_kind target test_filter source marker; do

  test_key="${crate}:${target_kind}:${target}:${test_filter}"
  test_digest="$(printf '%s' "$test_key" | sha256sum)"
  test_digest="${test_digest%% *}"
  selected_shard=$((16#${test_digest:0:8} % shard_count))
  if (( selected_shard != shard_index )); then
    continue
  fi

  already_executed=false
  for executed_test in "${executed_tests[@]}"; do
    if [ "$executed_test" = "$test_key" ]; then
      already_executed=true
      break
    fi
  done
  if [ "$already_executed" = true ]; then
    echo "Reusing exact test for ${case_id}: ${test_filter}"
    continue
  fi
  executed_tests+=("$test_key")
  executed_count=$((executed_count + 1))

  echo "Running ${case_id}: ${crate} ${test_filter}"
  case "$target_kind" in
    lib)
      run_exact_test --lib
      ;;
    integration)
      run_exact_test --test "$target"
      ;;
  esac
done <<<"$evidence_rows"

if (( executed_count == 0 )); then
  echo "threat-model shard ${shard_index}/${shard_count} selected no tests" >&2
  exit 1
fi
