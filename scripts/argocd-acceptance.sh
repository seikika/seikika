#!/usr/bin/env bash
# Argo CD acceptance (docs/design/connector-adapters.md §5.2): the argocd connector through Seikika.
# It validates examples/argocd, runs the conformance kit, then previews, runs and verifies the
# `sync` action with `seikika run`: Seikika tracks the argocd-sync record until Argo CD finishes,
# refreshes the application and checks the postcondition, which must not hold before the run.
# Without ARGOCD_URL it starts the test suite's stand-in Argo CD (examples/mock-argocd.rs). With
# ARGOCD_URL and ARGOCD_TOKEN it uses that Argo CD and syncs ARGOCD_APP (namespace/name).
# Usage: scripts/argocd-acceptance.sh   (KEEP=1 keeps $WORK; SEIKIKA_BIN_DIR picks a build)
set -euo pipefail
trap 'echo "FAIL: line $LINENO exited $?" >&2' ERR
cd "$(dirname "$0")/.."
BIN=$(cd "${SEIKIKA_BIN_DIR:-target/debug}" && pwd)
WORK=$(mktemp -d)
MOCK_PID=
cleanup() {
  [ -n "$MOCK_PID" ] && kill "$MOCK_PID" 2>/dev/null
  if [ -n "${KEEP:-}" ]; then echo "kept $WORK"; else rm -rf "$WORK"; fi
}
trap cleanup EXIT
fail() {
  echo "FAIL: $*" >&2
  exit 1
}

if [ -z "${ARGOCD_URL:-}" ]; then
  mock=$BIN/examples/mock-argocd
  if [ ! -x "$mock" ]; then
    cargo build -q -p seikika-connector-argocd --example mock-argocd
    mock=$PWD/target/debug/examples/mock-argocd
  fi
  "$mock" >"$WORK/url" &
  MOCK_PID=$!
  for _ in $(seq 50); do
    if [ -s "$WORK/url" ]; then break; fi
    sleep 0.1
  done
  ARGOCD_URL=$(cat "$WORK/url")
  [ -n "$ARGOCD_URL" ] || fail "the stand-in Argo CD did not start"
  ARGOCD_TOKEN=argocd-canary-token-7f3a9c
fi
APP=${ARGOCD_APP:-argocd/guestbook}
ENTITY="application:${APP/\//.}"
export ARGOCD_URL ARGOCD_PUBLIC_URL=${ARGOCD_PUBLIC_URL:-$ARGOCD_URL}
export SEIKIKA_SECRET_ARGOCD_TOKEN=${ARGOCD_TOKEN:?ARGOCD_TOKEN is required with ARGOCD_URL}
export SEIKIKA_CONNECTORS_DIR=$BIN SEIKIKA_STATE_DIR=$WORK/state
# Git as a fresh machine has it: a user's global or system config (commit signing,
# push.negotiate, hooks) must not change what this run sees (#490). The run's own global config
# holds only an identity, so a repository's own user.name (Seikika's clones) still wins.
export GIT_CONFIG_GLOBAL=$WORK/gitconfig GIT_CONFIG_NOSYSTEM=1
printf '[user]\n\tname = acceptance\n\temail = acceptance@example.com\n' >"$GIT_CONFIG_GLOBAL"

echo "== validate and conformance against $ARGOCD_URL"
"$BIN/seikika" validate examples/argocd
config=$(jq -nc --arg url "$ARGOCD_URL" --arg token "$ARGOCD_TOKEN" '{url: $url, token: $token}')
"$BIN/seikika" connector test --name argocd --portal examples/argocd --config "$config" -- "$BIN/seikika-connector-argocd" | tail -1

echo "== sync $APP through seikika run"
cp -r examples/argocd "$WORK/portal"
git -C "$WORK/portal" init -q
git -C "$WORK/portal" add -A
git -C "$WORK/portal" -c user.name=acceptance -c user.email=acceptance@example.com commit -qm portal
run() { (cd "$WORK/portal" && "$BIN/seikika" run "$@" -o json); }
run sync --entity "$ENTITY" >"$WORK/preview.json" || fail "preview: $(cat "$WORK/preview.json")"
jq -e '.executor_preview and (.blockers | length == 0) and (.effects[0].operation == "update")' \
  "$WORK/preview.json" >/dev/null || fail "unexpected preview: $(cat "$WORK/preview.json")"
token=$(jq -r .confirm_token "$WORK/preview.json")
run sync --entity "$ENTITY" --confirm "$token" --wait >"$WORK/run.json" || fail "run: $(cat "$WORK/run.json")"
jq -e '.state == "succeeded" and .verification.held and (.verification.held_before | not)
  and .outputs.tracks.kind == "argocd-sync"' "$WORK/run.json" >/dev/null ||
  fail "the run was not verified: $(jq -c '{state, verification, error, outputs}' "$WORK/run.json")"
if grep -rqF "$ARGOCD_TOKEN" "$WORK/preview.json" "$WORK/run.json" "$WORK/state"; then
  fail "the Argo CD token appears in a run record"
fi
echo "ok: $(jq -r '.id + " synced " + .outputs.application + " to " + .outputs.revision' "$WORK/run.json")"
