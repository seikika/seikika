#!/usr/bin/env bash
# Run scripts/start-dist-release.sh [COMMIT] from the release job. Requires RELEASE_TAG,
# GITHUB_SHA, Git and authenticated gh. This can push a tag and dispatch a release. Success
# exits 0. Other failures exit nonzero.
# The registry smoke checks and image rehearsal have passed for this merge.
set -euo pipefail
[[ "$RELEASE_TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]
sha=${1:-$GITHUB_SHA}
[[ $(git rev-parse HEAD) == "$sha" ]]
ref="refs/tags/$RELEASE_TAG"
gh auth setup-git
remote=$(git ls-remote origin "$ref" "$ref^{}")
if [[ -z "$remote" ]]; then
  git push origin "$sha:$ref"
fi

# A run can be accepted before its response or listing reaches us. Only
# explicit throttling permits another dispatch in this attempt.
dispatch=true
for delay in 0 15 45 60; do
  if ((delay)); then sleep "$delay"; fi
  remote=$(git ls-remote origin "$ref" "$ref^{}")
  if [[ $(awk 'END {print $1}' <<<"$remote") != "$sha" ]]; then
    echo "Release tag $RELEASE_TAG is missing or changed" >&2
    exit 1
  fi
  runs=$(gh run list --workflow release.yml --commit "$sha" --limit 100 \
    --json headBranch,event,status,conclusion,url)
  existing=$(jq -cs --arg tag "$RELEASE_TAG" '
    if length != 1 then error("missing release lookup") else .[0] end |
    if type != "array" or length >= 100 then error("incomplete release lookup") end |
    map(select(.headBranch == $tag and
      (.event == "workflow_dispatch" or .event == "push"))) |
    if length > 1 then error("duplicate release runs") else first // empty end' <<<"$runs")
  if [[ -n "$existing" ]]; then
    echo "Release workflow: $(jq -r .url <<<"$existing")"
    if jq -e '.status == "completed" and .conclusion != "success"' <<<"$existing" >/dev/null; then
      echo "Rerun the failed release workflow on its original tag." >&2
      exit 1
    fi
    exit 0
  fi
  if [[ $dispatch == false ]]; then continue; fi
  if response=$(gh workflow run release.yml --ref "$RELEASE_TAG" 2>&1); then
    echo "$response"
    exit 0
  fi
  echo "$response" >&2
  case "${response,,}" in
    *"http 429"* | *"http 403"*"rate limit"* | *"rate limit"*"http 403"*) ;;
    *) dispatch=false ;;
  esac
done
echo "Dispatch unresolved. Inspect runs for $RELEASE_TAG before retrying." >&2
exit 1
