#!/usr/bin/env bash
# Run the ignored tests that need Postgres, each against an empty database of its own.
# Usage: scripts/postgres-test.sh [NAME]   (every such test whose function name contains NAME)
# PGBIN overrides where the Postgres 16 programs are.
set -euo pipefail
cd "$(dirname "$0")/.."
name=${1:-}
[[ $# -le 1 && $name =~ ^[A-Za-z0-9_]*$ ]] || {
  echo "usage: $0 [NAME] (a part of the name of a test function, without its module)" >&2
  exit 2
}
PGBIN=${PGBIN:-/usr/lib/postgresql/16/bin}
[ -x "$PGBIN/initdb" ] || {
  echo "no initdb in $PGBIN: install PostgreSQL 16 (e.g. the PGDG apt repository) or set PGBIN" >&2
  exit 2
}
files=$(grep -rl --include='*.rs' 'ignore = "scripts/m[0-9]-acceptance' crates |
  while read -r file; do grep -Eq "fn \w*$name" "$file" && echo "$file"; done || true)
[ -n "$files" ] || {
  echo "no ignored Postgres test has a name that contains '$name'" >&2
  exit 2
}

as=()
[ "$(id -u)" = 0 ] && as=(runuser -u postgres --)
data=$("${as[@]}" mktemp -d /tmp/seikika-pg.XXXXXX)
stop() {
  "${as[@]}" "$PGBIN/pg_ctl" -D "$data/db" -m immediate stop >/dev/null 2>&1 || true
  "${as[@]}" rm -rf "$data"
}
trap stop EXIT
"${as[@]}" "$PGBIN/initdb" -A trust -U postgres -D "$data/db" >/dev/null
port=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
"${as[@]}" "$PGBIN/pg_ctl" -D "$data/db" -o "-p $port -k $data -c listen_addresses=127.0.0.1" \
  -l "$data/log" -w start >/dev/null

ran=0
failed=()
while read -r target; do
  read -ra cargo <<<"cargo test --locked -q $target"
  tests=$("${cargo[@]}" -- --ignored --list "$name" | sed -n 's/: test$//p')
  for test in $tests; do
    ran=$((ran + 1))
    "$PGBIN/createdb" -h 127.0.0.1 -p "$port" -U postgres "test_$ran"
    echo "== $target $test"
    SEIKIKA_TEST_DATABASE_URL="postgres://postgres@127.0.0.1:$port/test_$ran" \
      "${cargo[@]}" -- --ignored --exact "$test" </dev/null || failed+=("$target $test")
  done
done < <(sed -E 's|^crates/([^/]+)/tests/([^/]+)\.rs$|-p \1 --test \2|; s|^crates/([^/]+)/src/.*|-p \1 --lib|' <<<"$files" | sort -u)

if ((ran == 0)); then
  echo "no ignored test matches '$name'" >&2
  exit 1
fi
echo "$((ran - ${#failed[@]})) of $ran passed"
((${#failed[@]} == 0)) || printf 'failed: %s\n' "${failed[@]}"
((${#failed[@]} == 0))
