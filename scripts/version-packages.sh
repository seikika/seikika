#!/usr/bin/env bash
# Run scripts/version-packages.sh from a clean main checkout in GitHub Actions with Git, gh,
# Node and pnpm. Requires GITHUB_OUTPUT and GITHUB_REPOSITORY_OWNER. Can publish a branch.
# Success exits 0. Other failures exit nonzero.
# Called by Version Packages from a clean main checkout.
set -euo pipefail

branch=changeset-release/version-packages
ref="refs/heads/$branch"
base=$(git rev-parse HEAD)

if [[ -n $(git status --porcelain) ]]; then
  echo "Version Packages requires a clean checkout" >&2
  exit 1
fi
plan=$(mktemp)
body=$(mktemp)
trap 'rm -f "$plan" "$body"' EXIT
node scripts/release/apply.ts | tee "$plan"
if [[ -z $(git status --porcelain) ]]; then
  exit 0
fi
if ! git diff --quiet -- Cargo.toml; then
  cargo update --workspace
  # What this release accepts and names, for the next one to be compared with: reserved kinds,
  # schemas, example portals, commands, settings, GitHub steps, metrics and a connector's session
  # (docs/design/public-contracts.md). The released tests fail a removal.
  if [[ -d crates/seikika-model ]]; then
    # Two of these programs embed the built pages, which this job doesn't have. None of the
    # snapshots shows a page, so an empty one does. Git ignores them.
    for page in seikika-api/ui-dist/{index,diagram}.html \
      seikika-cli/report-dist/{report.html,seikika-report.js}; do
      mkdir -p "crates/${page%/*}"
      [[ -e crates/$page ]] || : >"crates/$page"
    done
    assets=crates/seikika-api/ui-dist/assets.rs
    [[ -e $assets ]] || echo 'const ASSETS: &[(&str, &str, &[u8], &[u8])] = &[];' >"$assets"
    version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
    SEIKIKA_RELEASE="v$version" cargo test -q -p seikika-model -p seikika-connect-core \
      write_released -- --ignored
    SEIKIKA_RELEASE="v$version" cargo test -q -p seikika-cli --test released_outputs write_released -- --ignored
    # Nor can the next one take back what this one promises callers of /v1 and the MCP tools
    # (docs/design/api-contract.md).
    SEIKIKA_RELEASE="v$version" cargo test -q -p seikika-serve --test contract write_released -- --ignored
  fi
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
  candidate=$previous
  echo "Candidate already pushed at $previous"
else
  git -c user.name='github-actions[bot]' \
    -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
    commit -m "Version packages"
  candidate=$(git rev-parse HEAD)
  git push --force-with-lease="$ref:$previous" origin "HEAD:$ref"
fi

# PR lookup failure is different from a successful empty result.
number=$(gh api --method GET 'repos/{owner}/{repo}/pulls' -f base=main -f state=open \
  -f "head=${GITHUB_REPOSITORY_OWNER}:$branch" --jq '.[0].number // empty')
{
  echo 'Review the versions, changelogs and lockfiles. Merging authorizes the changed release lanes. Publishing waits for CI on the merged revision.'
  echo
  echo '### Release impact'
  echo
  LC_ALL=C awk '/^impact: / {
    line="    " substr($0,9)
    if (used+length(line)>55000) { print "    See .changeset/release-plan.json for the full plan."; exit }
    print line; used+=length(line)+1
  }' "$plan"
  echo
  echo 'See docs/RELEASING.md for checks and retry instructions.'
} >"$body"

if [[ -n "$number" ]]; then
  gh api --method PATCH "repos/{owner}/{repo}/pulls/$number" -F "body=@$body" --silent
  echo "Updated Version Packages PR #$number"
elif ! gh pr create --base main --head "$branch" --title "Version Packages" \
  --body-file "$body"; then
  echo "Candidate is on $branch. An authorized maintainer can open its PR against main or retry Version Packages." >&2
  exit 1
fi

# Only a candidate the writer produced from this main tree can supply builds.
if [[ -n ${GITHUB_OUTPUT:-} && -n ${version:-} ]]; then
  [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
  printf 'candidate=%s\ntag=v%s\n' "$candidate" "$version" >>"$GITHUB_OUTPUT"
fi
