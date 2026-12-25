#!/usr/bin/env bash
# Start one run's machine: an empty Postgres and a fresh container with the arm's materials.
#   up.sh <run id> <backstage|seikika>
# Needs $SB (default /srv/sb), laid out by README.md "Prepare". Everything of an earlier run on this
# host's ports is removed first, so one run is up at a time.
set -euo pipefail
run=$1 product=$2
SB=${SB:-/srv/sb}
here=$(cd "$(dirname "$0")" && pwd)
for pid in "$SB"/runs/*/events.pid; do
  [ ! -e "$pid" ] || { kill "$(cat "$pid")" 2>/dev/null || true; rm "$pid"; }
done
docker rm -f bench bench-pg >/dev/null 2>&1 || true
dir=$SB/runs/$run
[ ! -e "$dir" ] || { echo "run $run exists" >&2; exit 1; }
mkdir -p "$dir/work" "$dir/catalog"
python3 "$here/build_catalog.py" "$SB/src/backstage" "$dir/catalog" "$dir/truth.json"
cmp "$dir/truth.json" "$here/truth.json"
docker run -d --name bench-pg --network host -e POSTGRES_PASSWORD=portal postgres:16@sha256:8c56a5f8982cf54400049fdfa1887ac6c3894f9a3c2e1c96646a69a7b9751084 -c listen_addresses=127.0.0.1 >/dev/null
docker run -d --init --name bench --network host --env-file "$SB/proxy.env" \
  -v "$SB/src/$product:/source:ro" -v "$SB/downloads/$product:/downloads:ro" \
  -v "$dir/catalog:/catalog" -v "$dir/work:/work" -w /work setup-bench:1 sleep infinity >/dev/null
# Every command the agent runs in the machine, for the audit after the run.
setsid nohup docker events --filter container=bench --filter event=exec_create \
  --format '{{.Time}} {{.Action}}' >"$dir/commands.log" 2>/dev/null </dev/null &
echo $! >"$dir/events.pid"
for _ in $(seq 60); do
  if PGPASSWORD=portal psql -h 127.0.0.1 -U postgres -Atc 'select 1' >/dev/null 2>&1; then
    echo "run $run ($product) is up"
    exit 0
  fi
  sleep 0.5
done
echo "Postgres did not start" >&2
exit 1
