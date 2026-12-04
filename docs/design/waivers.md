# Waivers: An Accepted Failure Cites a Decision

*Status: built for repo portals, 2026-11-21 (D01M7Y5VWNAWB8K1DNMY31KQPQ0); every waiver ends,
2026-12-03 (D01M8Z2FXGPT86NTKBEAVKGYMW1). About the box: a waiver is manifest data, and it does
not hide a finding from the report. Related:
[github-actions-standards.md](./github-actions-standards.md),
[ratchets.md](./ratchets.md),
[repo-value.md](./repo-value.md).*

---

## 1. Conclusion

**A failure that we accept stays visible, and it names the decision that accepted it.**

| Field | What it is |
|---|---|
| `entity` | The entity id, for example `workflow:.github/workflows/release.yml` |
| `scorecard` | A scorecard in the manifest |
| `rule` | A rule on that scorecard |
| `decision` | A decision id, whose file `../docs/decisions/<id>.md` is checked from the portal root, or the portal-relative path of the organization's own record ending in `.md` (D01M90YXPQ6PSWJBAHWRSE9ZFPJ) |
| `reason` | Why this entity's rule is accepted |
| `expires` | Required: the last day (`YYYY-MM-DD`) it applies |
| `until` | Optional: `{file, sha256}` pins; a change to any pinned file ends it |
| `category` | `waiver` (default, the risk is accepted) or `mitigated` (other controls cover it) |
| `mitigations` | For `mitigated` only: the `scorecard/rule` controls it relies on |

The outcome is `waived`. Evidence is still recorded, so the finding is on the report. The level treats `waived` as a pass. The baseline lists the waived rule names. Deleting the waiver while the rule still fails is a regression.

**A waiver ends.** After its `expires` day, or once a file it pins no longer has its SHA-256, it
waives nothing: the rule fails again, the ratchet blocks, and every command prints a `WARN waiver
… no longer applies` line naming the waiver and why. The record stays in the manifest until
someone decides again, as with Azure Policy exemptions and cargo-deny's expired ignores. The
meta-scoring package's `meta-waiver` card scores each waiver: it holds, it still covers a failure,
it runs at most `waiverMaxDays` from its decision, and a mitigated one's controls pass
([root-findings.md §4](./root-findings.md#4-waivers-that-end)).

Closing the gap is a new decision, then deleting the waiver. The validator does not invent that decision. It only refuses a waiver whose decision file, scorecard or rule is missing.

When a team disputes the requirement itself, use the [standard rebellion playbook](standard-rebellion.md). A team can raise that objection even when every entity currently passes.

## 2. What this repository waives

Nothing. The three `release.yml` waivers (D01M7Y5VWNAWB8K1DNMY31KQPQ0) were deleted when the dist
install was pinned and the matrix values moved to `env:`, so zizmor reports no finding there
(D01M8Z2FXGPT86NTKBEAVKGYMW1). The `meta-rubric/judgement-only` waiver on `sdlc-stage-quality`
reached its exit, stage records declaring their references, in the same change.

## 3. What a waiver is not

A waiver is not a zizmor ignore, and it is not a way to make `--update` accept a new failure without a decision. The decision file has to exist before the waiver validates.

## Sources

- [D98](../decisions/D01M7XJYYDS0000000000000000.md) — `release.yml` is generated; `dist plan` fails if the bytes differ.
- [D01M7Y5VWNAWB8K1DNMY31KQPQ0](../decisions/D01M7Y5VWNAWB8K1DNMY31KQPQ0.md) — this design.
- [D01M8Z2FXGPT86NTKBEAVKGYMW1](../decisions/D01M8Z2FXGPT86NTKBEAVKGYMW1.md) — waivers end; the `release.yml` waivers are deleted.
- [D01M90YXPQ6PSWJBAHWRSE9ZFPJ](../decisions/D01M90YXPQ6PSWJBAHWRSE9ZFPJ.md) — a waiver can cite the organization's own decision record by path.
