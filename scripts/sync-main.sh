#!/usr/bin/env bash
# Merge the latest base branch into the current branch and regenerate what CI diffs.
#
#   scripts/sync-main.sh [BASE]      BASE defaults to main
#   scripts/sync-main.sh --continue  after resolving the other conflicts by hand
#
# The ratchet baseline (.seikika/results.json) is never hand-merged (D95): a conflict there takes
# the base's copy, and the regeneration step rewrites it from this branch's tree. Any other
# conflict leaves the merge in progress, with the baseline already taken, and lists the files:
# resolve and `git add` them, then run `--continue` to regenerate and stage the merge. The merge is
# left staged, not committed: the Open Code Review trailer is a maintainer's declaration that the
# review took place, so the script prints the candidate to review and the commit command instead
# of writing the trailer itself.
#
# SEIKIKA_SYNC_REGENERATE replaces the regeneration command (default: cargo build, then
# scripts/check-generated.sh --write). Needs git and python3, plus cargo for the default.
#
# Exit status: 0 when the merge is staged or the branch already contains BASE; 1 when a conflict
# needs resolving by hand (the merge stays in progress), git refuses the merge, or regeneration
# fails (the merge stays staged); 2 when tracked files have uncommitted changes, or --continue
# finds no merge in progress.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

baseline=.seikika/results.json
review=packages/local-code-review/review.py

# The files git still marks as conflicted. A command substitution, so a git failure stops the
# script under errexit.
unmerged() {
  local files
  files=$(git diff --name-only --diff-filter=U)
  [ -z "$files" ] || printf '%s\n' "$files"
}

if [ "${1:-}" = --continue ]; then
  if ! git rev-parse -q --verify MERGE_HEAD >/dev/null; then
    echo "no merge in progress: run scripts/sync-main.sh [BASE] first" >&2
    exit 2
  fi
  left=$(unmerged)
  if [ -n "$left" ]; then
    echo "still conflicted; resolve and git add them, then rerun --continue:" >&2
    printf '%s\n' "$left" | sed 's/^/  /' >&2
    exit 1
  fi
  base="the base"
else
  base=origin/${1:-main}
  if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
    echo "commit or stash your changes first" >&2
    exit 2
  fi

  git fetch -q origin "${1:-main}"
  if git merge-base --is-ancestor FETCH_HEAD HEAD; then
    echo "up to date with $base"
    exit 0
  fi

  if ! merged=$(git merge --no-commit --no-ff -q FETCH_HEAD 2>&1); then
    conflicts=$(unmerged)
    if [ -z "$conflicts" ]; then
      # Git refused before merging (an untracked file in the way, say): nothing to abort.
      echo "$merged" >&2
      exit 1
    fi
    if printf '%s\n' "$conflicts" | grep -qxF "$baseline"; then
      git checkout -q --theirs -- "$baseline"
      git add -- "$baseline"
      echo "took $base's $baseline; the regeneration rewrites it from this branch"
    fi
    left=$(unmerged)
    if [ -n "$left" ]; then
      echo "merge conflicts to resolve by hand; the merge stays in progress:" >&2
      printf '%s\n' "$left" | sed 's/^/  /' >&2
      echo "resolve and git add them, then run scripts/sync-main.sh --continue (or git merge --abort)" >&2
      exit 1
    fi
  fi
fi

regenerate=${SEIKIKA_SYNC_REGENERATE:-cargo build -q && scripts/check-generated.sh --write}
if ! bash -c "$regenerate"; then
  echo "regeneration failed: the merge is staged, fix what it reports before committing" >&2
  exit 1
fi
git add -u

candidate=$(python3 "$review" candidate)
cat <<EOF
merged $base; review the merge, then commit it:
  ocr review --commit $candidate   (or delegate mode: packages/local-code-review/README.md)
  git commit --no-edit --trailer "\$(python3 $review trailer $candidate)"
EOF
