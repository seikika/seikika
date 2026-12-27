#!/usr/bin/env bash
# Record what the runtime reported for the agent of one run, grade it, and take its machine down.
#   next.sh RUN SECONDS TOKENS CALLS       SCORED=no NOTE=why for a run that does not count
set -euo pipefail
run=$1 seconds=$2 tokens=$3 calls=$4
here=$(cd "$(dirname "$0")" && pwd)
table=$here/../results/runs.tsv
read -r product start <"${SB:-/srv/j}/runs/$run/kind"
"$here/run.sh" finish "$run" || true
[ -e "$table" ] || printf 'run\tscored\tproduct\tstart\tpass\tseconds\ttokens\ttoolCalls\tnote\n' >"$table"
pass=$(jq -r .pass "$here/../results/runs/$run.grade.json")
printf '%s\t' "$run" "${SCORED:-yes}" "$product" "$start" "$pass" "$seconds" "$tokens" "$calls" >>"$table"
echo "${NOTE:-}" >>"$table"
tail -1 "$table"
# A failed machine stays up, so that the verdict can be looked into.
[ "$pass" != true ] || "$here/run.sh" down "$run"
