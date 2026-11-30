#!/usr/bin/env bash
# The registry smoke checks and image rehearsal have passed for this merge.
set -euo pipefail
[[ "$RELEASE_TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]
[[ $(git rev-parse HEAD) == "$GITHUB_SHA" ]]
ref="refs/tags/$RELEASE_TAG"
gh auth setup-git
remote=$(git ls-remote origin "$ref" "$ref^{}")
if [[ -z "$remote" ]]; then
  git push origin "$GITHUB_SHA:$ref"
else
  # Prefer the peeled commit of an annotated tag. Never move an existing tag.
  target=$(awk 'END {print $1}' <<<"$remote")
  if [[ "$target" != "$GITHUB_SHA" ]]; then
    echo "Release tag $RELEASE_TAG already identifies another revision" >&2
    exit 1
  fi
fi

# The built-in token does not trigger cargo-dist on a tag push. Dispatch the
# existing workflow on that tag; a retry uses an existing run when available.
runs=$(gh run list --workflow release.yml --commit "$GITHUB_SHA" --limit 100 \
  --json headBranch,event,status,conclusion,url)
existing=$(jq -c --arg tag "$RELEASE_TAG" 'map(select(.headBranch == $tag and
  (.event == "workflow_dispatch" or .event == "push"))) | first // empty' <<<"$runs")
if [[ -n "$existing" ]]; then
  echo "Release workflow: $(jq -r .url <<<"$existing")"
  if jq -e '.status == "completed" and .conclusion != "success"' <<<"$existing" >/dev/null; then
    echo "Rerun the failed release workflow on its original tag." >&2
    exit 1
  fi
else
  gh workflow run release.yml --ref "$RELEASE_TAG"
fi
