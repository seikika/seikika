#!/usr/bin/env bash
# Finish a run, record what the runtime reported for its agent, and start the next one.
#   next.sh RUN PRODUCT SECONDS TOKENS CALLS [NEXTRUN NEXTPRODUCT]
# SCORED=no marks a practice run.
set -euo pipefail
run=$1 product=$2 seconds=$3 tokens=$4 calls=$5
here=$(cd "$(dirname "$0")" && pwd)
results=$here/../results
"$here/run.sh" finish "$run" "$product"
# This command starts while the log is still open. It is the designer's, not the agent's.
grep -v 'harness/next.sh' "$results/runs/$run.host.jsonl" >"$results/host.tmp" || true
mv "$results/host.tmp" "$results/runs/$run.host.jsonl"
pass=$(jq -r .pass "$results/runs/$run.grade.json")
[ -e "$results/runs.tsv" ] || printf 'run\tscored\tproduct\tpass\tseconds\ttokens\ttoolCalls\tnote\n' >"$results/runs.tsv"
printf '%s\t' "$run" "${SCORED:-yes}" "$product" "$pass" "$seconds" "$tokens" "$calls" >>"$results/runs.tsv"
echo "${NOTE:-}" >>"$results/runs.tsv"
tail -1 "$results/runs.tsv"
jq -r '.command | select(startswith("docker exec") | not) | "HOST? " + .[0:200]' "$results/runs/$run.host.jsonl"
[ $# -lt 7 ] || "$here/run.sh" up "$6" "$7"
