#!/usr/bin/env bash
# Merge the latest base branch into the current branch and regenerate what CI diffs.
#
#   scripts/sync-main.sh [BASE]   BASE defaults to main
#
# The ratchet baseline (.seikika/results.json) is never hand-merged (D95): a conflict there takes
# the base's copy, and the regeneration step rewrites it from this branch's tree. Any other
# conflict aborts the merge and lists the files. The merge is left staged, not committed: the
# Open Code Review trailer is a maintainer's declaration that the review took place, so the script
# prints the candidate to review and the commit command instead of writing the trailer itself.
#
# SEIKIKA_SYNC_REGENERATE replaces the regeneration command (default: cargo build, then
# scripts/check-generated.sh --write). Needs git and python3, plus cargo for the default.
#
# Exit status: 0 when the merge is staged or the branch already contains BASE; 1 when a conflict
# needs resolving by hand, git refuses the merge, or regeneration fails (the merge stays staged);
# 2 when tracked files have uncommitted changes.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

base=${1:-main}
baseline=.seikika/results.json
review=packages/local-code-review/review.py

if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
  echo "commit or stash your changes first" >&2
  exit 2
fi

git fetch -q origin "$base"
if git merge-base --is-ancestor FETCH_HEAD HEAD; then
  echo "up to date with origin/$base"
  exit 0
fi

if ! merged=$(git merge --no-commit --no-ff -q FETCH_HEAD 2>&1); then
  mapfile -t conflicts < <(git diff --name-only --diff-filter=U)
  if [ "${#conflicts[@]}" -eq 0 ]; then
    # Git refused before merging (an untracked file in the way, say): nothing to abort.
    echo "$merged" >&2
    exit 1
  fi
  if [ "${conflicts[*]}" != "$baseline" ]; then
    echo "merge conflicts to resolve by hand:" >&2
    printf '  %s\n' "${conflicts[@]}" >&2
    git merge --abort
    exit 1
  fi
  git checkout -q --theirs -- "$baseline"
  git add -- "$baseline"
  echo "took origin/$base's $baseline; regenerating it from this branch"
fi

regenerate=${SEIKIKA_SYNC_REGENERATE:-cargo build -q && scripts/check-generated.sh --write}
if ! bash -c "$regenerate"; then
  echo "regeneration failed: the merge is staged, fix what it reports before committing" >&2
  exit 1
fi
git add -u

candidate=$(python3 "$review" candidate)
cat <<EOF
merged origin/$base; review the merge, then commit it:
  ocr review --commit $candidate   (or delegate mode: packages/local-code-review/README.md)
  git commit --no-edit --trailer "\$(python3 $review trailer $candidate)"
EOF
