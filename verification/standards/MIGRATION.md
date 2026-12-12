# Internal standards migration

**Historical foundation trial.** The classifications below belong to the
[trial checkout](https://github.com/seikika/seikika/blob/4cab71fe234c7bac05b9b2828e774c2bce529e95/README.md). They leave the current portal's policy intact.
Run historical audit commands from that checkout.

**Proposed for maintainer review.** This is a change in policy and implementation. An adapted item points to the requirement that now owns its intent. It does not promise an identical verdict or prove that the subject satisfies it.

The [source map](migration.tsv) records 700 entries from [83 source files](sources.sha256) in the original Seikika working tree based on `350ac974`, including the in-progress Clippy migration. The digests identify the exact inputs. From that checkout, run `sha256sum -c /path/to/standards/sources.sha256`. The original tree is needed only to audit provenance.

| Original inventory | Entries | How to read them |
| --- | ---: | --- |
| Scorecard rules | 389 | 200 adapted, 189 retired. Original level retained as history. |
| Rubric criteria | 62 | 49 adapted, 13 retired. Judgment needs independent evidence. |
| Decision guards | 127 | Decision ID and guard ID preserved. Old implementation tests are no longer executable here. |
| Testing contracts and lifecycle stages | 51 | 24 risk contracts and 27 stages. The new scope covers local maintenance and definition sharing. |
| Profiles, tracks, campaigns and waiver | 43 | 22 language profiles, 8 tracks, 12 initiatives, 1 exception. No old deadlines, standings or exemptions imported. |
| Other inputs | 28 | 10 selected OpenSSF checks, one Clippy clause and 17 grouped maintainer instructions. |

The map includes the internal portal, imported packages with actual names, both SARIF instances, the author benchmark and the standalone Rust test report. Generated reports, old scores, findings, fixture copies and historical assessment evidence are not additional standards. The inventory covers these declared sources, not every statement ever made in a design document.

## Independent audit

An independent reconstruction of the first map at revision `2be85739` found three missing package campaigns, 26 obligations credited to the wrong system and 34 rows with substantive gaps. The [audit notes](initial-audit.tsv) record that review against the initial edition by original line number. The map now includes all three campaigns and retires those 26 items. Run `python3 -B tests/migration.py /path/to/original` from the root with PyYAML to reconstruct all 700 identities and historical levels, checking the 83 direct sources and [23 supporting inputs](context.sha256). It requires the original working files, including changes outside Git history.

The gaps prompted changes to unit test selection, checklist size, agent guidance, file assignment and [review requirements](MEASUREMENTS.md). The latter now describe what evidence is needed. Their adoption does not establish that a reviewer has supplied it. The agent guidance check approximates invisible character handling, and file assignment is checked separately from actual producer coverage. Unlinked Rust files remain visible to coverage when that collector runs.

The [defect controls](https://github.com/seikika/seikika/blob/4cab71fe234c7bac05b9b2828e774c2bce529e95/tests/defects.tsv) cover each executable clause with at least one representative failure or incomplete observation. Against the same temporary inputs, the first adapters passed a spurious test command, an empty heading, a missing guide, empty task recipes, a command mentioned only in a comment and a stale Cargo.lock. The revised adapters reject the first five and withhold lock evidence in the last case. These comparisons concern the two foundation adapters. They do not claim exact equivalence to the retired portal evaluator.

## What changed

* The map has **344 adapted entries and 356 retired entries**. The last column gives one or more clause filenames without the extension, separated by `+`, or a retirement reason below. One replacement can cover multiple prior items. All current obligations are in [the adoption inventory](inventory.tsv). The [charter](https://github.com/seikika/seikika/blob/4cab71fe234c7bac05b9b2828e774c2bce529e95/CHARTER.md) also supplies the new trust and replay requirements.
* Rust's old 50-line inclusion threshold is gone. All current workspace crates have to produce evidence. Source thresholds remain separate, including 80% and 100% public documentation, 150 and 80 lines, 30 and 15 complexity, and zero uncovered lines. The test gate now rejects skips even when explained. Shared dependencies moved to workspace declarations. The original thiserror waiver does not apply to another package.
* The old levels and regression baseline no longer determine enforcement. Gate selection is a proposed local policy. Advisory status keeps missing optional tools visible and avoids treating a stretch goal as authorization to ship. Review status applies to the relevant event or candidate. A signed finding can fail a review even if every gate passed.
* The CLI combines operator and user surfaces. Public JSON applies to decisions, while pack and keygen return machine-usable values directly. The new package is a bundle of immutable definitions. Package review covers its guide, scope, compatibility and prerequisites. There is no executable extension installation.
* Old review and decision requirements now apply to scoped evidence. The map keeps links to earlier decisions by ID. Future decisions need a dated, preserved record, an identified failure and either a working check or a reason for human judgment. This proposed migration is subject to the charter's own independent review requirement.
* The maintainer path is plan, build, test, verify, review, release decision and retrospective. The author path is write, exercise, bundle, share and verify. Local build, tests, replay and bundle verification are executable. Release automation, external distribution, independent assessments and post-release outcomes remain unproven. The trial is evidence for reuse, not a production deployment.

## Retirement reasons

| Code | Scope removed from this experiment |
| --- | --- |
| `comparison` | The prior Backstage feature, performance and footprint comparison targeted a portal. Comparative experiment controls remain. |
| `portal` | Hosted catalog, MCP, caller surfaces, storage, identity, provider compatibility or hosted user flows |
| `connector` | Legacy connector host, refresh, transport, batch protocol and delivery semantics |
| `kinds`, `levels`, `cel` | Catalog schemas, computed field budgets, ladders, standings, ratchets and expression engine |
| `skills`, `site` | Packaged plugins, skill distributions, public site, Storybook and browser sandboxes |
| `language` | Source ecosystems absent here, including npm, standalone shell suites and deployment languages |
| `deployment`, `workflow` | Hosted monitoring, images, publishing, issue tooling and specific GitHub workflows. Generic release security and CI evidence obligations remain. |
| `schema`, `parameters`, `oci` | JSON Schema publishing, parameterized package manifests and OCI transport |
| `runner`, `compiler` | Previous task runner settings and legacy checklist generation |
| `mutation`, `cache`, `discovery` | Removed portal mutation planner, cached report engine and tool discovery |
| `assessment`, `journal` | Old per-criterion revision and finding IDs, calibration software and research-log layout. Qualifications, citations and fresh closure evidence remain. |
| `obsolete` | Waiver for a dependency path no longer in the build |

Revisit these decisions if a retired surface returns. Unknown measurements stay in the current report. A retired item earns no credit.
