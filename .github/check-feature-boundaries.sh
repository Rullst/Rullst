#!/usr/bin/env bash
set -euo pipefail

shard_index=0
shard_count=1
if [[ $# -ne 0 ]]; then
  if [[ $# -ne 2 || "$1" != "--shard" || ! "$2" =~ ^([0-9]+)/([1-9][0-9]*)$ ]]; then
    echo "usage: $0 [--shard INDEX/COUNT]" >&2
    exit 2
  fi
  shard_index="${BASH_REMATCH[1]}"
  shard_count="${BASH_REMATCH[2]}"
  if (( shard_index >= shard_count )); then
    echo "feature-boundary shard index must be lower than its count" >&2
    exit 2
  fi
fi

# The documented umbrella feature table and defaults must match the manifest.
python3 .github/check-feature-matrix.py

# Keep every public package usable without implicit default features. Feature
# rows below exercise every public umbrella feature and the package boundaries
# most likely to regress when optional adapters change dependency wiring.
declare -A checked_umbrella_features=()
matrix_row=0
executed_rows=0

while IFS='|' read -r package features; do
  [[ -z "$package" || "$package" == \#* ]] && continue

  if [[ "$package" == "rullst" && -n "$features" ]]; then
    checked_umbrella_features["$features"]=1
  fi

  selected_row=$((matrix_row % shard_count))
  matrix_row=$((matrix_row + 1))
  if (( selected_row != shard_index )); then
    continue
  fi
  executed_rows=$((executed_rows + 1))

  targets=(--all-targets)
  if [[ -n "$features" ]]; then
    # Feature rows verify an isolated public library boundary. Tests/benches
    # bring unrelated dev-dependencies into each graph and can rebuild large
    # native adapters for no extra boundary coverage; each package's
    # no-feature row above still checks all targets, while the workspace test
    # and specialist jobs exercise feature-enabled integration targets.
    targets=(--lib)
  fi

  command=(
    cargo check
    --locked
    --package "$package"
    "${targets[@]}"
    --no-default-features
  )
  if [[ -n "$features" ]]; then
    command+=(--features "$features")
  fi

  printf 'Checking %-20s features=%s\n' "$package" "${features:-<none>}"
  "${command[@]}"
done <<'MATRIX'
# Release inventory without default features (privacy also has a row below).
rullst-macros|
rullst-orm-macros|
rullst-orm|
rullst-core|
rullst-messaging|
rullst-connect|
rullst-iot|
rullst-security|
rullst-ai|
rullst-capital|
rullst-mail|
rullst-auth|
rullst-nexus|
rullst-studio|
rullst|
cargo-rullst|

# Independent infrastructure and adapter boundaries.
rullst-orm|redis
rullst-orm|turso
rullst-orm|surrealdb
rullst-orm|scout-http
rullst-orm|pgvector
rullst-orm|ai
rullst-core|orm
rullst-core|tls
rullst-core|drivers-all
rullst-core|queue-sqlite
rullst-core|queue-redis
rullst-core|cache-redis
rullst-core|scheduler-tz
rullst-nexus|tz
rullst-nexus|ai
rullst-nexus|webhooks
rullst-core|storage-s3
rullst-core|storage-multipart
rullst-core|telemetry
rullst-studio|remote
rullst-studio|strict-sqlite
rullst-studio|capital
rullst-studio|ai
rullst-messaging|sqlite
rullst-messaging|schedules-postgres
rullst-messaging|webhooks
rullst-messaging|redis-streams
rullst-messaging|orm-outbox
rullst-connect|axum
rullst-connect|actix
rullst-connect|retry
rullst-connect|axum-session
rullst-connect|sqlite
rullst-connect|postgres
rullst-connect|mysql
rullst-iot|std
rullst-security|redis-rate-limit
rullst-ai|sql-memory
rullst-capital|axum
rullst-capital|actix
rullst-capital|quota-sql
rullst-capital|webhook-sql
rullst-mail|mail-smtp
rullst-mail|sqlite
rullst-mail|postgres
rullst-auth|passkeys
rullst-auth|jwt
rullst-auth|sqlite
rullst-auth|passkey-postgres
rullst-auth|recovery-sqlite
rullst-auth|recovery-postgres
rullst-auth|email-login-sqlite
rullst-auth|email-login-postgres
rullst-auth|api-tokens-sqlite
rullst-auth|api-tokens-postgres
rullst-auth|session-registry-sqlite
rullst-auth|session-registry-postgres
rullst-auth|session-registry-mysql

# Privacy candidate: preserve the database-free base graph.
rullst-privacy|
rullst-privacy|consent
rullst-privacy|consent-sqlite
rullst-privacy|consent-postgres
rullst-privacy|age-assurance
rullst-privacy|challenge-tokens
rullst-privacy|sqlite
rullst-privacy|postgres

# Unpublished supervision candidate: domain contracts stay database-free.
rullst-supervision|
rullst-supervision|exam
rullst-supervision|parental
rullst-supervision|exam,parental
rullst-supervision|analysis
rullst-supervision|sqlite
rullst-supervision|sqlite,analysis

# Unpublished private-video candidate: HTTP and persistence remain independent.
rullst-media|
rullst-media|bunny
rullst-media|sqlite
rullst-media|bunny,sqlite
rullst-media|s3
rullst-media|s3,sqlite
# Labs orchestration never depends on an executor; runners are application-owned.
rullst-labs|
rullst-labs|sqlite
rullst-labs|receipt-signing
rullst-labs|sqlite,receipt-signing

# Umbrella boundaries exposed to generated applications.
rullst|orm
rullst|orm-turso
rullst|orm-surrealdb
rullst|orm-scout
rullst|orm-pgvector
rullst|orm-redis
rullst|queue-sqlite
rullst|queue-redis
rullst|cache-redis
rullst|redis
rullst|scheduler-tz
rullst|storage-s3
rullst|storage-multipart
rullst|auth
rullst|auth-sessions-sqlite
rullst|auth-sessions-postgres
rullst|auth-email-login-sqlite
rullst|auth-email-login-postgres
rullst|auth-api-tokens-sqlite
rullst|auth-api-tokens-postgres
rullst|auth-session-registry-sqlite
rullst|auth-session-registry-postgres
rullst|auth-session-registry-mysql
rullst|mail-smtp
rullst|mailer
rullst|mail
rullst|mail-aws-ses
rullst|mail-sqlite
rullst|mail-postgres
rullst|messaging
rullst|messaging-sqlite
rullst|messaging-schedules-postgres
rullst|messaging-webhooks
rullst|messaging-redis
rullst|messaging-orm-outbox
rullst|privacy
rullst|privacy-age
rullst|privacy-challenge-tokens
rullst|privacy-sqlite
rullst|privacy-postgres
rullst|privacy-consent
rullst|privacy-consent-sqlite
rullst|privacy-consent-postgres
rullst|auth-passkeys
rullst|auth-jwt
rullst|auth-sqlite
rullst|auth-passkey-postgres
rullst|account-mail-sqlite
rullst|account-mail-postgres
rullst|oauth-sqlite
rullst|oauth-postgres
rullst|oauth-mysql
rullst|oauth-mock
rullst|oauth
rullst|ai
rullst|ai-sql-memory
rullst|capital
rullst|capital-actix
rullst|capital-quota-sql
rullst|capital-webhook-sql
rullst|capital-pdf
rullst|capital-mail
rullst|security
rullst|security-redis
rullst|iot
rullst|iot-ingest
rullst|telemetry
rullst|tls
rullst|nexus
rullst|nexus-ai
rullst|nexus-tz
rullst|nexus-webhooks
rullst|studio
rullst|studio-ai
rullst|drivers-all
rullst|strict-postgres
rullst|strict-mysql
rullst|strict-sqlite
MATRIX

if (( executed_rows == 0 )); then
  echo "feature-boundary shard ${shard_index}/${shard_count} selected no rows" >&2
  exit 1
fi

# Fail when a new public umbrella feature is added without an isolated row.
# This keeps the human-readable matrix synchronized with Cargo's actual
# additive feature graph instead of relying only on the all-feature build.
mapfile -t public_umbrella_features < <(
  python3 - <<'PY'
import tomllib
from pathlib import Path

manifest = tomllib.loads(Path("rullst/Cargo.toml").read_text(encoding="utf-8"))
for feature in sorted(manifest.get("features", {})):
    if feature != "default":
        print(feature)
PY
)

for feature in "${public_umbrella_features[@]}"; do
  if [[ -z "${checked_umbrella_features[$feature]:-}" ]]; then
    echo "Missing isolated umbrella feature boundary: rullst|$feature" >&2
    exit 1
  fi
done

if (( shard_index == 0 )); then
  python3 .github/check-strict-driver-graphs.py
  printf 'Testing  %-20s features=%s\n' "rullst-core" "<none>"
  cargo test --locked --package rullst-core --no-default-features
fi
