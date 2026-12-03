# Standards Graphs: Judgement at the Root, Checks at the Leaves

*Status: built, 2026-12-03 (D01M8Y571ZWW2ETYM027VJ8N5AX). About the box
([seikika-and-tools.md](./seikika-and-tools.md), D01M7ZRAJT47W11X5X3FEJ6QTX8): how the box decides
where to spend agent judgement on the standards it carries. Layers: **operator** (the root
assessment is the operator's question) and **package author** (the meta-scoring package ships it).
Builds on [meta-standards.md](./meta-standards.md) (D01M8XJEK8YFTC5R51AKQA6P33X) and
[scorecards-for-scorecards.md](./scorecards-for-scorecards.md) (D79, D80).*

---

## 1. Conclusion

**A portal's standards are a graph, and where a judgement sits in it decides what the judgement
costs.** The portal is the root. Tracks, campaigns, scorecards, kinds, connectors and rubrics hang
under it, and rules, fields and assessments are the leaves (§2). An agent's verdict on a parent can
name the child to fix, and the parent's hash changes whenever a child's does. So one assessment
high in the graph replaces one per child, and a child's edit stales one assessment rather than
many.

The rule this repository now follows:

1. **Push judgement toward the root.** Judge a node only where no parent's single assessment could
   ask the same question about it and still name it in a finding. `meta-portal`'s
   `judges-each-chain-once` rejects a rubric whose kind's to-one parent is also judged.
   `rule-quality` was folded into `scorecard-quality` for this reason: 1,148 + 244 verdicts became
   366.
2. **Push determinism toward the leaves.** A leaf's form is decided by a rule, which costs nothing
   and always agrees with itself. `meta-rubric`'s `judgement-only` rejects a rubric criterion that
   a rule or tool could decide. The candidates are found deterministically from the question text
   (§4).
3. **Ask the root question once, over a rollup.** "Does this portal have good meta-standards?" is
   a rubric, `portal-quality`, on one `Portal` entity per described portal. `seikika describe
   portal` builds that entity from the child records it already emits, and from the committed
   results of every meta card. Its hash covers only the graph's shape, so writing the assessment,
   or any assessment under it, never makes the root due again (§5).

The operator's root assessment is one command: `seikika assess brief portal:<name>` (§5.3).

## 2. The graph

| Node | Parent (edge) | Judged by | Decided by |
|---|---|---|---|
| Portal | — | `portal-quality` | `meta-portal` |
| Track | Portal | — (root question `serves-the-goals`) | `meta-track` |
| Campaign | Track (`track`) | — (root question `honest-exceptions`) | `meta-campaign`, `health-campaign` |
| Scorecard | Track (`track`) | `scorecard-quality` | `meta-scorecard` |
| Rule | Scorecard (`ruleOf`) | — (as part of its scorecard) | `meta-rule` |
| Kind | Portal | — | `meta-kind` |
| Field | Kind (`fieldOf`) | — | `meta-field` |
| Connector | Portal | — | `meta-connector` |
| Rubric | Kind (`kind`) | `rubric-quality` (itself included) | `meta-rubric` |
| Assessment | Rubric, and the node it judges | — (its rubric is judged) | `meta-assessment` |

Each judged node sits as high as it can while its findings still name a part. A
`scorecard-quality` verdict names the failing rule. A `rubric-quality` verdict names the failing
criterion, and through it every assessment the criterion shapes. The root names a goal, a track, a
rubric, a waiver or a campaign.

**Hashes follow edges.** A scorecard's hash covers its rules' definitions, and a rubric's covers
its criteria. The root's covers what its questions read and judging can't change: kinds and their
relations, which kind each scorecard and rubric is on, criteria names, tracks' goal links,
campaigns' dates and status, and the waivers (§5.1). Rule text, fixtures, scores and assessments
are left out, so judging never makes the root due.

**Cost is counted, not guessed.** Each rubric reports `refreshVerdicts`: its committed assessments
times its criteria. The root sums them. `meta-rubric` holds each rubric to `verdictBudget` (400)
and `meta-portal` holds the portal to `portalVerdictBudget` (1,000). Before the rescope, this
portal was at about 1,700; it is now about 700.

## 3. Why the root, and not the leaves

| Approach | Verdicts per full refresh in this repo | A one-line rule edit stales |
|---|---|---|
| Judge every rule (`rule-quality`, before) | 1,148 | 1 rule assessment, and its scorecard's |
| Judge each scorecard, naming rules (`scorecard-quality`, now) | 366 | 1 scorecard assessment |
| Judge the portal (`portal-quality`) | 5 | nothing (what the root reads is unchanged) |

The root isn't a substitute for the middle. Four questions about the whole graph can't say whether
a given scorecard's rules measure their intent; they can only say whether the judgement is placed
and paid for well. The graph still needs one judged layer per concern, at the highest node where
that concern's findings stay specific. The root sits above them and judges their placement.

## 4. Finding what a rule could decide

**A criterion is a candidate for a rule when its question asks for something a check decides, and
nothing a check can't.** `crates/seikika-cli/src/determinism.rs` scans each criterion's question
and reports one signal per criterion:

| Signal | Example question | Why a check decides it |
|---|---|---|
| `presence` | "Is there a CODEOWNERS file?" | A field or file exists or doesn't. |
| `count` | "Does it hold at most seven rules per level?" | A number compared to a limit. |
| `pattern` | "Is the name formatted as kebab-case?" | A regex. |
| `tool` | "Do the workflows pass zizmor?" | The tool's SARIF or JUnit says. |
| `field` | "Is its fixText under eighty words?" | The subject kind already has the field. |

A judgement word in the same question (intent, meaning, adequate, enough, worth, would, could,
agree, rather than, risk, purpose, reader) demotes the signal to a hint, except for `field`. The
check settles part of the question, and the rest still needs a reader. Hints are reported in
`determinismHints` and never fail anything. Candidates go in `deterministicCandidates` and fail
`meta-rubric/judgement-only` at silver. A wrong candidate is waived with a decision, as
`sdlc-stage-quality/beyond-one-reference` is: its count can become a rule once stages record their
references.

**This follows two tools' split between finding and judging.** GitHub Agentic Workflows' `gh aw
audit` flags agentic steps that a script could do instead (`overkill_for_agentic`,
`partially_reducible`), with evidence and a recommendation. It is rule-based, not a model. SlopSift
keeps candidate generation deterministic and lets a model grade only the candidates. Here the
candidates are generated by regex, and the residue is judged by `rubric-quality`'s
`needs-judgement` criterion.

**Can a rubric pass its own determinism check? Yes, and this is the fixed point.** The test
`self_score::the_rubric_for_rubrics_asks_only_for_judgement` runs the grader on `rubric-quality`,
`scorecard-quality` and `portal-quality`, and none has a candidate. `rubric-quality`'s
`needs-judgement` verdict on itself covers what regex can't see, such as a criterion a sibling
rule already decides. The deterministic half can't certify the judged half; it only clears the
cheap cases first. So the grader stays a candidate generator, never a verdict. A small decision
model (Jev's "System One" pattern) could later grade candidates, with routing gated on confidence,
before an agent is asked. That would need a labelled set, and the 8 rubrics here are too few.

## 5. The root assessment

### 5.1 What `describe portal` emits

After its other records, `seikika describe portal` emits one `portal` record per described portal
(`crates/seikika-cli/src/standards_graph.rs`). The meta-scoring package maps it to the `Portal`
kind:

| Field | From | In the hash |
|---|---|---|
| `nodes` | count of child records per family | no |
| `unscoredFamilies` | families with nodes and no scorecard on the kind they map into | which kind each scorecard is on |
| `judgedFamilies`, `judgedParents` | rubrics' kinds and those kinds' to-one parents | kinds and relations |
| `rubrics` | each rubric's assessments, how many have findings, and its refresh cost | rubric, kind and criterion names |
| `nestedRubrics` | rubrics whose kind's to-one parent is judged too | via relations |
| `tracks` | each track's scorecards, campaigns and goal documents | goal links |
| `campaigns` | each campaign's status, track, dates and, from `--results`, shortfall | status, track and dates |
| `waivers` | entity, rule, reason and decision | entity, rule and decision |
| `refreshVerdicts`, `deterministicCandidates` | the rubric records | no |
| `metaLevels`, `atNone` | the committed results (`--results`) | no |
| `hash` | what the root's questions read that judging can't change | — |

The hash covers what the root's questions read that judging can't change. Rule text, fixtures,
scores and assessments are left out. A new waiver, a re-dated campaign or a new goal link makes the
root due; a new assessment, a rule rename or a fixture never does. This is a trade-off: facts that
judging changes (rubric findings, campaign shortfalls, meta-card levels) can drift while the root
assessment reads fresh. Hashing them would make every assessment re-stale the root, so the root is
refreshed at release instead.

The rollup reads its children's committed results, never its own. Cards on the `Portal` kind are
left out of `metaLevels`. This keeps the record and the ratchet from feeding each other.

### 5.2 The cards

- **`meta-portal`** (ratcheted) decides the structure:
  - bronze: the portal scores its scorecards and rules;
  - silver: it scores every family, and judges each chain once;
  - gold: re-judging it fits the budget.
- **`review-portal`** (advisory) reads the `portal-quality` assessment, in the same way as
  `review-rubric` and `review-scorecard`.
- **`portal-quality`** asks five questions that the rollup leaves open:
  - `serves-the-goals`: whether the scorecards measure the stated goals;
  - `judges-what-needs-it`: whether every concern that needs judgement is judged somewhere in its
    chain;
  - `judges-at-the-root`: whether each rubric sits as high as it can;
  - `worth-its-cost`: whether the costly rubrics' findings are acted on;
  - `honest-exceptions`: whether waivers and campaigns say how they end.

  Its description tells the assessor not to open rules, fields or assessments one by one, and to
  open a child only to cite a finding. This is the same deference clause Open Code Review's rule
  files use toward deterministic tools.

### 5.3 The experiment

Two rounds, each with fresh, independent assessors who did not see the earlier verdicts. All four
runs used the CLI brief as their main source.

| Run | Brief | Read beyond the brief | Tool calls | Tokens | Verdicts |
|---|---|---|---|---|---|
| Root, round 1 (4 criteria) | 7.4 KB | about 40k characters: rebuilt tracks, waivers and campaigns by hand | 14 | about 103k | 3 fail, 1 unsure |
| `rubric-quality` on `portal-quality`, round 1 | rubric brief | 9 files | 14 | about 118k | 3 fail |
| Root, round 2 (5 criteria, richer brief) | 15.2 KB | about 26k characters, 12k of it the charter | 16 | about 102k | 4 fail, 1 pass |
| `rubric-quality` on `portal-quality`, round 2 | rubric brief | 5 files | 16 | about 128k | 3 fail |

**The root's findings reproduced.** Both root rounds independently failed the same three things:
- the charter's "give affected teams a voice" goal has no scorecard;
- `sdlc-stage-quality` judges 27 stages under 4 layers, where one assessment per layer would name
  the failing stage;
- the three `release.yml` waivers cite a decision that names no end condition.

Round 2 added a judged concern with no rubric: whether a skill helps an agent. It moved
`worth-its-cost` from unsure to pass, because the brief now lists each rubric's findings. Those
are five findings for the price of one assessment, each pointing at a node an operator can change.

**The richer brief cut what the assessor had to rebuild,** not total tokens. Most of each run's
cost is reading the brief, the rubric and one or two documents, so the root costs about as much as
one leaf-level assessment and replaces none of the middle layer.

**The rubric-for-rubrics loop converged in one revision and then stopped by rule.** Round 1 failed
`portal-quality` on `answerable`, `covers-the-risks` and `stable-subject`. Those findings, together
with the root assessor's list of what it had to look up, drove one revision:
- the hash now covers waivers, campaign dates and goal links;
- the brief carries tracks, rubric findings, judged kinds' parents, waivers and campaigns;
- one criterion was added, and the lines in the others were drawn.

Round 2 still fails `needs-judgement`, `answerable` and `stable-subject`, on narrower grounds:
- campaign checks that a rule could make;
- owners and scorecard rationales that the brief doesn't carry;
- waiver reasons left out of the hash.

Those are recorded in its assessment and listed in §7, not chased in this change. Each round of a
rubric review costs about 120k tokens, and the second round's findings are cheaper to fix in the
next edit of the rubric than to re-judge now.

## 6. What we took from Open Code Review

Open Code Review (OCR) is a set of review rules selected per path. Several of its ideas carry over
to standards graphs:

| OCR | Seikika analogue | Status |
|---|---|---|
| Ordered, first-match `path_rule_map` | A rubric's `scopeField` and a card's `appliesTo` | exists |
| Rules state what deterministic tools already cover, and defer to them | `portal-quality`'s description defers to the meta cards; `needs-judgement` | built |
| A pure selection function with named exclusion reasons | `assess check --queue` names why each entity is due (subject or rubric changed, missing, failed, unsure) | exists |
| Batch files that share identical rule text into one review | `assess check --queue --with-briefs` briefs several subjects in one derivation; the rubric's text is still repeated per brief | partly (§7) |
| `rule_config_sha256` pins a review to its rules | `rubricHash` and `requireRubricHash` | exists |
| Layered rule sets (replace or merge) | Packages' fragments and parameters | exists |

## 7. Not done

The root assessment's own findings, and the root rubric's, have designs in
[root-findings.md](./root-findings.md).

- **Rubric text paid once per batch.** `assess check --queue --with-briefs` already briefs several
  subjects in one derivation, but each brief repeats the rubric's criteria, guidance and examples.
  Sharing them once per batch, as OCR does for files with the same rule, is the next efficiency to
  build. Each subject would still get its own assessment file.
- **Order of the queue.** Assessing roots first can make a child's assessment unnecessary, because
  the root may move or remove a rubric. Assessing leaves first gives the root better evidence.
  `assess check --queue` doesn't order by depth yet. The root needs only committed levels, so roots first
  is the cheaper default.
- **A learned grader.** See §4: the grader generates candidates. A model routed by confidence
  could grade them before an agent is asked, once there is a labelled set.
- **The root rubric's open findings** (its round-2 `rubric-quality` assessment):
  - turn the campaign half of `honest-exceptions` into `meta-portal` rules (open with 0 short, no
    end date);
  - hash waiver reasons;
  - add owners, children per parent, campaign contents and the rationales that defer to judgement
    to the brief.

  Each of these stales the root assessment, so do them together in the next rubric edit.
- **Leaf kinds outside the meta families.** `judges-each-chain-once` reads to-one relations, so it
  covers any portal's kinds. Whether a kind with no parent is "high" depends on its domain, so
  that stays a root question (`judges-at-the-root`).

## Sources

- GitHub Agentic Workflows, deterministic and agentic patterns:
  https://github.github.com/gh-aw/patterns/deterministic-ops/ (read through its repository's docs
  sources).
- GitHub Agentic Workflows, the audit's agentic-analysis rules (`overkill_for_agentic`,
  `partially_reducible`):
  https://github.com/github/gh-aw/blob/main/pkg/cli/audit_agentic_analysis.go
- SlopSift, deterministic rulepacks with confidence tiers: https://slopsift.dev/docs/
- TypeSafe, "Introducing System One models and Jev":
  https://typesafe.ai/blog/introducing-system-one-models-and-jev (secondary; the model isn't
  public).
- Open Code Review, rules and selection: https://github.com/alibaba/open-code-review
- promptfoo, deterministic assertions alongside `llm-rubric`: https://github.com/promptfoo/promptfoo
- Chen, Zaharia and Zou, "FrugalGPT", cascading cheap checks before expensive models:
  https://arxiv.org/abs/2305.05176 (from memory, not re-read for this document).
