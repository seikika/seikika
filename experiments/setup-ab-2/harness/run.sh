#!/usr/bin/env bash
# Start or finish one run with round 1's machine and grader, and log host commands too.
#   run.sh up <run id> <backstage|seikika>
#   run.sh finish <run id> <backstage|seikika>
# Needs $SB (default /srv/sb2), laid out by README.md "Prepare".
set -euo pipefail
step=$1 run=$2 product=$3
export SB=${SB:-/srv/sb2}
here=$(cd "$(dirname "$0")" && pwd)
round1=$here/../../setup-ab/harness
dir=$SB/runs/$run
runs=$here/../results/runs
case $step in
  up)
    for old in "$SB"/runs/*/hostlog.pid; do
      [ ! -e "$old" ] || { kill "$(cat "$old")" 2>/dev/null || true; rm -f "$old"; }
    done
    "$round1/up.sh" "$run" "$product"
    setsid nohup python3 "$here/hostlog.py" "$dir/host.jsonl" >/dev/null 2>&1 </dev/null &
    echo $! >"$dir/hostlog.pid"
    ;;
  finish)
    kill "$(cat "$dir/hostlog.pid")" "$(cat "$dir/events.pid")" 2>/dev/null || true
    rm -f "$dir/hostlog.pid" "$dir/events.pid"
    mkdir -p "$runs"
    cp "$dir/commands.log" "$runs/$run.commands.log"
    cp "$dir/host.jsonl" "$runs/$run.host.jsonl"
    python3 "$round1/grade.py" --product "$product" --catalog "$dir/catalog" --truth "$dir/truth.json" \
      --token-file "$dir/work/token" --pg postgres://postgres:portal@127.0.0.1:5432/postgres \
      | tee "$runs/$run.grade.json"
    ;;
esac
