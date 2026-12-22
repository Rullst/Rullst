#!/usr/bin/env bash
# Checks the status `mutants-pr.sh run` returns, with a stub cargo-mutants that
# exits as 27.1.0 does: 3 for a timeout, also when a mutant was missed.
set -euo pipefail

script="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/mutants-pr.sh"
fixture="$(mktemp -d)"
trap 'rm -rf -- "$fixture"' EXIT

mkdir -p "$fixture/bin" "$fixture/repo/.github" "$fixture/scratch"
cat >"$fixture/bin/cargo" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
output=.
pass=workspace
previous=
for argument in "$@"; do
  if [ "$argument" = --list ]; then
    echo '[{"name": "one"}]'
    exit 0
  fi
  if [ "$previous" = --output ]; then
    output=$argument
    pass=cli
  fi
  previous=$argument
done
outcomes=$WORKSPACE
if [ "$pass" = cli ]; then
  outcomes=$CLI
fi
rm -rf "$output/mutants.out"
mkdir -p "$output/mutants.out"
status=0
for outcome in missed timeout; do
  : >"$output/mutants.out/$outcome.txt"
  case " $outcomes " in
    *" $outcome "*)
      echo "$pass: $outcome mutant" >"$output/mutants.out/$outcome.txt"
      if [ "$outcome" = missed ]; then status=2; else status=3; fi
      ;;
  esac
done
case " $outcomes " in
  *" baseline "*) status=4 ;;
esac
exit "$status"
STUB
chmod +x "$fixture/bin/cargo"

cd "$fixture/repo"
git init -q
: >.github/mutants-pr-exclude.txt
: >.github/mutants-pr-equivalents.txt
echo 'cargo-rullst/src/one.rs' >.github/mutants-pr-cli.txt
git add .
git -c user.name=test -c user.email=test@example.invalid commit -q -m base

failed=0
expect() {
  local expected=$1 status=0
  rm -rf mutants.out
  WORKSPACE=$2 CLI=$3 PATH="$fixture/bin:$PATH" RUNNER_TEMP="$fixture/scratch" \
    MUTANTS_PR_BASE=HEAD bash "$script" run 0/1 || status=$?
  if [ "$status" -ne "$expected" ]; then
    echo "workspace '$2', CLI '$3': status $status, expected $expected" >&2
    failed=1
  fi
}

expect 0 '' ''
expect 2 'missed' ''
expect 3 'timeout' ''
expect 2 'missed timeout' ''
expect 2 '' 'missed timeout'
expect 2 'timeout' 'missed'
expect 2 'missed timeout' 'timeout'
expect 3 'timeout' 'timeout'
expect 4 'baseline' 'missed timeout'
expect 4 'missed timeout' 'baseline'

exit "$failed"
