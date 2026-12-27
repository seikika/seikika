#!/usr/bin/env bash
# Start or finish one run with round 1's machine and grader, and log host commands too.
#   run.sh up <run id> <backstage|seikika>
#   run.sh finish <run id> <backstage|seikika>
# Needs $SB (default /srv/sb4), laid out by README.md "Prepare".
set -euo pipefail
step=$1 run=$2 product=$3
export SB=${SB:-/srv/sb4}
here=$(cd "$(dirname "$0")" && pwd)
round1=$here/../../setup-ab/harness
dir=$SB/runs/$run
runs=$here/../results/runs
# The process of the agents' runtime, which started this script.
runtime() {
  local pid=$$
  while [ "$pid" -gt 1 ]; do
    case $(tr '\0' ' ' <"/proc/$pid/cmdline") in *claude-code*/claude\ *) echo "$pid" && return ;; esac
    pid=$(awk '/PPid/ {print $2}' "/proc/$pid/status")
  done
  echo "no agent runtime above this script" >&2
  return 1
}
case $step in
  up)
    for old in "$SB"/runs/*/hostlog.pid; do
      [ ! -e "$old" ] || { kill "$(cat "$old")" 2>/dev/null || true; rm -f "$old"; }
    done
    # This build's programs, in place of a release. mirror.py sends every other download on to GitHub.
    # The address of the network proxy can change when this host restarts.
    sed -E "s#=http://127\.0\.0\.1:[0-9]+\$#=${HTTPS_PROXY:?}#" "$SB/machine.env" >"$SB/proxy.env"
    [ "$product" != seikika ] || echo "SEIKIKA_RELEASES_URL=http://127.0.0.1:8097" >>"$SB/proxy.env"
    # A new one for each run, so that a run never meets an old one or none.
    [ ! -e "$SB/mirror.pid" ] || kill "$(cat "$SB/mirror.pid")" 2>/dev/null || true
    setsid nohup python3 "$here/mirror.py" 8097 "$SB/releases" >"$SB/mirror.log" 2>&1 </dev/null &
    echo $! >"$SB/mirror.pid"
    sum=$(cd "$SB/releases" && find . -name 'seikika-connector-runner-*.sha256')
    sleep 1
    [ "$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:8097/$sum")" = 200 ] ||
      { echo "the release stand-in does not answer" >&2 && exit 1; }
    agents=$(runtime)
    "$round1/up.sh" "$run" "$product"
    setsid nohup python3 "$here/hostlog.py" "$dir/host.jsonl" "$agents" >/dev/null 2>&1 </dev/null &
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
