---
id: D01M9BVQAFQE5Y28QEK0QM8VC4M
decided: 2026-12-08T22:49:28Z
---

# Preflight collects only what can change its answer

**`seikika skills preflight PATH` runs only the connectors that can establish or score the
subjects at that path.** It used to run every in-image connector, as `seikika report` does, before
looking up one file. On this repository that meant cargo tests, rustdoc, Rust and JS coverage and
the code-review delegate, taking about two minutes per file. Any failing connector also ended the
lookup with no answer, even when the connector could not affect it. The first measured call, on a
TypeScript module, failed after 205 s because the CI task-runner connector lacked PyYAML
([#573](https://github.com/seikika/seikika/issues/573)). Agents told to "use preflight when scope
is uncertain" skipped it.

Collection now runs in two rounds (`report::live_rounds`, `preflight/collect.rs`):

| Round | Connectors | Why they can matter |
|---|---|---|
| 1. Find the subjects | Connectors with path selectors (`builtin:workspace`, `builtin:maintainer`); runners that a kind with a `path` field may take that field from; for a YAML or JSON file, the runners that describe the portal's own definitions; and the identity sources of every kind those connectors map into | They are the only ways a subject is matched to a path, and a subject exists only once its identity source reports it |
| 2. Score them | Every connector that maps into the subjects' kinds, plus the kinds those scores read: entities related to a kind with computed fields, groups for CODEOWNERS authority, every constituent kind of a scorecard over `cards`, and every kind a campaign includes. Also each rule's `dataFrom` | A score reads its entity (with computed fields) and policy; nothing else in derive reaches it |

Every connector runs at most once, and `--skip` still applies. The JSON lists the connectors it
ran (`collectedConnectors`). A connector outside both rounds can neither delay nor break the
lookup, while a failure in one inside them still fails it. `--entity` and prospective paths keep
their behaviour: the first still collects everything, and the second collects nothing.

**Evidence.** On 32 files changed by the last 14 merged pull requests, the answers were identical
to a full collection's, and the median call fell from 113 s to 26 s: 60 minutes to 19 for the
sample. Files whose subjects are scored by coverage connectors still take about two minutes,
because those connectors can change their answer. For 13 of the 32 files the answer is empty. Five
of those empty answers are correct, and five are source files governed by their enclosing crate
or package, which preflight does not yet report. The method, table and limits are in
[the research log](../research-log/2026-12-08-preflight-collects-what-can-change-its-answer.md).

**Alternatives considered:**

| Alternative | Why not |
|---|---|
| Turn on `report --cache` for preflight | Helps only the second call on an unchanged checkout, and an unrelated broken connector still fails the lookup |
| Answer existing files from policy alone, like prospective paths | Fast, but loses observed subjects, selector facts and current evidence, which are the point of looking up a saved file |
| Let every preflight call skip a fixed list of slow connectors | Wrong for the files those connectors do score, such as a crate's coverage |

Guarded by `preflight-collects-what-can-change` in `.seikika/guards/preflight.yaml`. Amends the
preflight design in [standards-publishing.md](../design/standards-publishing.md).
