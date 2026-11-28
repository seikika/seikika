# Can an agent use the writing standard before opening a PR?

PR #193 added public guidance for adopters, standard authors and operators. Its pages passed their structural checks, but the PR did not record the command, version, result and limits for the new example. The experiment asks whether a writer can get both kinds of feedback during editing. [Research](RESEARCH.md) · [Decision](../../docs/decisions/D01M8HR6WJPKBYJPZDXC25AMW2N.md) · [Protocol](STUDY.md)

## Repeat the historical replay

Use a Linux checkout with the two Git revisions in the table below, Python 3.12, the repository's Python workbench dependencies, a cached itoa crate and a debug workspace build. The hearing simulation needs both the CLI and workspace connector. Run from the checkout root.

```sh
cargo build --locked
python3 experiments/writing-skills/replay.py --output /tmp/writing-replay.json
```

The script exports the historical tree into a temporary directory and applies the actual docs patch. It compiles the skill against the sources in that tree. It reads the commands from the published page and supplies real case and event IDs to the existing role-separated hearing fixture. It exits unsuccessfully on any failed oracle and removes the temporary checkout. [Hearing workbench and setup](../rebellion-ab/README.md) · [Recorded commands, results and elapsed times](replay-result.json)

| Check | Observed result |
|---|---|
| Four edited pages on the parent, `43b322dd` | All 24 rule outcomes passed before editing. A green score alone cannot establish that the workflow is documented. |
| Uncommitted patch from `df5c989d`, plus two linked philosophy pages | All 36 rule outcomes passed and all six levels matched the historical gold baseline. Manual review remained open. |
| Add a link to a nonexistent route, then restore the page | Exit 1 included the missing target, rule and fix. The repaired page passed. |
| Change a rule expression while keeping its prose | The installed skill failed its drift check. An unknown entity separately returned exit 2. |
| Run the published operator example | The steward corrected the case. The adopter verified the successor. Both role audits passed and the original decision remained in history. |

Three complete runs took 32.53, 26.14 and 22.72 seconds on the local Linux build. In the last run, a successful scoped draft check took 1.19 seconds at the median across ten calls. The timer includes starting the CLI and collecting the site-page cohort.

## Fresh writers

Two fresh agents received the same four-page writing assignment without a hint to use a skill or capture evidence. Both started from exports of `43b322dd` initialized as local Git repositories, with the same source-built CLI and local tool environment. The comparison retained the historical contributor instructions and writing guide. The intervention added the repository discovery cue, generated skill, recipe and scoped portal. Its installed skill was generated with the revised rule guidance. A PATH wrapper recorded direct CLI calls. Child programs invoking a binary by absolute path bypass the wrapper. Concurrent comparison-arm commands interleaved some timestamps, so the logs support invocation evidence, not per-command latency. The commits identified in the handoffs are local fixture commits.

| Outcome | Existing guide | Compiled skill and discovery cue |
|---|---|---|
| Found a way to check the four pages | Used the repository report with connector exclusions. | Invoked the scoped skill check for all four pages and repeated it during editing. |
| Supplied command, version, result and limits | Yes. | Yes. |
| Exercised the changed example | Exercised the case transitions and the Cargo control separately. Reported an enclosing workspace issue in the end-to-end rehearsal. | Exercised the transitions and reported both hearing audits passing. |
| Built or visually inspected the rendered site inside the writer fixture | Build blocked on dependency availability. | Same limitation. |

Both writers delivered evidence that was missing from the historical PR. The new capability gave one writer a direct route to a page result. One writer per condition cannot establish a gain in writing quality, success rate or typical time saved. The trial changed the discovery cue and the skill together. It cannot attribute discovery to either alone. The harness did not collect model token usage. A separately provisioned checkout built all 86 site pages. At 375 pixels, Chromium found no horizontal overflow on the writing guide or operator guide, reached main-content links by keyboard and activated a copy button on each.

Review the actual drafts, direct invocations and first-person receipts in the [comparison artifacts](pilot/guide-handoff.md) and [compiled-skill artifacts](pilot/compiled-handoff.md). The corresponding patches and command logs are alongside them.
