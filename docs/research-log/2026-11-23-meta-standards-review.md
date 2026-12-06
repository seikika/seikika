---
date: 2026-11-23
commit: 0cdff7be46
---

# Meta-standards review

**Context:** D01M831P5QWJQ4A2FT85N5MXJQF

`portal/results.json`: `meta-rule` 173 of 210 rules at gold. `seikika assess check portal`: 4 of 205 rules and 1 of 43 scorecards reviewed. Of 19 meta-gold rules and scorecards ever reviewed, 0 passed. A fresh agent reviewed a random sample (seed 20261123: 12 meta-gold rules, one per scorecard, and `meta-rule`, `meta-scorecard`, `review-crate` and `sdlc-stage`), adversarially: each `hard-to-game` pass needed a failed gaming attempt first. All 16 failed, 33 of 64 criteria (253k tokens, 96 tool calls, 1,208 s). Checked here in code or data: blank `guidance` passes (`model.rs`); `fixtureLevels` counts `none` and `skipped` (`meta.rs`); `nothing-missing` reads only `status`; one of three assessment reviews was self-review (`cursor-grok` on `crate-design/crate:seikika-expr`); `tested` pairs cards loosely, though no current rule is affected (a Python re-implementation of both pairings gives 171 of 193 tested either way). A candidate rule, "the fix names a place" (a regex for paths, backticks or commands), would fail 98 of 193 rules, many of them correctly pointing at "the evidence", so it was not added. Literature from search results and abstracts (labelled in the doc's Sources)
