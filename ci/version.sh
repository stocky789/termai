#!/usr/bin/env bash
# The changelog is the source of the release version. Used by both CI systems.
#
#   ci/version.sh check            validate CHANGELOG.md and that it agrees with Cargo
#   ci/version.sh version          print the newest numbered version (e.g. 1.0.0)
#   ci/version.sh notes [VERSION]  print that version's changelog section (default: newest)
set -euo pipefail
cd "$(dirname "$0")/.."

CHANGELOG=CHANGELOG.md
HEADING='^## \[[0-9]+\.[0-9]+\.[0-9]+\] - [0-9]{4}-[0-9]{2}-[0-9]{2}$'

fail() {
  echo "error: $*" >&2
  exit 1
}

# Every "## [" heading, without a trailing carriage return.
headings() {
  tr -d '\r' < "$CHANGELOG" | grep -nE '^## \[' || true
}

versions() {
  headings | sed -nE 's/^[0-9]+:## \[([0-9]+\.[0-9]+\.[0-9]+)\].*/\1/p'
}

newest() {
  versions | head -n 1
}

check() {
  [ -f "$CHANGELOG" ] || fail "$CHANGELOG is missing"

  local first
  first=$(headings | head -n 1 | cut -d: -f2-)
  [ "$first" = "## [Unreleased]" ] || fail "the first section of $CHANGELOG must be '## [Unreleased]' (found '${first:-nothing}')"

  # Every other heading must be a well-formed release heading.
  local bad
  bad=$(headings | tail -n +2 | cut -d: -f2- | grep -vE "$HEADING" || true)
  [ -z "$bad" ] || fail "malformed release heading (want '## [1.2.3] - YYYY-MM-DD'): $bad"

  local all
  all=$(versions)
  [ -n "$all" ] || fail "$CHANGELOG has no numbered release section"

  # Newest first, with no repeats.
  local sorted
  sorted=$(printf '%s\n' "$all" | sort -t. -k1,1nr -k2,2nr -k3,3nr)
  [ "$all" = "$sorted" ] || fail "release sections must be ordered newest first"
  [ -z "$(printf '%s\n' "$all" | sort | uniq -d)" ] || fail "a version appears twice in $CHANGELOG"

  local want cargo lock
  want=$(newest)
  cargo=$(tr -d '\r' < Cargo.toml | sed -nE 's/^version = "(.*)"/\1/p' | head -n 1)
  [ "$cargo" = "$want" ] || fail "Cargo.toml says $cargo but the newest changelog section is $want"
  lock=$(tr -d '\r' < Cargo.lock | awk '/^name = "termai"$/ { getline; gsub(/version = |"/, ""); print; exit }')
  [ "$lock" = "$want" ] || fail "Cargo.lock says ${lock:-nothing} for termai but the changelog says $want (run 'cargo check')"

  echo "changelog ok: newest version $want matches Cargo.toml and Cargo.lock"
}

notes() {
  local want=${1:-$(newest)}
  tr -d '\r' < "$CHANGELOG" | awk -v want="$want" '
    /^## \[/ { on = (index($0, "## [" want "]") == 1); next }
    on { print }
  ' | sed -e '/./,$!d' | awk '{ lines[NR] = $0 } END { n = NR; while (n > 0 && lines[n] == "") n--; for (i = 1; i <= n; i++) print lines[i] }'
}

case "${1:-}" in
  check) check ;;
  version) newest ;;
  notes) notes "${2:-}" ;;
  *) fail "usage: ci/version.sh check | version | notes [VERSION]" ;;
esac
