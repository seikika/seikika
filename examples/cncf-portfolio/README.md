# CNCF project field guide

This independent Seikika example asks what a visitor can verify about a project from public evidence.
CNCF has not endorsed the study. OpenFGA is a useful first stop. Its primary branch, registered members,
LFX project and OpenSSF scan have different scopes. The explorer keeps those scopes visible.

## Build the study

From the repository root, with Seikika 0.12.1, Python 3.12 and PyYAML 6.0.3 installed, run

```sh
python3 packages/portfolio/assemble.py examples/cncf-portfolio --out /tmp/cncf --test
```

Open `/tmp/cncf/index.html` or run `seikika report . --skip seikika,seikika-assessments,seikika-languages -o web --out /tmp/replayed` in `/tmp/cncf/workspace`.
The parent links 712 operator-produced repository publications. The [external definitions](external.yaml) add two checks for OpenFGA and youki. Their [receipts](receipts.json) identify the exact files.
The [shared kit](../../packages/portfolio/README.md) and [federation design](https://github.com/seikika/seikika/blob/main/docs/design/federation.md)
describe the package boundary and refresh procedure. This directory contains only data and operator configuration.
The [independent study](../../experiments/portfolio-proof/README.md) found seven missed practices on the holdout.
Inspect the original files before drawing conclusions about missing commands.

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
