#!/usr/bin/env bash
# Regenerate report-ui/fixtures: the report data of the reference portals, rendered by the
# seikika binary built from this checkout. Stories render these; nothing in them is hand-made.
#
#   s4s.json                 Seikika for Seikika (portal/), as pages CI renders it
#   s4s-assessments.json     a subset of that report for the assessment reader tasks
#   openfga.json             examples/openfga-portal over OpenFGA v1.23.0
#   openfga-unmeasured.json  the same with the comparison records left out (--skip portal)
#   starter.json             examples/repo-portal-starter over this repository
#   starter-empty.json       the starter with no connector run: a portal before its first data
#   starter-meta.json        the starter with a third scorecard and the meta-scoring package, as an
#                            operator first adopts it (scripts/fixtures/starter-meta.yaml)
#
# Installs the tools `seikika doctor` lists for portal/ and examples/openfga-portal at their pins:
# actionlint, scorecard and staticcheck as SHA-256-pinned release binaries (scripts/ci-tools.sh),
# zizmor and ruff from portal/'s `tools:` (seikika tools install). It stops if one is still
# missing, since rules would read `unknown` and drift from CI. Linux x86_64, like CI.
set -euo pipefail
cd "$(dirname "$0")/../../.."
pnpm build
cargo build --locked -q
seikika_bin="$PWD/target/debug/seikika"
out="$PWD/npm/report-ui/fixtures"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$out"

TOOLS="${SEIKIKA_CI_TOOLS:-${TMPDIR:-/tmp}/seikika-ci-tools}"
scripts/ci-tools.sh "$TOOLS" actionlint scorecard staticcheck >/dev/null
# The caller's tools win over ~/.local/bin, which can hold another version (#654). When they lack a
# pin, ~/.local/bin goes first, and stays first for the installer, which writes there: installing
# and checking under one order keeps a pin it saw from being shadowed afterwards.
caller_path=$PATH
export PATH="$TOOLS:$caller_path:${HOME}/.local/bin"
"$seikika_bin" doctor .seikika >/dev/null 2>&1 || {
  export PATH="$TOOLS:${HOME}/.local/bin:$caller_path"
  # Only when a pin is still missing: installing ruff needs mise to reach its version index, which a
  # sandbox may block, and the doctor checks the same pins either way.
  "$seikika_bin" doctor .seikika >/dev/null 2>&1 || "$seikika_bin" tools install .seikika >/dev/null
}

examples/openfga-portal/fetch.sh >/dev/null
"$seikika_bin" doctor .seikika >/dev/null
(cd examples/openfga-portal/checkout && "$seikika_bin" doctor .. >/dev/null)

# With each portal's baseline, as pages CI renders it, so campaigns show progress since their start.
"$seikika_bin" report .seikika --skip runner,github-actions --baseline .seikika/results.json -o web --out "$tmp/s4s" >/dev/null
(
  cd examples/openfga-portal/checkout
  "$seikika_bin" report .. --skip github-actions --baseline ../results.json -o web --out "$tmp/openfga" 2>/dev/null
  "$seikika_bin" report .. --skip github-actions,portal -o web --out "$tmp/openfga-unmeasured" 2>/dev/null
)
"$seikika_bin" report examples/repo-portal-starter -o web --out "$tmp/starter" >/dev/null
"$seikika_bin" report examples/repo-portal-starter --skip workspace -o web --out "$tmp/starter-empty" >/dev/null

# The starter plus the meta-scoring package, copied under target/ so the package path resolves.
meta_portal="$PWD/target/fixture-portals/starter-meta"
rm -rf "$meta_portal" && mkdir -p "$meta_portal"
cp -R examples/repo-portal-starter/. "$meta_portal"
cp npm/report-ui/scripts/fixtures/starter-meta.yaml "$meta_portal/starter-meta.yaml"
# The design docs only, so the fixture stays small: a team's catalog, not this repository's.
sed -i.bak 's#docs: \["\*.md", docs/\*\*/\*.md\]#docs: ["*.md", docs/design/*.md]#' "$meta_portal/seikika.yaml" && rm "$meta_portal/seikika.yaml.bak"
grep -q 'docs: \["\*.md", docs/design/\*.md\]' "$meta_portal/seikika.yaml" || {
  echo "fixtures.sh: the starter's docs glob changed; update the starter-meta rewrite" >&2
  exit 1
}
# The package's cards on the track docs/design/meta-standards.md §4.3 gives an adopter.
cat > "$meta_portal/portal-quality.yaml" <<'YAML'
tracks:
  - name: portal-quality
    title: Portal quality
    owner: group:maintainers
    description: Standards people can trust, read and afford to keep.
    links:
    - title: Meta-standards
      url: https://github.com/seikika/seikika/blob/main/docs/design/meta-standards.md
YAML
printf '\ninclude:\n  - starter-meta.yaml\n  - portal-quality.yaml\n  - package: ../../../packages/meta-scoring\n    with: {track: portal-quality}\n' >> "$meta_portal/seikika.yaml"
"$seikika_bin" report "$meta_portal" -o web --out "$tmp/starter-meta" >/dev/null

for name in s4s openfga openfga-unmeasured starter starter-empty starter-meta; do
  python3 -c 'import json,sys; json.dump(json.load(open(sys.argv[1])), open(sys.argv[2], "w"), sort_keys=True, separators=(",", ":"))' \
    "$tmp/$name/report.json" "$out/$name.json"
  echo "$out/$name.json"
done
# The assessment stories need a run and its independent review. When the report has none, the last
# good subset stays, and the script says why.
status=0
node npm/report-ui/scripts/assessment-fixture.mjs "$tmp/s4s/report.json" > "$tmp/s4s-assessments.json" || status=$?
case "$status" in
  0) mv "$tmp/s4s-assessments.json" "$out/s4s-assessments.json" && echo "$out/s4s-assessments.json" ;;
  3) echo "fixtures.sh: kept $out/s4s-assessments.json" >&2 ;;
  *) exit "$status" ;;
esac
