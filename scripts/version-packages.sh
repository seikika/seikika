#!/usr/bin/env bash
# Called by Version Packages from a clean main checkout.
set -euo pipefail

branch=changeset-release/version-packages
ref="refs/heads/$branch"
base=$(git rev-parse HEAD)

if [[ -n $(git status --porcelain) ]]; then
  echo "Version Packages requires a clean checkout" >&2
  exit 1
fi
python3 -B scripts/apply-changesets.py
if [[ -z $(git status --porcelain) ]]; then
  exit 0
fi
if ! git diff --quiet -- Cargo.toml; then
  cargo update --workspace
fi

gh auth setup-git
# Snapshot the branch before deciding which candidate to replace. An empty
# lease creates the branch only if another run hasn't created it first.
refs=$(git ls-remote origin refs/heads/main "$ref")
main=$(awk '$2 == "refs/heads/main" { print $1 }' <<<"$refs")
previous=$(awk -v ref="$ref" '$2 == ref { print $1 }' <<<"$refs")
if [[ "$base" != "$main" ]]; then
  echo "main advanced; regenerate from the current main" >&2
  exit 1
fi

git add -A
tree=$(git write-tree)
if [[ -n "$previous" ]] &&
  [[ $(git show -s --format='%P %T' "$previous" 2>/dev/null || true) == "$base $tree" ]]; then
  echo "Candidate already pushed at $previous"
else
  git -c user.name='github-actions[bot]' \
    -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
    commit -m "Version packages"
  git push --force-with-lease="$ref:$previous" origin "HEAD:$ref"
fi

# PR lookup failure is different from a successful empty result.
number=$(gh api --method GET 'repos/{owner}/{repo}/pulls' -f base=main -f state=open \
  -f "head=${GITHUB_REPOSITORY_OWNER}:$branch" --jq '.[0].number // empty')
if [[ -n "$number" ]]; then
  echo "Updated Version Packages PR #$number"
elif ! gh pr create --base main --head "$branch" --title "Version Packages" \
  --body 'Review the versions, changelogs and lockfiles in this diff. Merging authorizes the changed npm packages and, for a portable version bump, the crates, binary archives and release image. Publishing waits for CI on the merged revision. See docs/RELEASING.md for checks and retry instructions.'; then
  echo "Candidate is on $branch. An authorized maintainer can open its PR against main or retry Version Packages." >&2
  exit 1
fi
