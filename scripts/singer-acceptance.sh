#!/usr/bin/env bash
# Singer adapter acceptance (docs/design/connector-adapters.md §4): the singer connector through
# Seikika. It validates examples/singer, runs the conformance kit, then reads the example's tap
# live with `seikika report` and checks the scores equal those of the committed fixture.
# Without SINGER_TAP it uses examples/singer/tap/replay-tap.sh, which replays what MeltanoLabs
# tap-csv 1.2.0 printed for examples/singer/tap/services.csv. With SINGER_TAP set to tap-csv (or
# another CSV tap) it reads that file through the tap.
# Usage: scripts/singer-acceptance.sh   (SEIKIKA_BIN_DIR picks a build)
set -euo pipefail
trap 'echo "FAIL: line $LINENO exited $?" >&2' ERR
cd "$(dirname "$0")/.."
BIN=$(cd "${SEIKIKA_BIN_DIR:-target/debug}" && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
fail() {
  echo "FAIL: $*" >&2
  exit 1
}

export SINGER_TAP=${SINGER_TAP:-$PWD/examples/singer/tap/replay-tap.sh}
export SERVICES_CSV=${SERVICES_CSV:-$PWD/examples/singer/tap/services.csv}
export SEIKIKA_CONNECTORS_DIR=$BIN SEIKIKA_STATE_DIR=$WORK/state

echo "== validate and conformance with $SINGER_TAP"
"$BIN/seikika" validate examples/singer
"$BIN/seikika" connector test --name inventory --portal examples/singer -- "$BIN/seikika-connector-singer" | tail -1

echo "== read the tap live and compare with the fixture"
scores() { jq -S '.scores' "$1"; }
"$BIN/seikika" report examples/singer -o json --out "$WORK/live.json"
"$BIN/seikika" report examples/singer --fixtures -o json --out "$WORK/fixture.json"
if ! diff <(scores "$WORK/live.json") <(scores "$WORK/fixture.json"); then
  fail "the live read scores differently from examples/singer/fixtures"
fi
echo "ok: $(jq -c '[.scores[] | to_entries[] | .key + "=" + .value.level]' "$WORK/live.json")"
