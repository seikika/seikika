#!/usr/bin/env bats
# Run bats tests/shell/sync-main.bats from the checkout root with Bash and standard Unix tools.
# The suite exercises cargo, git, python3, sed. Exit 0 means every case passed. Inspect the
# named case on failure.

setup() {
  repo="$BATS_TEST_DIRNAME/../.."
  cd "$BATS_TEST_TMPDIR" || return
  git init -q --bare -b main origin.git
  git clone -q origin.git work 2>/dev/null
  cd work || return
  git config user.name test
  git config user.email test@example.com
  mkdir -p scripts .seikika packages/local-code-review
  cp "$repo/scripts/sync-main.sh" scripts/
  cp "$repo/packages/local-code-review/review.py" packages/local-code-review/
  echo '{"results": "base"}' >.seikika/results.json
  echo one >notes.txt
  git add -A
  git commit -qm base
  git push -q origin main
  git checkout -qb feature
  # No cargo or connectors here: regeneration only marks that it ran.
  export SEIKIKA_SYNC_REGENERATE='echo regenerated >>regenerated.log'
}

# Commit FILE=CONTENT on main and push it, then return to the feature branch.
on_main() {
  git checkout -q main
  echo "$2" >"$1"
  git add "$1"
  git commit -qm "main changes $1"
  git push -q origin main
  git checkout -q feature
}

@test "a conflict in the ratchet baseline alone takes main's copy and stages the merge" {
  echo '{"results": "feature"}' >.seikika/results.json
  git commit -qam "feature baseline"
  on_main .seikika/results.json '{"results": "main"}'

  run scripts/sync-main.sh
  [ "$status" -eq 0 ]
  [[ "$output" == *"took origin/main's .seikika/results.json"* ]]
  [[ "$output" == *"git commit --no-edit --trailer"* ]]
  git rev-parse -q --verify MERGE_HEAD
  [ "$(cat .seikika/results.json)" = '{"results": "main"}' ]
  [ "$(cat regenerated.log)" = regenerated ]
  # The printed candidate is the staged merge, ready for the review trailer.
  candidate=$(printf '%s\n' "$output" | sed -n 's/^  ocr review --commit \([0-9a-f]*\) .*/\1/p')
  trailer=$(python3 packages/local-code-review/review.py trailer "$candidate")
  git commit -q --no-edit --trailer "$trailer"
  [ "$(git rev-list --parents -n1 HEAD | wc -w)" -eq 3 ]
}

@test "a conflict in any other file keeps the merge in progress and names it" {
  echo two >notes.txt
  git commit -qam "feature notes"
  on_main notes.txt three
  head=$(git rev-parse HEAD)

  run scripts/sync-main.sh
  [ "$status" -eq 1 ]
  [[ "$output" == *"  notes.txt"* ]]
  [[ "$output" == *"--continue"* ]]
  git rev-parse -q --verify MERGE_HEAD
  [ "$(git rev-parse HEAD)" = "$head" ]
  [ ! -e regenerated.log ]
}

@test "with another conflict, the baseline is still taken from main and --continue finishes" {
  echo '{"results": "feature"}' >.seikika/results.json
  echo two >notes.txt
  git commit -qam "feature baseline and notes"
  on_main .seikika/results.json '{"results": "main"}'
  on_main notes.txt three

  run scripts/sync-main.sh
  [ "$status" -eq 1 ]
  [[ "$output" == *"took origin/main's .seikika/results.json"* ]]
  [[ "$output" == *"  notes.txt"* ]]
  [[ "$output" != *"  .seikika/results.json"* ]]
  [ "$(cat .seikika/results.json)" = '{"results": "main"}' ]

  run scripts/sync-main.sh --continue
  [ "$status" -eq 1 ]
  [[ "$output" == *"still conflicted"*"  notes.txt"* ]]
  [ ! -e regenerated.log ]

  echo resolved >notes.txt
  git add notes.txt
  run scripts/sync-main.sh --continue
  [ "$status" -eq 0 ]
  [ "$(cat regenerated.log)" = regenerated ]
  [[ "$output" == *"git commit --no-edit --trailer"* ]]
  git rev-parse -q --verify MERGE_HEAD
}

@test "--continue with no merge in progress says so" {
  run scripts/sync-main.sh --continue
  [ "$status" -eq 2 ]
  [[ "$output" == *"no merge in progress"* ]]
}

@test "an untracked file in the merge's way stops it with git's reason" {
  on_main added.txt main
  echo mine >added.txt

  run scripts/sync-main.sh
  [ "$status" -eq 1 ]
  [[ "$output" == *"added.txt"* ]]
  [ ! -f .git/MERGE_HEAD ]
  [ "$(cat added.txt)" = mine ]
}

@test "a branch that already contains main is left alone" {
  run scripts/sync-main.sh
  [ "$status" -eq 0 ]
  [[ "$output" == "up to date with origin/main" ]]
}

@test "uncommitted changes stop the script before it fetches" {
  on_main notes.txt three
  echo dirty >notes.txt

  run scripts/sync-main.sh
  [ "$status" -eq 2 ]
  [[ "$output" == *"commit or stash"* ]]
  [ ! -f .git/MERGE_HEAD ]
}

@test "a failed regeneration leaves the merge staged and exits 1" {
  on_main notes.txt three
  export SEIKIKA_SYNC_REGENERATE=false

  run scripts/sync-main.sh
  [ "$status" -eq 1 ]
  [[ "$output" == *"regeneration failed"* ]]
  git rev-parse -q --verify MERGE_HEAD
}

@test "default regeneration lets the generated checker use a prebuilt worktree binary" {
  on_main notes.txt three
  mkdir "$BATS_TEST_TMPDIR/bin" "$BATS_TEST_TMPDIR/prebuilt"
  printf '#!/bin/sh\nexit 72\n' >"$BATS_TEST_TMPDIR/bin/cargo"
  printf '#!/bin/sh\nexit 0\n' >"$BATS_TEST_TMPDIR/prebuilt/seikika"
  cat >scripts/check-generated.sh <<'SH'
#!/bin/sh
set -eu
[ "$1" = --write ]
[ -x "$SEIKIKA_BIN_DIR/seikika" ]
echo regenerated >regenerated.log
SH
  chmod +x "$BATS_TEST_TMPDIR/bin/cargo" "$BATS_TEST_TMPDIR/prebuilt/seikika" scripts/check-generated.sh

  run env -u SEIKIKA_SYNC_REGENERATE PATH="$BATS_TEST_TMPDIR/bin:$PATH" \
    SEIKIKA_BIN_DIR="$BATS_TEST_TMPDIR/prebuilt" scripts/sync-main.sh
  [ "$status" -eq 0 ]
  [ "$(cat regenerated.log)" = regenerated ]
  git rev-parse -q --verify MERGE_HEAD
}
