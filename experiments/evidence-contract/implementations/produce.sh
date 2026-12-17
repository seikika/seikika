#!/usr/bin/env bash
# Usage: bash produce.sh < requests.ndjson. Requires jq, sha256sum and OpenSSL 3.
# Only disposable test keys. TMPDIR selects scratch space. Exit 0 after responding
# to each line (including rejections), 2 on arguments, nonzero on setup failure.
set -euo pipefail
if (($#)); then
  echo 'usage: bash produce.sh < requests.ndjson' >&2
  exit 2
fi
umask 077
work=$(mktemp -d)
trap 'rm -f -- "$work/key" "$work/body"; rmdir -- "$work"' EXIT

encode_request() {
  local plan hash signature
  plan=$(jq -ceS 'select(.op == "produce" and (.plan.minor | IN(0,1,2))) | .plan' <<<"$request") || return 1
  hash=$(printf 'seikika-trial\n%s' "$plan" | sha256sum) || return 1
  jq -jer '.privateKey' <<<"$request" | base64 -d >"$work/key" || return 1
  jq -cje --arg digest "${hash%% *}" '{
    version: [0,.plan.minor], requires: [], intent: $digest, index, status: "complete",
    captured, rows: [.rows[] | {id,at,value}], extensions: (.extensions | to_entries | sort_by(.key) | from_entries)
  }' <<<"$request" >"$work/body" || return 1
  signature=$(openssl pkeyutl -sign -rawin -keyform DER -inkey "$work/key" -in "$work/body" | openssl base64 -A) || return 1
  jq -cn --rawfile body "$work/body" --arg signature "$signature" '{ok:true, $body, $signature}'
}

while IFS= read -r request; do
  encode_request || echo '{"ok":false}'
done
