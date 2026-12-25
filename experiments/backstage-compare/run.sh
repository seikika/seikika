#!/usr/bin/env bash
# One round: performance for both arms at each size (REPS runs, arms alternating), then two
# instances, the security and agent-surface probes, footprint, the connector sandbox on the image,
# and upgrade and rollback. snapshot.py turns $OUT into .seikika/comparisons/*.yaml. Load env.sh
# from prepare.sh first. A result already in $OUT is kept, so a reinterrupted round resumes; delete
# $OUT for a clean round.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
: "${WORK:?load env.sh from prepare.sh first}"
OUT=${OUT:-$WORK/results}
REPS=${REPS:-5}
SIZES=${SIZES:-"1000 10000"}
export CATALOGS=${CATALOGS:-$WORK/catalogs}
mkdir -p "$OUT"
run() { # run $1.json unless it is already there
  local out="$OUT/$1.json"; shift
  [ -f "$out" ] || "$@" "$out"
}
for n in $SIZES; do
  [ -f "$CATALOGS/n$n/catalog.ndjson" ] || python3 "$here/gen.py" "$n" "$CATALOGS/n$n"
  for r in $(seq "$REPS"); do
    for arm in seikika backstage; do
      run "perf-$arm-$n-$r" python3 "$here/measure.py" "$arm" "$CATALOGS/n$n"
    done
  done
  for arm in seikika backstage; do
    run "instances-$arm-$n" python3 "$here/instances.py" "$arm" "$CATALOGS/n$n"
  done
done
for arm in seikika backstage; do
  run "surface-$arm" python3 "$here/surface.py" "$arm" "$CATALOGS/n1000"
done
run footprint python3 "$here/footprint.py"
run sandbox python3 "$here/sandbox.py"
BS_FROM=${BS_UPGRADE_FROM:-v1.52.0} BS_TO=$BACKSTAGE_RELEASE \
  SEIKIKA_OLD=${SEIKIKA_PREV:?no previous release for rollback} \
  run upgrade python3 "$here/upgrade.py"
SEIKIKA_COMMIT=$(python3 -c "import json;print(json.load(open('$WORK/versions.json'))['seikika']['commit'])") \
  python3 "$here/snapshot.py" "$OUT"
