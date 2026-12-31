---
date: 2026-12-31
---

# Reserved kinds are documented from one source

The facts that readers need about a reserved kind, beside its description, are now in the `docs` of its
entry in `crates/seikika-model/reserved/kinds.yaml`. Checked by hand at c061b08c plus this change:

| Check | Result |
|---|---|
| `seikika validate .` on the example in `reference/reserved-kinds.mdx`, in an empty directory | 0 errors |
| The same for a portal that declares `Scorecard` with fields | `reserved.redeclared` |
| The same for a portal that maps a connector to `Scorecard` | `reserved.bound` |
| `docs` in a loaded manifest | Absent, so the policy digest does not see it. The digest of the kinds as 0.19 had them is unchanged (`tests/reserved.rs`) |
| The page in the Next docs, 1280 and 390 pixels wide, in Chromium | No sideways scrolling. Fields open under each kind |
| A report of a portal with no groups, `#catalog/Group` | Before: "No kind is named “Group”", although the sidebar links there. Now: the kind's page, with where its entities come from |
| An upgrade on Postgres 16 with OpenFGA, where `SEIKIKA_POLICY_CHANGES=approved` makes every policy change wait: `examples/reference-portal` served by the published 0.20.0, and by main at c061b08c, then by this change | Ready both times, with no approval asked for |
| Control: the same portal with one kind's description edited | Not ready. The log says that it waits for an approval |

Nine descriptions were reworded, because they only made sense in the order of the file ("a rule of one of
those scorecards"). Not tested: a person reading the page, and the page in the Stable docs, which
leave it out until a release has `seikika describe reserved-kinds`.
