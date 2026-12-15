# CNCF project field guide

This independent Seikika example asks what a visitor can verify about a project from public evidence.
CNCF has not endorsed the study. OpenFGA is a useful first stop. Its primary branch, registered members,
LFX project and OpenSSF scan have different scopes. The explorer keeps those scopes visible.

## Reproduce the report

From this directory, use Seikika 0.12.1, Python 3.12 and PyYAML 6.0.3. The kit includes the
OpenClauseSpec reference reader and its MIT license. In a checkout the same reader lives in
`openclausespec/`. Review the local runner before executing a downloaded package.

```sh
seikika validate .seikika
seikika report .seikika -o json > /tmp/cncf-report.json
python3 -B test_portal.py
python3 -B build.py /tmp/field-guide
```

Open `/tmp/field-guide/index.html` directly. Try `#languages/rust`, `#history/python`, `#go?tool=race`,
`#project/openfga`, `#compare/openfga/prometheus` and `#standards/go-tests`.
The optional DOM test uses Node 24 and jsdom 26.1.0 installed separately.
Run `node site/test.mjs /tmp/field-guide` on the shipped snapshot.

The [federation design](https://github.com/seikika/seikika/blob/main/docs/design/federation.md)
separates a portal's policy from its observations. This example is a consuming portal.
The runner emits a project record and a separate record for each language marker. The practices package maps records and primary checks.
The scope and Go packages add independent scorecards. Removing their includes leaves the base usable
with the CLI. The study builder expects eight project cards and two language cards. It checks subject identity, raw projections,
clause copy and decisions against Seikika's web publication before exporting the study.
The portable clauses live under `clauses/` and `language/`. Their HTTPS identifiers are names for this example.
Use the edition digest to identify exact clause bytes. The Go detector never runs surveyed code.

## Read the results

- On 2026-12-15 the [Landscape](https://github.com/cncf/landscape/blob/24390d6527bf044ef0516eed2e06eee9d4340b83/landscape.yml)
  had 269 top-level project entries across four maturity stages. Retain archived entries. Count project
  entries once, excluding nested project attributes. CoHDI supplied an organization and the listed Curiefense
  repository was unavailable. Neither receives a primary decision. No inference from a similar name.
- The [CLOMonitor registry](https://github.com/cncf/clomonitor/blob/613a679b8e3d191799c1ebd260e1528336139411/data/cncf.yaml)
  supplies repository membership and roles where matched. Member tuples hold repository, head SHA,
  protected flag, named context count, archive flag and role. Exclude GitHub archives from the member gate.
  Empty groups are unknown. One counterexample disproves an all-member claim.
  Among 124 groups with the primary and at least one more active member, 119 had a protected primary
  and 92 protected every member. This observation concerns the registered group only.
- Public branch responses describe settings at collection. A commit cannot pin settings. A zero means
  no visible named context in the observation. Effective rulesets or private checks can differ.
  The file check sees a nonempty regular SECURITY.md under the root, docs or .github, ignoring case.
  It says nothing about response quality. The optional org field is a fallback blob id from the initial census.
- GitHub commit history is anchored to the observed head. Four disjoint 90-day UTC windows exclude the
  collection day. Compare the counts within each row. These are activity histories. Historical policy
  changes require two actual observations, with both scored under the same current clauses.
- [LFX Insights](https://insights.linuxfoundation.org/docs/metrics/health-score/index.html) supplies published
  project results. Match a reviewed slug and primary repository. 258 matches include 233 reported health
  scores. The repository candidate set subtracts the union of archived, excluded and unavailable entries.
  Each metric can cover fewer repositories. [OpenSSF Scorecard](https://scorecard.dev/) supplied 173
  matching primary scans. Preserve the revision and date and treat negative check scores as unavailable.
  Do not sum these sources or describe their differences as a change over time.

## Revisit the original Go survey

The detector found a root module or workspace on 183 of 267 inspected heads. Nested modules are outside
this denominator. Of 141 with root golangci configuration, 47 had no directly recognized lint invocation.
For instance, compare Kubernetes' delegated Makefile with Prometheus' explicit fuzzing workflow.
Neither absence of a direct invocation nor a passing configuration check establishes execution.

Inspect `golang.py` for the exact command patterns and three recognized actions. Only direct shell lines
in Makefile or GNUmakefile recipes and GitHub Actions steps count. The heuristic can miss variable
expansion, wrappers, external CI and delegated scripts, and can include conditional or unused commands.
A missing test or analysis signal stays unknown. A missing Go directive in a readable root manifest is
a gap. Separate job links use narrow label matches from the first 100 GitHub check contexts at the commit.
Check the linked logs before drawing conclusions about tools. No log content is redistributed.

## Explore languages and history

Start with Languages. Each guide explains the practice, identifies the scanned root files,
links authoritative tool documentation and lets you follow an example down to its commit.
A package.json or requirements.txt can support build tooling in a project using other languages.
Readers can inspect the Go survey separately to see what the original direct detector saw.

The two language standards qualify a discoverable test or analysis command. The adapter checks
root Make recipes, package scripts, workflow commands and three named actions. It follows literal
local includes, Makefile redirects, scripts and local action references to a depth of three with a
32-file budget per project. It shows one shortest matching chain. It cannot resolve arbitrary shell
variables, external workflows or conditional execution. Matching a package script does not prove it
runs tests effectively. Unobserved commands stay unknown. Inspect `languages.py` for the exact rules.

GitHub check runs and step conclusions are independent evidence. The extended collector requests up
to 40 contexts, each with up to 40 steps. Only normalized categories, outcomes, step numbers and links
for the same project and revision are retained. A user-defined label may be misleading. A skipped
step inside a successful job is still skipped. Inspect the logs before attributing an outcome to a
tool. Raw source caches are private. Keep them outside the checkout and delete them after review.

The History view uses the latest reachable commit returned by GitHub at each of three UTC cutoffs,
90 days apart. A revision can repeat. Samples describe source as reconstructed from today's graph.
They cannot recover deleted history or prove which default branch was active in the past. Compare
only projects with the selected marker at all four dates. Direct scans use identical detectors at
every date. A disappearing command may have moved. The view never reconstructs CI results or
branch protection from old code.

## Record actual policy changes

`python3 timeline.py record` archives the checked input once. Run `python3 timeline.py sample --days 7`
from a daily operator job to add GitHub policy measurements when due. This is opt-in and uses the
same reviewed roster and REST quota as refresh.py. Run from a trusted checkout. Each UTC day is
immutable. Overlapping invocations cannot replace a different record. No host scheduler is enabled
by the example. Keep the archive with the operator checkout and rebuild to expose new dates.

The archive retains repository IDs, head revisions, measured facts and a digest of the active member
set. The explorer replays them under the current clause editions. Member changes suppress the
corresponding comparisons. Lightweight samples do not measure language commands and keep those
values unknown. The first snapshot alone establishes no policy trend. Use a fresh directory for a
different roster or collection on the same day.

## Collect another observation

Keep `inputs.json` immutable as the prior baseline. Review the roster, IDs, aliases and memberships
against the registries before each run. Update those inputs explicitly when the cohort changes.
With a read-only GitHub CLI login, available quota and a new cache directory, run from a separate copy.

```sh
cp inputs.json prior.json
python3 refresh.py prior.json inventory.json
python3 collect.py inventory.json ./dated-cache next.json --fetch
python3 evidence.py next.json ./dated-cache next-signals.json --fetch
cp next.json inputs.json
cp next-signals.json signals.json
python3 timeline.py record
python3 build.py /tmp/next-guide --previous prior.json
```

Budget about 1,700 GitHub REST reads plus batched GraphQL and one request per applicable external source.
Use UTC. The roster stays fixed until reviewed. The inventory refresh drops auxiliary initial file hints.
A failed request can require a new collection. Keep the cache private and outside version control.
Unchanged, dated caches can be reimported without `--fetch`. Missing external pages and unverified
joins never substitute yesterday's grades. A changed member set is labeled in the comparison.
The kit includes current inputs and dated policy projections. Retain any optional full prior input separately.

## Sources and permitted use

Reviewed for this operator-initiated example on 2026-12-15. The Landscape, CLOMonitor and
[Scorecard](https://github.com/ossf/scorecard) projects publish Apache-2.0 code. The study records
public project facts and links to their sources. It does not redistribute their implementations.
The [GitHub API terms](https://docs.github.com/en/site-policy/github-terms/github-terms-of-service#h-api-terms)
apply to public metadata and file inspection. Respect quotas. No contributor profiles, recruitment,
personal data joins or private repositories are needed. LFX website data is separate from its code
license. Retain only factual metrics, inventory and attribution from public project pages.
No dashboards, workflow bodies or logos are copied into the report. Recheck terms and availability
before running a scheduled or hosted data service. Optional tests use jsdom under MIT.
