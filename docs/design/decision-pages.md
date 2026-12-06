# Decision pages: a person's judgement, one item at a time, on a phone

*Status: idea, recorded 2026-12-06 from one use. Nothing here is decided. This document is about the
box ([seikika-and-tools.md](./seikika-and-tools.md)): how Seikika puts a decision in front of a
person and remembers the answer. The first page was built for the maintainer SDLC, in
[checklist triage round 2](../../experiments/checklist-triage/real/README.md) (addendum 3). The
pattern is meant for all four SDLC layers ([sdlc.md](../sdlc.md)).*

---

## 1. Conclusion

**When an agent needs a person's judgement, give them one item per screen with the evidence on it,
a thumb decision, and the second opinions only after they answer.** The first such page replaced
"edit `labels.yaml` by hand" for 23 owner labels. The owner reported that it was a win: it helped
them learn the problem space quickly, and they asked to keep it as the model for other places
where a person decides in the loop. That is one owner and one use, so this records a pattern to
reuse, not a measured result.

## 2. What the first page did

[label-page/](../../experiments/checklist-triage/real/label-page/build.py) builds it from the
experiment's files. It was published as a private claude.ai artifact whose page store only the
owner can read or write.

| Part | What it did |
|---|---|
| One item per card | Skill, criterion, the criterion's question, guidance and examples, verbatim from the assessors' brief |
| Evidence on the card | The skill's `SKILL.md` and evals, and every sibling skill's description, opened by default where the criterion reads them |
| Thumb decision | Swipe right for pass and left for fail; buttons for fail, unsure, skip and pass; undo before saving |
| Blind, then reveal | Two adjudicators' labels and one-line reasons appear only after the answer is saved, and the answer then locks |
| Skip is a real answer | A pre-registered rule says what a skip does: the adjudicators' label where they agree, else the item is left out |
| No file editing | Each answer is saved to the page's store, where the agent reads it; a Copy-as-YAML fallback covers a store that can't be reached |
| Summary | The owner's answers beside each adjudicator's, and how often each matched |

What the store shows of the first session: the owner answered three items (one pass, two unsure),
then skipped three in fifteen seconds, leaving them to the adjudicators. Skip let the owner spend
their attention where it was needed, which is the point of [inspection-programs.md](./inspection-programs.md).

The page also showed that the question itself was wrong. Seeing the evidence and then the
adjudicators' split, the owner concluded that the criteria asked them to predict what running the
skill would show, which a run settles better than any reader
([D01M960H1N0PSBTJ428TSZG1PFF](../decisions/D01M960H1N0PSBTJ428TSZG1PFF.md)). Unsure answers that
cluster on one criterion are worth reading that way: as a fault in the question, not in the person.

## 3. Why it worked, as rules to keep

1. **The person sees what the agent saw.** The card carries the same files and wording the
   assessors read, so the answer is about the same question. A label without the evidence is a
   vote on a summary.
2. **Second opinions after, never before.** Showing them first anchors the answer and loses the
   independent label. Showing them after is how the person learns where agents differ, and that
   learning is what the owner valued.
3. **Unsure and skip are first-class.** Each has a rule that says what it does, written before
   anyone answers. Without that, a person forced to choose adds noise.
4. **The decision's effect is set in advance.** Which label wins, and when a person can be
   replaced, is pre-registered (round 2, addendum 3), so the page can't be tuned to an outcome.
5. **Answers go where the agent reads them.** No file to edit, no copy and paste, on the device the
   person has at hand.
6. **Small and fast.** One decision per screen, 48-pixel targets, readable in both themes.

## 4. Where it could apply

| Layer | Decisions a page like this could take |
|---|---|
| Maintainer | Calibration labels; adjudicating disagreements between assessors; DX Benchmark adjudication; disputed assessment findings |
| Package author | Accepting a fixture's expected verdict; reviewing a rule's pass and fail examples |
| Operator | Action approvals ([D57](../decisions/D01M7VDD2WM0000000000000000.md), human-only in v1); waivers and their end conditions; triaging findings; re-checking a stale assessment |
| User | An owner confirming or refuting a finding on their entity, which is how the user SDLC shows where a rule fails in practice |

## 5. Open questions

- **Where it runs.** The first page was a claude.ai artifact. Inside Seikika it would be a page of
  the minimal UI ([minimal-ui.md](./minimal-ui.md)) over a queue of decisions, so it works in one
  image without the harness (charter goal 1). Approvals already have an API (D57). Whether other
  decisions share it is open.
- **What a decision records.** A label from a person could be an assessment by a human assessor,
  with the evidence it was shown and the opinions revealed after it. That would let `assess
  calibrate` score agents against people without a second format.
- **When a person isn't needed.** Round 2's addendum 3 sets one bar for letting two adjudicators
  stand in for the owner. Whether a bar like that generalises to approvals and waivers is untested.

## Sources

- The owner's report in the session that built the page, 2026-12-06.
- [experiments/checklist-triage/real/README.md](../../experiments/checklist-triage/real/README.md),
  addendum 3; [label-page/build.py](../../experiments/checklist-triage/real/label-page/build.py).
- [minimal-ui.md](./minimal-ui.md) and D57 for approvals.
