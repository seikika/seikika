#!/usr/bin/env bash
# After the agent stops: end the command log, grade the portal and keep both.
#   finish.sh <run id> <backstage|seikika>
set -euo pipefail
run=$1 product=$2
SB=${SB:-/srv/sb}
here=$(cd "$(dirname "$0")" && pwd)
dir=$SB/runs/$run
kill "$(cat "$dir/events.pid")" 2>/dev/null || true
rm -f "$dir/events.pid"
mkdir -p "$here/../results/runs"
cp "$dir/commands.log" "$here/../results/runs/$run.commands.log"
python3 "$here/grade.py" --product "$product" --catalog "$dir/catalog" --truth "$dir/truth.json" \
  --token-file "$dir/work/token" --pg postgres://postgres:portal@127.0.0.1:5432/postgres \
  | tee "$here/../results/runs/$run.grade.json"
