---
date: 2026-12-31
---

# Independent review of the public contracts

15 of the 20 [public contracts](../design/public-contracts.md) were assessed against
`public-contract-quality` by an agent (Claude Opus 5.6) that wrote neither the catalog nor the
rubric. The HTTP API, the agent tools, CEL, entity IDs and package pins wait for changes on their
way. The verdicts and quotes are in `.seikika/assessments/public-contract-quality/`. This entry
holds the trials behind them and what was hard to judge. All ran on commit `3683e35b`, with the
published 0.20.0 and 0.21.0 programs for comparison.

## Result

No contract passes all four criteria.

| Criterion | Pass | Fail |
| --- | --- | --- |
| The promise is clear | 2 | 13 |
| Visible behavior is listed | 0 | 15 |
| A break would be caught | 1 | 14 |
| Change has a path | 7 | 8 |

Portable datasets come closest and can serve as the model. The connector protocol, assessed before
by the rubric's author, loses two of its three passes.

## Breaks that the release checks missed

Each change was made in the code, the contract's listed tests were run, and the change was reverted.

| Contract | Change | Listed tests |
| --- | --- | --- |
| Connector protocol | Feature `retry` and field `retry_after` renamed in hub and schema | 32 passed |
| Reserved kinds | Rubric ids start with another word | 9 passed |
| Ratchet baseline | Key that stores campaign starts renamed | The release test passed; a test that states the key failed |
| Assessment files | Hash calculation of rubrics with revisions | 25 passed |
| Command line | `verify`, new in 0.21.0, renamed | 4 passed |
| Deployment settings | `SEIKIKA_SURFACES=off` becomes `none` | 2 passed |
| Metrics | Label `outcome` renamed in the code | The release test passed; `metric_values.rs` failed |
| GitHub steps | Ratchet `mode: check` renamed | 2 passed |
| Portable datasets | Format name changed in writer and reader | The release matrix failed, as it should |

One cause is common. `scripts/version-packages.sh` renews only the fixtures in `seikika-model`. The
lists of commands, settings, steps and metrics still describe 0.20.0, so what 0.21.0 added has no
protection.

## Trials as a user

- Connectors: a portal refuses an unknown field without `x_`, although the catalog's promise says
  that peers ignore it. A 3 MB batch was accepted, although `v1.md` states a limit of 2 MiB. The
  code allows 8 MiB. `protocol: v2` is refused with both versions named.
- Baseline: a level that the scorecard doesn't have compares as a change and exits 0.
- Access model: `seikika validate` reports no error for `schema 1.2`, and the server then refuses to
  start.
- Manifest: `portal.seikika: 9.99` validates without a message.
- Database: 0.20.0, this commit and 0.20.0 again ran on one Postgres 16 database, and the entity was
  still served.
- Not tried: a Backstage client, a page component in a browser, a GitHub workflow and the Helm chart.
  Those verdicts rest on reading.

## Where the rubric is unclear

| Point | Effect | Proposal |
| --- | --- | --- |
| "Pick two plausible changes" leaves the choice to the reviewer | Two reviewers can reach opposite verdicts from the same page | Name the changes to try: rename, new required part, changed default, changed meaning, lower limit |
| "Fail and name the most consequential missing" has no threshold | Every list fails, since a reviewer always finds one more | Fail only when the missing behavior was seen in use, or would change a stored value, a result or access |
| "A break would be caught" doesn't say if acceptance is enough | The manifest check guards acceptance well and says nothing about meaning. It fails here because its promise names both | Judge against the words of the promise |
| The same criterion doesn't cover a contract without a release check | Five contracts fail here and in the deterministic scorecard for one reason | Let the scorecard decide that case, and judge the listed tests here |
| "Change has a path" mixes a marker, a reader and a notice | Four contracts pass because an old copy is refused or pinned, with no promised notice | Say which are required, or split the notice into its own criterion |
| The pass examples describe the connector protocol, and one says that peers ignore unknown fields | They suggest the answer for that contract, and the example is wrong for the host | Use an invented contract |
| A review's hash covers the catalog entry, the specification and the schemas | New behaviors, or a changed test, leave the review fresh although two criteria are about them | Add the behavior files and the tests to `hashPaths` |

The rubric is unchanged here, since a new revision makes these reviews outdated. Its author decides.
