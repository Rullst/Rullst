#!/usr/bin/env bash
set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 ]]; then
  echo "usage: $0 <workspace|cli-standard|cli-updates|cli-profiles-basic|cli-profiles-relational|cli-profiles-polyglot|cli-saas-foundation|cli-saas-product|cli-saas-journey> [--release]" >&2
  exit 2
fi

shard=$1
# Empty by default. A macOS runner may find Apple's bash 3.2 first, where
# `set -u` refuses "${empty[@]}", so it is expanded as ${a[@]+"${a[@]}"}.
profile_args=()

use_nextest() {
  [[ "${RULLST_USE_NEXTEST:-0}" == "1" ]] && command -v cargo-nextest >/dev/null 2>&1
}

case "${2:-}" in
  "")
    ;;
  --release)
    profile_args+=(--release)
    ;;
  *)
    echo "unsupported test profile: $2" >&2
    exit 2
    ;;
esac

# Generated-project checks deliberately invoke Cargo offline. The monolithic
# workspace command used to populate every locked package first; isolated CLI
# shards must preserve that precondition without recompiling the workspace.
if [[ "$shard" == cli-* && "$shard" != cli-saas-journey ]]; then
  cargo fetch --locked
fi

case "$shard" in
  cli-saas-journey)
    # Explicit Linux diagnostic, outside the default matrix and release admission.
    if [[ "${#profile_args[@]}" -ne 0 ]]; then
      echo 'The SaaS journey currently measures a source-installed debug CLI only.' >&2
      exit 2
    fi
    python3 examples/saas/run.py
    ;;
  workspace)
    if use_nextest; then
      cargo nextest run --profile ci --workspace --exclude cargo-rullst \
        --all-features --no-fail-fast ${profile_args[@]+"${profile_args[@]}"}
      cargo test --workspace --exclude cargo-rullst \
        --all-features --no-fail-fast ${profile_args[@]+"${profile_args[@]}"} --doc
    else
      cargo test --workspace --exclude cargo-rullst \
        --all-features --no-fail-fast ${profile_args[@]+"${profile_args[@]}"}
    fi
    ;;
  cli-updates)
    # A bounded native diagnostic; cli-standard still owns every CLI assertion
    # in full release matrices. This subset is never release admission evidence.
    cargo test -p cargo-rullst -p rullst-core --all-features \
      ${profile_args[@]+"${profile_args[@]}"} --lib update::
    cargo test -p cargo-rullst -p rullst-core --all-features --no-fail-fast \
      ${profile_args[@]+"${profile_args[@]}"} --test update_cli \
      --test update_project_cli --test upgrade_cli
    ;;
  cli-standard)
    test_targets=(--lib --bins --examples)
    while IFS= read -r test_source; do
      test_target="$(basename "$test_source" .rs)"
      case "$test_target" in
        generated_cli_profiles|generated_saas_check)
          continue
          ;;
      esac
      test_targets+=(--test "$test_target")
    done < <(find cargo-rullst/tests -maxdepth 1 -type f -name '*.rs' -print | sort)

    # Selecting Core as well preserves the all-workspace feature unification
    # seen by cargo-rullst's only local framework dependency. Core's library
    # assertions may repeat here; no CLI assertion is weakened or omitted.
    if use_nextest; then
      # Selecting Core preserves all-workspace feature unification while the
      # filterset avoids re-running Core tests already covered by `workspace`.
      cargo nextest run --profile ci -p cargo-rullst -p rullst-core \
        --all-features --no-fail-fast ${profile_args[@]+"${profile_args[@]}"} "${test_targets[@]}" \
        -E 'package(cargo-rullst)'
      cargo test -p cargo-rullst --all-features \
        ${profile_args[@]+"${profile_args[@]}"} --doc
    else
      cargo test -p cargo-rullst -p rullst-core --all-features --no-fail-fast \
        ${profile_args[@]+"${profile_args[@]}"} "${test_targets[@]}"
      cargo test -p cargo-rullst -p rullst-core --all-features \
        ${profile_args[@]+"${profile_args[@]}"} --doc
    fi
    ;;
  cli-profiles-basic)
    RULLST_CI_PROFILE_GROUP=basic \
      cargo test -p cargo-rullst -p rullst-core --all-features --no-fail-fast \
        ${profile_args[@]+"${profile_args[@]}"} --test generated_cli_profiles
    ;;
  cli-profiles-relational)
    RULLST_CI_PROFILE_GROUP=relational \
      cargo test -p cargo-rullst -p rullst-core --all-features --no-fail-fast \
        ${profile_args[@]+"${profile_args[@]}"} --test generated_cli_profiles
    ;;
  cli-profiles-polyglot)
    RULLST_CI_PROFILE_GROUP=polyglot \
      cargo test -p cargo-rullst -p rullst-core --all-features --no-fail-fast \
        ${profile_args[@]+"${profile_args[@]}"} --test generated_cli_profiles
    ;;
  cli-profiles)
    # Backwards-compatible local alias; CI uses the bounded groups above.
    cargo test -p cargo-rullst -p rullst-core --all-features --no-fail-fast \
      ${profile_args[@]+"${profile_args[@]}"} --test generated_cli_profiles
    ;;
  cli-saas-foundation)
    RULLST_CI_GENERATED_GROUP=foundation \
      cargo test -p cargo-rullst -p rullst-core --all-features --no-fail-fast \
        ${profile_args[@]+"${profile_args[@]}"} --test generated_saas_check
    ;;
  cli-saas-product)
    RULLST_CI_GENERATED_GROUP=product \
      cargo test -p cargo-rullst -p rullst-core --all-features --no-fail-fast \
        ${profile_args[@]+"${profile_args[@]}"} --test generated_saas_check
    ;;
  cli-saas)
    # Backwards-compatible local alias; CI uses the bounded groups above.
    cargo test -p cargo-rullst -p rullst-core --all-features --no-fail-fast \
      ${profile_args[@]+"${profile_args[@]}"} --test generated_saas_check
    ;;
  *)
    echo "unknown workspace test shard: $shard" >&2
    exit 2
    ;;
esac
