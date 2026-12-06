# Inspection programs: spending agent judgement the way plants spend expert time

*Status: proposal and research record, 2026-12-05, revised the same day after two independent
reviews (§8). Nothing here is decided. The first slice (§6.1) is built and was run: on
`skill-quality` briefs, checks added nothing, because a small model qualified on full verdicts. Two parts would amend decisions and need a decision
file before they are built: sampled re-judgement of individual assessments amends
[D01M8XJEK8YFTC5R51AKQA6P33X](../decisions/D01M8XJEK8YFTC5R51AKQA6P33X.md), which removed reviews
of assessments, and planning spot audits in the box amends
[D01M92BWVM0DGQ2WAM3F7CZGK53](../decisions/D01M92BWVM0DGQ2WAM3F7CZGK53.md), which left them to a
portal's own CI. [Q22](../questions.md) tracks both. Seikika still calls no model (D79,
[D01M7WHQA9G0000000000000000](../decisions/D01M7WHQA9G0000000000000000.md)). This document is about
the box ([seikika-and-tools.md](./seikika-and-tools.md)): what judgement to buy, at which level,
how often, and what to remember about it. Assessors and harnesses are tools and are adopted. It
serves the maintainer SDLC first, proven on Seikika for Seikika, and its record shapes are the ones
the operator SDLC would get. Appendices A and B are the research it rests on, kept as a reference.*

---

## 1. Conclusion

**Treat agent judgement as an inspection program, not a review queue, but build only the part the
evidence and the population size support today.** Put the policy that git can derive into the
existing assessment queue, put spend and admission in the runner-owned PR pilot that already meters
them, adopt harnesses for execution, and build no router or eval runner. Test the one claim
everything rests on, that cheap assessors can triage with checklists, with the calibration tooling
that already exists before building any new command.

Automated plants never spend expert time uniformly. They put sensors and interlocks everywhere, send
cheap trained eyes on frequent rounds with short checklists, sample the lower tiers' work from the
layer above, and reserve their scarcest experts for designing the inspection program, judging the
highest-consequence equipment, and finding causes when the program fails (Appendix A). Every
committed assessment in this repository that names a model names a frontier-class one, and every
subject gets the full rubric (§2.3).

| Plant practice | What it becomes here | Now or later | § |
|---|---|---|---|
| Sensors and interlocks first | Measured rules first; drift detected by hashing what a verdict cites before any model looks | Now | 3.1 |
| Certification levels (NDT Level I/II/III), per method | Assessor **levels** per rubric, earned in calibration; a level is a model and an effort | Test now, build after the benchmark | 3.2 |
| Rounds, layered audits, turnarounds, root cause | Five **work types** as next actions on the existing queue | Partly now | 3.3 |
| Effort follows consequence × likelihood | A **consequence class** per rubric; likelihood from change rate, yield and drift | Later | 3.4 |
| Operator checklists of yes/no observations | Criteria gain **checks** a cheap assessor answers from the brief | Now, on one rubric | 3.5 |
| Acceptance sampling and its switching rules | A fixed-count, pooled, sequential test of each level's **miss rate** | Later | 3.6 |
| Independent verification reserved for high consequence | **Independence** by consequence class | Later | 3.7 |
| Alarm rationalization and rate budgets | **Systemic findings** for criteria that fail most of a population; a findings budget per owner | Systemic findings now | 3.8 |
| Planners kit the job; backlog in crew-weeks | **Briefs as kits**; usage metered per run; budgets in the pilot's ledger | Metering now | 3.9 |
| PM optimization; poka-yoke | **Push-down** of stable checks to measured rules | Now, as review practice | 3.10 |
| Estimates from samples | Prediction-powered estimates for campaigns | Deferred | 3.11 |

**On cheaper models for cheaper assessments: yes, but as the second lever, not the first, and
narrower than "cheaper assessments".** The evidence supports a cheap model applying yes/no checks
that a strong model wrote, with escalation and an audited sample from above (§B.2). It does not
support a cheap model answering the same open questions a frontier model answers. The vendor's
measurements, all on coding tasks, show cheaper subagents saving about a third of the cost and
losing about four points of pass rate, and recommend tuning one model's effort, re-running failures
at higher effort, before adding a second model (§B.3). Judging has a weaker failure signal than a
failing test, since a confident wrong `pass` emits nothing, so even that first rung is less proven
for assessment than for coding. The cheapest models therefore get the narrowest work: gates and
checks. No cheap assessor signs or renews a verdict of record before the benchmark in §6 passes.

**Build, generic tool, or adopt (§5).**

| Option | Verdict | Why |
|---|---|---|
| Build into the assessment framework | **Yes, for what git can derive**: checks on criteria, levels in calibration, new next actions and a seeded sample on `assess check --queue`, systemic findings | They need subject hashes, rubric revisions, findings and calibration, which only the box has |
| Build into the PR pilot (runner-owned) | **Yes, for spend**: usage, per-level budgets, admission, condition reports | The pilot already meters usage and enforces admission in a runner-owned ledger; git can't hold spend for runs that aren't committed |
| Build a generic tool | **Not yet**, but keep the planner a pure function over records so it can be extracted | Its parts are small and partly exist elsewhere (§B.8); the program depends on the catalog's memory |
| Adopt and build nothing | **Adopt for execution**; nothing found provides the program | Harnesses, scheduled agent workflows, eval runners and sampled online evaluators each cover a piece (§5, §B.8) |

## 2. The problem in Seikika's own numbers

### 2.1 What exists

Most of the instruments are already built. What is missing is a policy for who looks at what, how
often, and when to look harder.

| Instrument | Where | Plant equivalent |
|---|---|---|
| Measured rules, the ratchet, guards | scorecards, `results.json`, `.seikika/guards/` | Sensors, interlocks, alarms |
| `assess brief` packets with facts and a subject hash | `crates/seikika-api/src/assess.rs` | The planner's job kit |
| A reason-coded work queue: `assess check --queue` with reasons (`subject-changed`, `rubric-changed`, `failing-criteria`, `unsure-criteria`, `self-review`, `independent-review-required`, …), next actions (`assess`, `repair`, `collect-evidence`, `independent-review`, `hand-off-review`), `--limit`, `--campaign`, `--reviewer` conflict checks and `--run-manifest` | `crates/seikika-cli/src/assess/queue.rs`, `crates/seikika-cli/src/assess.rs` | The planner's prioritized work-order list |
| Findings with ids, owners, `since` and closure rules | [assessment-trust.md §5](./assessment-trust.md) | Work orders from inspections |
| Calibration cases, AC1 agreement, fail recall, stability; assessor ids | [assessment-trust.md §6](./assessment-trust.md) | Inspector certification exams |
| Verdict and criteria budgets on rubrics (`meta-rubric` `within-budget`, `short`) | `packages/meta-scoring/fragments/catalog.yaml`, D01M8XJEK8YFTC5R51AKQA6P33X | A cap on the size of the inspection programme |
| Judging each rubric once instead of reviewing each assessment | [D01M8XJEK8YFTC5R51AKQA6P33X](../decisions/D01M8XJEK8YFTC5R51AKQA6P33X.md) | Auditing the procedure, not every inspection |
| Release preflight re-assessing stale entities in one batch | [D01M8VWHQNYQF2KWY07D1WS0X6V](../decisions/D01M8VWHQNYQF2KWY07D1WS0X6V.md) | A scheduled turnaround |
| PR plan, admission limits, cycle caps, an adjudication slot, a design-plateau stop, usage per run (`inputTokens`, `cachedInputTokens`, `outputTokens`, `turns`, `usageSource`) in a runner-owned ledger | [pr-assessments.md](./pr-assessments.md), `scripts/assessment-pr.py` | Work admission, permits and the labour ledger |
| Campaigns over scorecards | [campaigns.md](./campaigns.md) | The remediation programme after an audit |

### 2.2 What the audits asked for, and what was built since

[agentic-assessments-2026-11-26](../audits/agentic-assessments-2026-11-26.md) asked Seikika to decide
"what needs review, what evidence is sufficient, and when another run is worth paying for". Its
snapshot found 176 fresh, 565 stale and 8 missing rubric/subject pairs, 370 of the stale ones reviews
of assessments. The [improvement retrospective](../audits/assessment-improvement-2026-11-28.md) asked
for "an incremental, reason-coded freshness queue" and "a practical way to route reviews to
independent reviewers"; the queue above is that work, built in its later batches. Then
D01M8XJEK8YFTC5R51AKQA6P33X removed `assessment-quality` reviews entirely: 385 reviews sat on 414
assessments and a full refresh cost 1,540 verdicts, so the rubric is now judged once instead.

What none of this decides is **which level of assessor a queue item needs, which items are worth a
second look, and how far to trust each kind of assessor's past work**. That is the gap this proposal
addresses.

### 2.3 What the committed assessments show

Counted from `.seikika/assessments/` on 2026-12-05 (134 files, 596 verdicts) and recounted by a
reviewer:

| Fact | Value | Reading |
|---|---|---|
| Assessor class | Every assessment that names a model names a frontier-class one (123 files); 11 name no model and 2 give an empty one | Only the most expensive inspectors are on the floor |
| Verdict mix | 374 pass (63%), 192 fail (32%), 30 unsure (5%) | Most looks find nothing: the case for cheap first looks |
| Criteria that never failed | `testing-contract-quality` (33 of 33 pass), `skill-quality` (16 of 16), `rubric-quality` `fails-when-it-should` and `right-grain` (8 of 8 each); `scorecard-quality` `one-concern` failed only 3 of 60 | Low-yield points: candidates for checks, a cheaper level, or a measured rule (§3.10) |
| Criteria that fail most subjects | `scorecard-quality` `no-obvious-gap` 48 of 60; `rubric-quality` `answerable` and `stable-subject` 6 of 8 | A possible standing alarm. But 38 of the 48 `no-obvious-gap` fails come from one assessor id, so this is as consistent with one assessor's bias as with a flaw in the rubric; deciding which is adjudication work (§3.8) |
| `unsure` clusters | `scorecard-quality` `actionable` (6 of 60) and `levels-are-a-ladder` (5 of 60); `crate-design` `tests-match-risk` (4 of 20); `sdlc-stage-quality` `fast-feedback` and `reuses-artifacts` (4 of 27 each) | Where the brief may lack evidence: a kitting problem before a model problem (§3.9) |
| Population per rubric | scorecard 60, sdlc-stage 27, crate 20, testing-contract 11, rubric 8, skill 4, writing 2, portal 1, storybook 1 | Too small for per-rubric statistics (§3.6, §3.11) |
| Assessor identity | 11 distinct `(name, model, version, config)` tuples over 60 `scorecard-quality` files; names often per session; no file records `version`; model strings vary in spelling | Per-assessor trust can't accumulate until identity is normalized (§3.2) |

These are verdicts from frontier assessors, not gold labels. They describe where the effort went,
not whether it was right.

## 3. Design

### 3.1 Measured first, and drift detected by hashing before any model looks

This is already the rule (guards' `measured` before `judged`; a criterion is a question no check can
answer). A plant doesn't send a person to read a gauge a sensor could read (§A.9, §A.11).

Repository subjects don't wear out the way pumps do. When a subject goes wrong without being edited,
something it depends on changed: a file a verdict cites, a CLI flag a skill names, a pinned tool
version. That is computable. A **context hash** over the paths an assessment's reasons and quotes
cite, and the tool versions it names, would mark the assessment stale deterministically, the way a
subject hash does today. Only drift that no hash can see (a claim about the world outside the
checkout) needs a scheduled look by a model.

Most of this exists already. Verdicts quote their evidence, and `assess check` verifies each quote
verbatim in the checkout
([D01M92BWVDKYNJ0Z8V319RV4E96](../decisions/D01M92BWVDKYNJ0Z8V319RV4E96.md)). So a cited line
that changes already turns into a deterministic failure. A context hash would add only the changes
to a cited file that leave its quotes intact, and tool versions.

### 3.2 Levels are qualifications, not models

A **level** is what an assessor is certified to do for one rubric, earned the way calibration already
qualifies an assessor id. It is modelled on NDT certification (ISO 9712, ASNT SNT-TC-1A), which is
per method: a Level II in ultrasonics is not a Level II in radiography (§A.6).

| Level | Plant analogue | May do | Qualified by |
|---|---|---|---|
| **L0** | Sensors, interlocks | Measured rules | Rule fixtures (`seikika test`) |
| **L1** | Operator on rounds; NDT Level 1 | Answer a rubric's **checks** (§3.5) from the brief: normal, abnormal, can't tell. Never signs, renews or closes anything | Abnormal-recall and abstention on the calibration cases' checks |
| **L2** | Technician; NDT Level 2 | The verdict of record for routine subjects; act on L1 escalations | The existing bars (agreement, fail recall, stability) |
| **L3** | Reliability engineer; NDT Level 3 | Design the program, write checks and cases, adjudicate disagreements, judge high-consequence subjects, find causes | L2 bars plus adjudication cases |
| **Owner** | Responsible engineer | Accept risk (waivers, `needs_owner_decision`), label gold cases, approve consequence classes | Ownership in the catalog |

**A level is a model and an effort.** The vendor guidance (§B.3) is to tune one model's effort
before adding a second model, and prompt caches don't cross models. So the first rung of any ladder
is the same assessor at a lower effort, re-run at a higher one on a failure signal (`unsure`, a quote
that doesn't hold, an `abnormal` check). A cheaper model is a second rung that has to earn its place
in §6.

**Identity has to be fixed first.** Effort isn't recorded anywhere today, model names are spelled
two ways, and harness names are often per session (§2.3). Before levels mean anything: add
`assessor.effort`, normalize model ids, and treat the session name as a label, not part of the
assessor id. Trust is then pooled per (rubric, level), with the assessor id as a covariate, not
tracked per id.

**Qualification stays advisory**, as D01M92BWVM0DGQ2WAM3F7CZGK53 decided: the queue reports an
assessment of record from an assessor not qualified at the level its item needed. It doesn't refuse
it.

### 3.3 Five kinds of work, as next actions on the existing queue

The queue already chooses work by reason and next action. The proposal adds work types and a level
to each item rather than a new command.

| Work | Plant analogue (Appendix A) | Level | When | Output | Closes a finding? |
|---|---|---|---|---|---|
| **Patrol** | Operator rounds, CLIT | L1 | Subjects a change touched, run by the trusted runner, never in model-free CI | A condition report per check, kept in the runner's ledger; escalations become queue items | No, and never renews a verdict |
| **Routine assessment** | Technician work orders | L2 | An escalation, a due criterion, a stale fail, release preflight | An assessment of record (today's format) | Yes |
| **Second look** | Layered process audits | One level above the work | A seeded sample (§3.6) | **An ordinary assessment by another assessor**, which supersedes the first as today; agreement is computed by comparing the two | Yes, through the new assessment |
| **Deep audit** | Turnarounds, C/D checks | L3 | Release preflight, **in addition to** the `--require-fresh` gate, never instead of it | Systemic findings, campaigns | Yes |
| **Adjudication and cause** | CAP root-cause evaluation | L3, then owner | A disagreement, a fail→pass flip on a small diff, a recurring finding, a standing alarm | A rubric fix, a check, a calibration case, a guard, a measured rule, or a waiver | Through the change it makes |

A second look as an ordinary assessment keeps D01M92BWVJ8GY2QDM4CWQ0H5RMR's closure rules and adds no
record type: "a disagreement already arrives as a new assessment by another assessor". It still
amends D01M8XJEK8YFTC5R51AKQA6P33X, which stopped judging individual assessments on grounds of grain.
The argument for amending it is cost: that decision measured a universal review at 1,540 verdicts; a
second look on a sample of a few items per period costs a few percent of that, and it is the only
measurement of whether a level can be trusted. Without some second looks, §3.6 has no data.

**Program design is not scheduled work.** Setting consequence classes, writing checks and calibration
cases, reviewing yield and retiring checks is L3 and owner work. In plants the most expensive people
design the mixed system of people and machines and spend their time on it and on exceptions (§A.6,
§A.11, principle 4 in §A.13). The LLM-judge literature reaches the same split: a strong model writes
the checklist once and a cheap model applies it many times (§B.2). The real recurring cost of the
program is this authoring, and §6's cost bar counts it.

### 3.4 Consequence and likelihood (later)

Risk-based inspection and RCM set effort from consequence × likelihood (§A.4). A rubric would carry a
**consequence class**, which a subject's facts may raise (a reserved kind, a public page, a security
workflow), set by L3 work and approved by the owner.

| Consequence | Example subjects | Verdict of record | Independence (§3.7) |
|---|---|---|---|
| **Low** | Internal maintainer docs, experiment write-ups | L2 | Self |
| **Medium** | Skills, scorecards, crates | L2 | Peer |
| **High** | Reserved-kind decisions, public docs, release workflows | L3 | Independent |
| **Critical** | Authorization model, supply-chain gates | L3 plus owner decision | Independent and owner |

**Likelihood** is computed: path change frequency, a criterion's recent fail rate, whether the last
change was agent-authored, whether its context hash moved. It orders work; it never lowers the level a
consequence class requires. That is a design choice of this proposal, by analogy with the 2019 FMEA
handbook's severity-first Action Priority, which weights severity above occurrence and detection
(§A.4); the handbook doesn't call it a veto.

With nine rubrics, four classes are more structure than the data supports. Two (routine and high)
are enough until a rubric needs a third.

### 3.5 Checks: checklists a cheap assessor can answer

An operator on rounds answers yes/no observations ("is the seal weeping?"), not "is the pump healthy?".
Decomposing a rubric into binary items narrows the gap between small and large judges (CheckEval,
TICK; §B.2). RocketEval's headline correlation is for ranking models over a benchmark, not for
per-item verdicts, so it supports the method more than it supports a number. A criterion may carry
`checks`, written by L3 work:

```yaml
criteria:
  - name: steps-reach-outcome
    revision: 1
    question: Do the steps reach the outcome the description promises?
    checks:                       # L1: answer from the brief alone; abstain freely
      - id: commands-exist
        ask: Does every command and flag in the steps appear in the CLI help in the facts?
      - id: last-step-verifies
        ask: Does the last step run a command that checks the outcome?
```

| Property | Rule |
|---|---|
| Answers | `normal`, `abnormal` (with a quote), `cant-tell` (with what was missing) |
| Escalation | Any `abnormal` or `cant-tell` makes the criterion an L2 queue item for that subject |
| Authority | A condition report never passes, renews or closes anything. `assess refresh` stays a claim by someone who re-read the sources |
| Calibration | Each calibration case may expect check answers, so L1 is qualified on checks: abnormal-recall and abstention rate, scored by `assess calibrate` |
| Versioning | Checks are part of a criterion's meaning for L1 only; editing them requalifies L1 assessors |
| Push-down | A check a regular expression could answer is a measured rule waiting to be written |

L1 saves money only by sorting changed subjects into "nothing to see" and "look here". It can't settle
new work. Whether that sorting is cheap and accurate enough is the first thing to test (§6).

### 3.6 Earned trust: a sequential test of each level's miss rate (later)

Acceptance sampling under ANSI/ASQ Z1.4 and ISO 2859-1 moves a supplier between normal, tightened and
reduced inspection by recent lot results (§A.8). The **idea** carries over: trust is earned slowly,
lost fast, and a source that stays bad is cut off. The **counts** do not, and an earlier draft of
this section was wrong to copy them:

- A Z1.4 lot is rejected against an acceptance quality level using a multi-unit sample. Treating one
  disagreeing item as a rejected lot is an acceptance level of zero.
- The calibration bars already allow an L2 assessor to disagree with the expected verdict 10–20% of
  the time. At a 15% disagreement rate, two of five audits disagree in about 16% of windows, and ten
  agreements in a row happen in about 20%. A qualified assessor would oscillate and could be
  suspended.
- At a 10% sample, `skill-quality` (4 subjects) gets 0.4 second looks per period.

The proposal is instead:

| Part | Rule |
|---|---|
| What is measured | Each level's **miss rate**: second looks where the lower level passed or said normal and the higher level failed. False alarms (escalations L2 passes) are tracked separately, as nuisance alarms (§3.8) |
| Sample size | A **fixed number of second looks per period, pooled across rubrics** at the same level, not a percentage per rubric |
| Decision | A sequential test against a tolerated miss rate set from the calibration bars: an SPRT or an anytime-valid confidence sequence, which keep their error guarantees however often they are checked (2025–2026 work on auditing LLM judges this way is listed in §B.8). States: normal, more second looks, fewer second looks, suspended until requalified |
| Period | Defined by git, from one release tag to the next, never by the calendar |
| Order | Second looks ordered by commit topological order, then file path, so the state is the same in every checkout |

**Seeded samples, honestly described.** An item gets a second look when
`H(seed ‖ rubric ‖ subject ‖ subjectHash) / 2^64 < rate`. The seed should be something the author of
the assessment doesn't control when writing it, such as the commit id of the release that closes the
period. That makes the sample unpredictable to an honest author and recomputable by anyone. It is not
manipulation-resistant: whoever makes that commit can try many commit messages. Where that matters,
the owner or the runner supplies the seed. Because the seed exists only at period end, second looks
lag a period.

The sample draw must have known inclusion probabilities. Drawing second looks "from L1's `normal`
answers first" is fine only if each stratum's rate is recorded, so estimates can weight by it
(§3.11).

### 3.7 Independence where consequence needs it (later)

Nuclear human-performance practice reserves peer checks, independent verification and concurrent
verification for steps whose error would be severe or hard to detect (§A.7); aviation requires a
separately authorized inspector only for Required Inspection Items.

| Independence | Means | Required for |
|---|---|---|
| **Self** | The authoring agent's own assessment | Routine, low consequence |
| **Peer** | A different session, briefed from the packet only; the queue's `--reviewer` conflict check already enforces "not the original assessor" | Medium |
| **Independent** | A different model family from any recorded author of the subject's last change, no shared context | High |
| **Owner** | Independent, then a person's `needs_owner_decision` | Critical |

The nuclear split between **concurrent** and **independent** verification is about timing. An
irreversible act (a release tag, a published package, a merged decision) needs its check before the
act: the PR route's review obligation. A latent error that can still be caught (a wrong verdict in an
assessment file) can be checked after, by a second look. Most assessment work is latent and
recoverable, which is why sampling can be enough for it.

**Correlated errors limit what layers buy.** Human inspectors at different layers are more
independent than models that share training data. Two models from one family can share a blind spot,
and a second look by the same family can miss what the first missed. Plants check their inspectors
with measurement system analysis (attribute agreement analysis, Gage R&R) against known references
before trusting any sampling scheme. Seikika's calibration cases play that role, and their gold must
come from the owner, not only from another model. A panel of small judges from different families
with an arbiter on disagreement (PoLL, §B.1; double reading with arbitration, §A.7) is the cheap way
to buy independence, and is an arm in §6.

### 3.8 Findings are alarms: rationalize them

Alarm-management standards set a target rate an operator can answer and require each alarm to have a
cause, a response and a priority (§A.9).

- **Standing alarms (now).** When a criterion fails more than half of a population, the queue opens
  one **systemic finding** on the rubric, owned by its author, as an L3 adjudication item. It decides
  first whether the cause is the subjects, the rubric, or one assessor (as `no-obvious-gap` needs,
  §2.3), before 48 owners are asked to act.
- **Nuisance alarms (later).** A check whose escalations L2 mostly passes is rewritten or retired.
- **Floods (later).** A per-owner cap on new findings per period, with the rest deferred by priority
  and recorded.

Every finding keeps a disposition proportional to its significance, as in a nuclear corrective-action
program: fix and trend, apparent cause, root cause (§A.10).

### 3.9 Kits, metering and budgets

**Kitting.** Wrench time, the hands-on share of a technician's day, is typically 25–35%, and planning
exists to raise it (§A.11). The brief is the kit: the more evidence the deterministic packet carries,
the more of an expensive model's tokens go into judging rather than searching. `unsure` clusters
(§2.3) are first read as kitting failures.

**Metering first.** Add `assessor.usage` to assessments and calibration runs, reusing the pilot's
field names and source vocabulary (`inputTokens`, `cachedInputTokens`, `outputTokens`, `turns`;
`usageSource: adapter-reported | unknown`) and `assessor.effort`. Q21 asks the same for benchmarks.

**Budgets live in the runner, not in git.** Per-level budgets, admission and condition reports belong
in the PR pilot's runner-owned ledger, which already enforces per-PR and per-repository start limits
and records usage. Git records decisions, not every look. The plan the queue emits can carry an
estimated cost per item, and the runner decides what fits.

**Prices.** On one vendor's current list, the smallest model costs a fortieth of its mid-frontier
model and an eightieth of its largest per token, for prompts up to 100k tokens; above that the
smallest model's price rises fivefold, and agentic repository reads can reach that size. Batch
processing halves prices for work that can wait a day, but it applies to direct API calls, not to
harness sessions (§B.3). So a batch discount is available only to a runner that calls the API itself.
Compare levels on cost per completed item, not per token.

### 3.10 Push-down: every level tries to make itself unnecessary

RCM and PM optimization remove inspections that never find anything, and replace inspection with
design changes where a failure mode is understood (§A.4, §A.11). In each release's deep audit:

| Signal | Action |
|---|---|
| A criterion has found nothing in many periods (`testing-contract-quality`, `skill-quality` today) | Write checks for it and move its first look to L1, or make it a measured rule |
| A judged criterion's verdicts stop varying for the same facts | A measured rule (the guards' "candidate for a measured one") |
| A check is answered by string matching every time | A `counts` jig or a rule |
| L1 escalations are mostly passed by L2 | Rewrite or retire the check |
| A criterion keeps returning `unsure` | Fix the brief before buying a bigger model |

### 3.11 Estimates for campaigns (deferred)

Prediction-powered inference (PPI, Angelopoulos et al., 2023) combines many cheap labels with a few
audited ones into an unbiased estimate with a valid interval (§B.7):

```
θ̂ = mean over all N of f  −  mean over the n audited of (f − Y)
95% interval: θ̂ ± 1.96 · √( Var(f)/N + Var(f − Y)/n )
```

It is deferred, for four reasons a reviewer found:

- **It needs the cheap labels kept.** The mean over all N of `f` needs every L1 label, so they would
  have to persist, not only live in a runner's ledger.
- **L1 doesn't produce a criterion label.** Checks answer normal or abnormal; mapping that to a pass
  for the criterion is a different construct, with lower agreement.
- **The draw must be weighted.** A sample stratified toward `normal` answers needs inverse-probability
  weights (as Gligorić et al.'s stratified estimator does), not the unweighted formula above.
- **The populations are small.** With 120 cheap labels the interval is at least ±8 points even with
  perfect agreement, and asymptotic intervals aren't valid for a dozen audits. With 1–60 subjects per
  rubric, a census at L2 costs less than the machinery.

It is worth revisiting when a federated portal has thousands of subjects per rubric.

### 3.12 Failure modes the design must resist

| Plant failure mode (§A.12) | Agent version | Defence |
|---|---|---|
| Pencil-whipping | An L1 assessor answering `normal` without reading | Abnormal answers need quotes; calibration cases include planted abnormalities; L1 never renews a verdict |
| Normalization of deviance | Standing fails accepted as background | Systemic findings (§3.8); waivers expire |
| Alarm fatigue | Owners ignoring findings | Systemic findings first; later a findings cap and nuisance-check retirement |
| Audit theatre | Second looks that can't disagree | Miss rate measured against owner-labelled calibration gold, not only against another model |
| Shared blind spots | A second look by the same model family misses the same thing | Cross-family second looks where independence is required (§3.7) |
| Goodhart | Subjects written to the checklist | Checks phrased as reader outcomes; L3 judges the criterion, not the checks |
| The inspector is the author | The agent that wrote the change judges it | The queue's reviewer conflict check; independence by consequence |
| Hidden failure of a protective device (§A.5) | A vendor updates a model behind the same name | Canary re-runs of the calibration cases whenever usage telemetry shows a new model version |
| Intake outruns triage (§A.10) | Escalations exceed what L2 can answer | Escalations are queue items with priorities; the runner's budget defers the rest visibly |

### 3.13 The policy, in one place

An illustrative shape, not a schema. It would sit on a rubric beside `calibration`:

```yaml
rubrics:
  - name: skill-quality
    kind: Skill
    calibration:
      cases: calibration/skill-quality
      levels:                                # L2 keeps today's bars
        L1: {minAbnormalRecall: 0.95, maxAbstain: 0.3}
        L2: {minAgreement: 0.6, minFailRecall: 0.7, minStability: 0.85}
    inspection:                              # later, after §6
      record: L2                             # the level whose verdict is the verdict of record
      escalateOn: [abnormal, cant-tell, unsure, quote-failed]
      consequence: routine                   # routine | high; raised per subject by facts
      independence: peer
```

Spend is not in the manifest: budgets and admission are runner settings (§3.9). Nothing in it names a
model.

## 4. Where each part lives

| Part | Deterministic (rules, CI) | CLI, the box | Evidence (records) | Skills | Runner and harness |
|---|---|---|---|---|---|
| Measured rules; context hash | Yes | `report`, `assess check` | `results.json`; assessments | | |
| Checks and L1 qualification | Validated | `assess calibrate` scores check answers | Cases expect check answers; runs carry `usage`, `effort` | `patrol` (L1: answer checks, abstain, quote) | Runs calibration across models |
| Work types and levels on the queue | Computed: same inputs, same queue | `assess check --queue` (new next actions, `--sample`) | Queue JSON with reason, level, estimated cost | | Reads the queue, runs each item |
| Patrol | | `assess brief --checks` | Condition reports in the runner's ledger; escalations as queue items | `patrol` | Cheap model, trusted runner only |
| Routine assessment and second looks | | `assess brief`, `check` | Ordinary assessments with `usage`, `effort` | `assess-entity` | A different family where independence needs it |
| Systemic findings | Computed | `assess findings`, the queue | One finding per rubric criterion | `adjudicate` (L3) | |
| Spend, admission, budgets | | | Runner-owned ledger (`scripts/assessment-pr.py`) | | Native caps where the harness has them |
| Agent definitions per level | | | | | Harness-specific files (for example Claude Code subagents with `model` and `effort`), shipped beside the Agent Plugins package, since its 1.0.0 schema has no agents component |

## 5. Build, generic tool, or adopt

**Build into the box what git can derive, and only where an existing command can carry it.**
Checks on criteria, levels in calibration, `usage` and `effort` on records, new next actions and a
seeded `--sample` on `assess check --queue`, the context hash, and systemic findings. Each extends a
record or command that exists, and each depends on things only the box knows: subjects and owners,
subject and rubric hashes, criterion revisions, findings, calibration runs. The box stays small
(the sprawl budget, D45, and "keep the box small" in [seikika-and-tools.md](./seikika-and-tools.md)):
this adds fields and options, not a scheduler, a statistics engine or a new command.

**Build into the runner what is spend.** Budgets, admission, condition reports and actual usage are
per-run facts that git can't hold without churn. The PR pilot already has a runner-owned ledger with
admission and usage; it is the home for these.

**Don't build a generic tool yet, but keep the door open.** The reusable pieces are a sequential test,
a seeded hash draw and an estimator, and the pieces nearest to them already exist elsewhere: Langfuse's
evaluator rules filter, sample and choose a judge model, with deterministic sampling; Braintrust's
online scoring samples with spend limits; LangSmith's online evaluators carry a `sampling_rate`
(§B.4, §B.8). None runs a program over repository entities, and adopting one would add a server
against the sprawl budget. Keep the queue's planning a pure function over records (subject, hash,
level, verdict, second look) so it can be lifted into a tool if a second consumer outside Seikika
asks for it.

**Adopt everything that runs models.** They stay replaceable behind the queue's JSON contract,
charter goal 3.

| Adopted piece (§B) | Role | How |
|---|---|---|
| Harness agents with per-agent model and effort (Claude Code `model:`, `effort:`, `maxTurns`; Codex `exec`; OpenCode agents) | Run each level | Harness-specific agent definitions; the runner maps a level to qualified assessors |
| The multi-agent code-review pattern (cheap gate, mid-tier summary, frontier search, per-finding verification) | PR-time shape of patrol → assessment → verification | Inspiration for the pilot's delegate |
| Scheduled agentic workflows (GitHub Agentic Workflows with `stop-after`, timeouts, safe outputs; the Claude Code GitHub Action with `--max-turns`) | Release-time deep audits | The runner reads the queue, writes through safe outputs |
| `claude plugin eval` (free graders on every change, judge graders on a schedule, `--max-cost-usd`) | Skill evals in `plugins/` | As it is |
| Inspect AI (`cascade()` with `decided_by`, `multi_scorer()`, caching, epochs) | Running calibration cases across many assessors | Optional runner; never a dependency |
| Checklist judging (CheckEval, TICK) | The method behind checks | Method, not code |
| Selective evaluation with guarantees (Trust or Escalate); anytime-valid judge auditing | Escalation thresholds; the sequential test of §3.6 | Inspiration; it needs larger calibration sets than nine cases |
| SARIF, OpenTelemetry GenAI usage attributes, Agent Skills `metadata` | Export and telemetry | Findings export as SARIF; usage names follow the GenAI attributes. An in-toto predicate would need full digests, not the 12-character subject hash |
| Trained routers (RouteLLM), FrugalGPT, AutoMix, Mixture-of-Agents | — | Not adopted: request-level Python services trained on chat or QA, or (MoA) a design that adds cost |

**Forgoing the build entirely** would leave the queue unable to say which level an item needs or how
far any kind of assessor can be trusted, and every assessment on the most expensive tier.

## 6. Prove it before trusting it

### 6.1 First slice: test the core claim with what exists

Before any new command, test whether checks let a cheap assessor triage `skill-quality`, the only
rubric with calibration cases:

1. **Meter.** `assessor.usage` and `assessor.effort` on calibration runs, with the pilot's field
   names.
2. **Checks on `skill-quality`.** Add `checks` to its criteria and expected check answers to its nine
   cases; add cases until every check has an expected `abnormal` and an expected `normal`, with the
   owner labelling the fails. Extend `assess calibrate` to score L1 (abnormal-recall, abstention).
3. **Commit runs** at two efforts of one frontier model and at two cheaper models, with and without
   checks. The result is readable from git and costs a few dozen briefs.
4. **Systemic findings** for criteria failing more than half their population, which `no-obvious-gap`
   already justifies, beginning with the adjudication of whether its fails come from the rubric or one
   assessor.

If step 3 shows cheap assessors can't reach L1 bars with checks, stop: levels collapse into efforts
of one model and §3.3–3.7 aren't needed.

**Outcome (2026-12-05).** Steps 1–3 are built. `assess calibrate` scores check runs, and runs
record `assessor.effort` and `assessor.usage`. The run is
[experiments/checklist-triage](../../experiments/checklist-triage/README.md), and its pre-registered
rule 2 applied. Every verdict arm qualified on 31 cases, including the smallest model (AC1 0.98,
fail recall 0.971). Frontier answers were identical at low and high effort. With checks, the
smallest model did worse and failed L1 (escalation recall 0.941), because one check accepted less
than its criterion asks. A mid-tier model qualified at L1, but its sessions cost more tokens than a
verdict session.

Tokens per session were dominated by the harness's context, not the brief. This matters for §3.9:
on short briefs, the lever is the tier that signs the verdict and the number of subjects per
session. Checks in front of a verdict don't help. So §3.3–3.7 stay unbuilt for this rubric. The
case set has a ceiling, and it can't show where tiers differ. Whether that happens on
repository-reading assessments is the question §6.2 must answer, with harder, held-out,
owner-labelled cases. Step 4 doesn't depend on this result.

**Round 2 (2026-12-05; closed 2026-12-06 without labels).** Twenty real skills were read from the repository, by three
tiers and two batch sizes, with every arm run twice
([real/README.md](../../experiments/checklist-triage/real/README.md)). Before any label:

- Batching pays. Five subjects per session cost 0.25–0.39× per subject of one, and twenty cut
  uncached tokens about elevenfold, because every session first writes a base context of about 70k
  tokens.
- The mid tier answers like the frontier tier within run-to-run noise. The small tier differs beyond
  it, and loses stability at twenty subjects per session (0.83, below the 0.85 bar).
- The mid tier holds at twenty subjects per session (stability 0.89, and within noise of itself at
  five and of the frontier tier), at about a quarter of the frontier tier's cost per subject at
  five. Priced at list rates, batch size moves cost about as much as tier does.
- Only small-tier sessions reached for session-management tools they had no use for (6 of 19).
  An assessor's kit should hold only the tools its brief needs.

The owner labelled six items and stopped, so accuracy is not scored. Their conclusion turns this
design's question around. Three of `skill-quality`'s four criteria ask what an agent or a router
*would* do. Readers split on exactly those, and running the commands settled the facts the
adjudicators cited. The cheapest assessor for a criterion like that is no assessor: make the run and
check the result. `rubric-quality/needs-judgement` now fails such criteria
(D01M960H1N0PSBTJ428TSZG1PFF). This document's tiers and batching still apply to the judgement that
remains. Persistent disagreement between assessors on one criterion is a cue to look for a run that
could replace it, before buying a stronger tier.

**Step 4 (2026-12-05).** The `no-obvious-gap` cluster of §2.3 is on a retired criterion. On
2026-12-03, `scorecard-quality` replaced its criteria. `covers-the-concern` now limits a gap to risks
the scorecard's own sources name, which is the rubric-side fix the adjudication would have
recommended. All 60 assessments predate the change, and they wait as stale. The live cluster is
`rubric-quality`. `answerable` fails 6 of 8 rubrics and `stable-subject` fails 6 of 8. Seven of those
assessments are by one assessor id, but each fail names a different defect with a quote. Two of the
quotes were checked by hand and hold: a rubric whose description names no source, and a subject
hash that drops a link's `#anchor` and so versions the whole file. The one assessment by another id
shows the same pattern. So the cause is the subjects, not the assessor: rubric authors don't list
every source their criteria read, and don't hash every input. Part of `stable-subject` could be
pushed down to a deterministic check (§3.10). It would compare the files a rubric's guidance names
with the paths its subject hash covers.

A script tried the cheaper half of that on the data-declared kinds: it compares each repository file
an assessment's reasons cite with the files its subject hash covers. Of 314 cited files, 96 were
hashed. 150 were declared in the entity's own path fields but left out of its hash, 143 of them
in `sdlc-stage`, which declares `docs`, `checks` and `references` but sets no `hashPaths`. The other
68 weren't declared at all. That reproduces three of the assessors' fails without a model:
`sdlc-stage`, the unhashed probe of `storybook-review`, and `testing-contract`'s unhashed `ci`. The
last one is deliberate and commented, so such a check needs a recorded exception. It can't see the
other direction, a hash wider than what's read, such as the dropped `#anchor`. Hashing every cited
file isn't free either: `sdlc-stage` cites whole design docs, so each edit to one would stale every
stage that names it. The assessor's own suggestion was narrower: hash the stage-owned check scripts,
and leave shared files out with a note.

### 6.2 The benchmark, before levels produce verdicts of record

The claim "a tiered program finds the fails a frontier-only program finds, for less" is a DX
Benchmark claim ([dx-benchmarks.md](./dx-benchmarks.md)). It should extend the four-arm registration
already proposed in the [agentic assessment audit](../audits/agentic-assessments-2026-11-26.md)
rather than start a new one, go through the
[benchmark authoring skill](../../.agents/skills/author-benchmark/SKILL.md), and be catalogued in
`.seikika/benchmarks/` with `layers: [maintainer]`.

| Item | Proposal |
|---|---|
| Arms | (A) frontier only, high effort; (B) the tiered program; (C) the cheapest model on full criteria, no checks; (D) the vendor's recommendation: one frontier model at low effort, re-run at high on a failure signal; (E) a mid-tier model on full criteria, L2's proposed occupant; (F) a cross-family panel of small judges with an arbiter on disagreement; (G) deterministic checks only |
| Corpus | Subjects from Seikika and from open-source forks at pinned commits where the rubrics apply (skills and scorecards in other repositories); held-out from calibration |
| Gold | Owner-labelled for every fail case; two blinded assessors from different families for the rest, disagreements resolved by the owner. Not frontier-only gold, which would favour arm A |
| Bars (pre-registered) | Severe-fail recall non-inferior to (A) within a pre-registered margin, with intervals clustered by subject; actionable precision; cost per completed item including the cost of writing checks and cases; a power check, reporting "inconclusive" when the corpus can't support the bar |
| Controls | A target-miss control (an L1 that always answers `normal` must fail the recall bar) and a positive control (planted defects every arm should catch) |
| Repetitions | At least three runs per arm, five where the cost hypothesis is registered (protocol 2) |
| Losses published | Including if (D) matches (B), which means levels should be efforts of one model, and if (G) matches (B), which means the judged part isn't paying for itself |

### 6.3 Order after that

| Step | Depends on |
|---|---|
| Context hash for drift (§3.1) | Nothing; deterministic |
| Seeded second looks as `--sample` on the queue, as ordinary assessments | A decision amending D01M8XJEK8YFTC5R51AKQA6P33X and D01M92BWVM0DGQ2WAM3F7CZGK53 |
| Levels and patrol in the runner | §6.2 passing for arm B |
| The sequential test of §3.6 | Second-look history across several releases |
| Consequence classes and independence by class | A rubric that needs them |
| PPI estimates | Persisted L1 labels and much larger populations |

## 7. Open questions

| Question | Current answer |
|---|---|
| Should sampled second looks amend D01M8XJEK8YFTC5R51AKQA6P33X? | Proposed yes, at a fixed small count; needs a decision (Q22) |
| Should the box plan spot audits, amending D01M92BWVM0DGQ2WAM3F7CZGK53? | Proposed yes for the sample draw only; running them stays in the runner (Q22) |
| Should condition reports be committed? | No: they live in the runner's ledger. Revisit if PPI is ever needed |
| Does a level belong to the rubric or to each criterion? | The rubric, until one criterion needs a higher level than the rest; then split the rubric |
| Who sets consequence classes in a federated portal? | The package author proposes; the operator's owner approves, as with waivers |
| Can the planner pick the model? | No. It names a level; the runner chooses among qualified assessors (D79) |

## 8. Independent review

Two reviewers with no access to this document's drafting reviewed it on 2026-12-05: one for evidence
and alternatives, one for fit with Seikika as built. Their findings and what was done:

| Finding | Reviewer | Disposition |
|---|---|---|
| Replacing "universal reviews of assessments" ignored D01M8XJEK8YFTC5R51AKQA6P33X, which had already removed them on grounds of grain | Fit | Accepted. Cited; second looks recast as a sampled amendment with a cost argument (§3.3), pending a decision |
| Planning spot audits in the box contradicts D01M92BWVM0DGQ2WAM3F7CZGK53's "not adopted"; refusing unqualified assessors contradicts advisory qualification | Fit | Accepted. Flagged as an amendment (Q22); qualification stays advisory (§3.2) |
| The reason-coded queue, run manifest, verdict budgets and pilot usage metering already exist | Fit | Accepted. §2 inventories them; the proposal now extends `assess check --queue` and the pilot's ledger instead of adding `assess plan` and `assess trust` |
| Z1.4 counts applied to single items are an acceptance level of zero, oscillate at qualified disagreement rates, and are inert at 1–60 subjects | Both | Accepted. Replaced by a fixed-count, pooled sequential test of miss rate (§3.6) |
| Assessor ids are fragmented and effort isn't recorded | Fit | Accepted. Identity normalization and `assessor.effort` come first; trust pooled per (rubric, level) (§3.2) |
| The hash seed can be ground by whoever makes the closing commit; calendar periods break determinism | Fit | Accepted. Described as honest-author unpredictability; periods by release tag; owner- or runner-supplied seeds where it matters (§3.6) |
| The PPI illustration was arithmetically impossible, the worked example contradicted itself, and the stratified draw breaks the unweighted estimator; uncommitted L1 labels make it uncomputable | Both | Accepted. PPI deferred; the worked example corrected (§B.7) |
| An all-normal patrol re-pinning a verdict lets L1 renew verdicts of record | Fit | Accepted. L1 never renews (§3.5) |
| Patrol in CI conflicts with model-free CI; per-PR escalations would bring back the churn the batching decision removed | Fit | Accepted. Patrol runs in the trusted runner; escalations live in its ledger; the deep audit is in addition to the freshness gate |
| The benchmark had frontier-only gold, a bar that can't fail, no controls, no power check, missing arms, and regressed from the audit's existing registration | Both | Accepted. §6.2 rewritten on the existing registration |
| Vendor effort-ladder evidence is from coding tasks with test oracles; judging has a weak failure signal | Evidence | Accepted. Stated in §1 and §3.2 |
| The 40× ratio holds against the mid-frontier model at ≤100k-token prompts; 80× against the largest; batch doesn't apply to harness sessions | Evidence | Accepted. Corrected (§3.9, §B.3) |
| Audits are second opinions, not measurements; errors correlate across models; repository subjects don't wear | Evidence | Accepted. Measurement system analysis, cross-family second looks and owner gold (§3.7); context hash before scheduled patrol (§3.1) |
| "Severity veto" overstates Action Priority | Evidence | Accepted. Labelled as this proposal's choice (§3.4) |
| §2.3 listed `one-concern` as never failing, missed `skill-quality` and the largest `unsure` cluster, and didn't note that one assessor produced 38 of 48 `no-obvious-gap` fails | Fit | Accepted. Corrected |
| RocketEval's correlation is at the level of model rankings, not per-item verdicts | Evidence | Accepted (§3.5, §B.2) |
| Missed prior art: Langfuse sampled evaluator rules, Braintrust online scoring, anytime-valid judge auditing, risk-tiered review with sampled audits in industry | Evidence | Accepted. Added (§5, §B.8); the build verdict holds, as none runs a program over repository entities |
| Agent Plugins 1.0.0 has no agents component | Fit | Accepted. Agent definitions are harness-specific files (§4) |
| Over-built for about 134 entities: defer consequence classes, patrol, switching, budgets and PPI | Evidence | Accepted. §1 marks what is now and what is later; §6.1 is the smallest test |
| No question in docs/questions.md | Fit | Accepted. Q22 added |

Claims the evidence reviewer could not re-verify (arXiv and some vendor hosts were unreachable to it):
the PoLL cost ratio, TICK's agreement figures, the mammography intervals and the NRC and FAA figures.
They stay as the first research pass labelled them in the appendices.

## Appendix A. Research: how plants spend expert human time

*Research brief, 2026-12-05, kept as a reference. Labels: **[V]** verified in an excerpt of a
primary or authoritative source this session; **[S]** secondary (vendor, trade press, study guide);
**[U]** widely cited practitioner knowledge, not re-verified. Full text was blocked for nerc.com and
standards.doe.gov, and most standards (ISA, ISO, AIAG, API, SAE, ASNT) are paywalled, so their
normative wording was read through previews, regulator pages and secondary summaries. Source numbers
refer to the A-list under Sources.*

### A.0 Summary

Automated industries never spread expert time evenly. Five devices recur:

1. **Tiers.** Cheap, frequent, shallow checks go to the least expensive qualified person or to a
   machine; rare, deep, broad reviews go to the most expensive people.
2. **Effort follows risk.** Effort and independence scale with consequence × likelihood, and
   severity dominates (this document reads it as a veto).
3. **Feedback-driven sampling.** Good performance lowers the inspection rate; a failure raises it at
   once.
4. **Exception-based attention with an explicit budget.** The system states how many interrupts a
   person may receive per unit of time and is engineered to stay under it.
5. **The top tier designs the system.** The most expert tier writes procedures, sets intervals,
   rationalizes alarms and handles exceptions; it does not do routine execution.

Every practice also has a disposition path for what it finds, and every one degrades in predictable
ways (pencil-whipping, alarm floods, normalization of deviance, metric gaming), so mature regimes
also monitor the monitoring.

### A.1 Rounds, autonomous maintenance and Gemba walks: the cheap, frequent layer

| Aspect | Practice |
|---|---|
| What | **Operator rounds**: fixed routes each shift; read local gauges, look, listen, smell, record against limits [U]. **TPM autonomous maintenance** (*jishu hozen*, Nakajima): operators take over basic care, clean, lubricate, inspect, tighten (CLIT), in seven steps from initial cleaning ("cleaning is inspection") to full autonomous management [S, A52]. **Gemba walks**: managers observe where work is done [U] |
| Who | The lowest-cost qualified tier: operators, not technicians or engineers. Gemba: supervisors and managers |
| Cadence | Rounds each shift or every few hours; CLIT daily or weekly to the standards set in step 3; Gemba daily to weekly [U] |
| Scope | Maintenance and reliability staff write the routes and limits; operators' senses catch what instruments miss |
| Output and escalation | Readings, out-of-limit flags, defect tags. The operator fixes simple defects and writes a work request for the rest; planners screen requests (A.11) |
| Rule | The frequent low-skill check is cheap and catches deterioration early, freeing specialists for planned and improvement work [U] |

### A.2 Layered process audits (AIAG CQI-8)

One short checklist of high-risk process controls is audited by several layers of management at
different frequencies [V: structure, A12]. A commonly cited pattern [S, A13]:

| Layer | Typical frequency |
|---|---|
| Operators or team leads | Daily or per shift |
| Supervisors | Weekly |
| Managers | Monthly |
| Executives | Quarterly |

Questions come from process FMEA high-risk items, customer complaints and past escapes, and are
rotated so the list doesn't go stale [S]. A repeated failure in one area escalates both the
corrective action and the attention of higher layers. **Upper layers do not audit more items; they
audit the same few items less often.** Their time buys a check on the lower layers' honesty, a
signal of priorities, and fresh eyes.

### A.3 Deep, periodic breadth audits

| Practice | Cadence and scope | Source |
|---|---|---|
| Aviation letter checks from MSG-3 analysis | A check ~400–600 flight hours, overnight; C check ~18–24 months, 1–4 weeks; D check ~6–10 years, weeks and about $1M+. Intervals in hours, cycles or calendar, whichever first. Tasks with similar intervals are packaged so expensive downtime is used well; daily walkarounds catch what can't wait | [V] A40; [S] A41 |
| Turnarounds and outages | Shutdown-only work bundled into planned outages (many nuclear units every 18–24 months; refinery turnarounds every 3–6 years). Scope frozen months ahead and challenged hard, because outage hours are the plant's most expensive | [U] |
| ISO 9001:2015 §9.2.2 | The audit programme takes into account the importance of processes, changes affecting the organization and results of previous audits | [S] A45 |
| IIA Global Internal Audit Standards (2024), 9.4 | The plan must be based on a documented assessment of strategies, objectives and risks; a risk-based rolling plan | [V] A42–A44 |
| PCAOB AS 2315 | Sampling risk varies inversely with sample size; reliance on tested controls lowers substantive samples | [V/S] A46 |

Findings are graded (major, minor, observation, opportunity) and become owned corrective actions with
due dates; repeats escalate in grade. **Breadth audits are the only place whole-system coverage is
guaranteed**; they are rare because they are expensive, and scheduled by risk, change and history.

### A.4 Risk- and criticality-based allocation

- **RCM.** Nowlan & Heap (1978, United Airlines data) found most components show no wear-out age;
  the widely quoted split has 68% infant mortality then constant, 14% random, and only a few percent
  with wear-out [V: secondary excerpts; full split U, A27]. Hard-time overhauls mostly buy nothing.
  RCM picks a task per failure mode by consequence (safety, environmental, operational,
  non-operational, hidden). SAE JA1011 (2024-11) sets the seven questions any RCM process must
  answer [V, A28].
- **FMEA.** RPN (severity × occurrence × detection) weights the factors equally and maps very
  different risks to one number. The 2019 AIAG–VDA handbook replaced it with **Action Priority**
  tables that weight severity first [V: secondary, A37–A38]. A multiplied score lets a good detection
  rating hide a catastrophic severity. (Treating severity as a veto is this design's reading, not the
  handbook's wording; its exact table cells were not verified.)
- **Risk-based inspection (API RP 580/581).** Risk = probability × consequence of failure; probability
  includes a management-systems factor. Inspection doesn't reduce risk directly, it reduces
  uncertainty about damage, and **the next inspection is due when projected risk approaches the
  target** [V: secondary, A39]. Intervals are computed, and good management systems earn longer ones.
- **Criticality ranking.** ISO 17359 puts a reliability and criticality audit before choosing what to
  monitor [V, A32]; criticality then drives work-order priority (A.11).

### A.5 Condition monitoring and the P-F interval

- The **P-F interval** runs from P, when a potential failure becomes detectable, to F, functional
  failure. An on-condition task must run more often than P-F; the conventional start is **half the
  P-F interval** (Moubray), and a smaller fraction when consequences are severe (one example uses a
  fifth) [V, A29–A30]. The remaining net interval must leave time to plan and act [U].
- **Hidden failures** (protective devices that matter only when something else fails) get
  **failure-finding tests** at a computed interval, FFI ≈ 2 × tolerable unavailability × MTBF
  [S, A31]: a cadence for checking that the checker works.
- ISO 17359 covers monitoring feasibility, interval and baselines; ISO 13374 defines a processing
  chain from data acquisition through state detection to health assessment, prognosis and advisory
  generation [V: structure, A32–A33]. **Sensors moved people from collecting data to judging it**:
  automation runs the early blocks continuously, and people enter at assessment and advice.

### A.6 Tiered workforce and certification

| Domain | Executes | Sets up and interprets | Designs and certifies | Source |
|---|---|---|---|---|
| NDT (ISO 9712; ASNT SNT-TC-1A) | Level 1: calibrates and tests to written instructions, supervised | Level 2: sets up, interprets against codes, knows the method's limits, supervises Level 1 | Level 3: writes procedures, interprets codes, maintains the written practice, trains and examines Levels 1–2 | [V] A34–A35 |
| Vibration (ISO 18436-2) | Cat I: routine data collection | Cat II: sets up measurements, basic diagnosis | Cat III: diagnosis, runs programmes; Cat IV: signal processing, rotor dynamics | [S] A36 |
| Maintenance organization | Operator, craft technician | Planner and scheduler (job plans, kitting, backlog) | Reliability engineer (RCM, PM optimization, failure analysis, intervals) | [U] |
| Nuclear operations | Non-licensed operators (rounds), reactor operators | Senior reactor operator, shift manager | Shift technical advisor; engineering and CAP staff | [V] A26 |

Certification is **per method** and is a **delegation instrument**: it lets cheap tiers act within a
scope the expensive tier defined. Span-of-control ratios were not verified [U].

### A.7 Verification calibrated to risk

DOE-HDBK-1028-2009 separates *fundamental* tools every worker uses on every task (self-check, stop
when unsure) from *conditional* tools applied where risk warrants [V: overview, A14]:

| Tool | Who | When required | Source |
|---|---|---|---|
| Self-check (STAR: stop, think, act, review) | The performer | Every action; heightened at critical steps | [V] structure |
| Peer check | A second qualified person, before the action | Important but recoverable actions | [U] |
| Concurrent verification | A second person, same time and place, before and during | Consequences immediate or irreversible, so after-the-fact checking is useless | [S] A15 |
| Independent verification | A second person, separated in time and place, checks the end state | Latent but recoverable errors (valve and breaker line-ups) | [S] A15 |

- **Aviation Required Inspection Items.** Under 14 CFR 121.371 nobody may perform a required
  inspection of their own work, and the inspector must be separately authorized; the manual lists the
  RII items (121.369). Everything else the mechanic signs alone [V, A16–A17]. **Independence is
  reserved, not universal.**
- **Double reading in mammography.** A meta-analysis of 17 studies (Taylor & Potts 2008) found double
  reading *with arbitration* raised cancer detection (rate ratio CI 1.02–1.15) and lowered recall
  (CI 0.92–0.96); unilateral double reading raised both [V, A47–A48]. The yield is real but modest,
  and **arbitration only on disagreement** is itself the budgeting device.

### A.8 Statistical sampling as a budget instrument

ANSI/ASQ Z1.4 and ISO 2859-1 (from MIL-STD-105) set sample size from lot size, AQL and inspection
level, and switch between plans [V, A8–A10]:

| From | To | Trigger |
|---|---|---|
| Normal | Tightened | 2 of 5 or fewer consecutive lots rejected |
| Tightened | Normal | 5 consecutive lots accepted |
| Normal | Reduced | Z1.4: 10 consecutive lots accepted, steady production, authority approval. ISO 2859-1 uses a switching score with threshold 30 instead [S]; a 2026 edition of ISO 2859-1 exists and was not read |
| Reduced | Normal | One lot rejected, or irregular production |
| Tightened | Discontinue | 5 lots not accepted while on tightened (ISO 2859-1) |

Each "lot" here is judged against an acceptance quality level from a multi-unit sample whose size
the tables set from lot size; the switching counts are counts of such lots, not of single items.

**Skip-lot sampling** (ISO 2859-3, ANSI/ASQ S1) accepts a qualified supplier's lots uninspected with
a set probability, with rules to qualify, shift frequency, interrupt and disqualify [V, A11].
Financial audit does the same trade: reliance on tested controls lowers substantive samples. **Trust is
a state machine with asymmetric transitions**: relief is earned slowly (ten lots) and lost fast (one
rejection), and a persistently bad source is cut off rather than inspected forever.

### A.9 Exception-based attention

| Alarm KPI (ISA-18.2, IEC 62682, EEMUA 191) | Target | Action limit | Source |
|---|---|---|---|
| Average alarms per operator console | ~1 per 10 min | ~2 per 10 min | [V] A1 |
| Flood | >10 alarms in 10 min; under 1% of time in flood | >5% of time | [S] A2 |
| Priority distribution (three levels) | ~80% low, 15% medium, 5% high | High above 15% | [S] A2 |
| Standing alarms at handover | Under 5–10 | Over 20 | [S] |
| Share from the top ten "bad actors" | ~1–5% | Over 20% | [S] A2 |

Rationalization requires each alarm to have a defined operator action, consequence and response time,
or be removed [U]. The cost of not doing so: at Milford Haven (1994) operators faced "a barrage of
alarms for five hours" before the explosion, and the HSE cited too many, poorly prioritized alarms
[V, A4–A5]. Joint Commission Sentinel Event Alert 50 named alarm fatigue the most common factor in
alarm-related sentinel events [V, A7].

**SPC.** Western Electric rules trade sensitivity for false alarms: rule 1 alone gives an in-control
false alarm every ~370 points, all four rules about every ~92 [V, A49]. Every added rule spends
attention. **Jidoka and andon**: the machine stops itself on an abnormality, so people attend
exceptions instead of watching equipment, and the line stops only if the team leader can't resolve
the call within takt time [V, A50–A51]. Poka-yoke removes the need to look at all.

### A.10 Corrective action programs: disposition paths and adaptive monitoring

- **Nuclear CAP.** Condition reports are written at a low threshold, screened by significance, and
  answered with a cause analysis "commensurate with its importance to safety": root cause with action
  to prevent recurrence, apparent cause, or correct-and-trend [S, A23, A25]. Low-level items are
  trended so clusters earn a deeper evaluation. NRC inspection procedure 71152 budgets 64–81
  inspector-hours per site for problem identification and resolution and focuses on risk-significant
  issues [V, A22]. A 2017 inspection at Cooper found issues identified at a low threshold but not
  evaluated in time [V, A24]: **intake outran triage**.
- **Maintenance Rule (10 CFR 50.65).** A system whose performance is controlled by preventive
  maintenance sits in (a)(2). One that degrades moves to **(a)(1)**: owner-set goals, monitoring
  against them, corrective action; it returns to (a)(2) when goals are met [V/U, A19–A21]. Under
  (a)(3) the whole programme is evaluated at least every refuelling cycle, at most 24 months [V]. This
  is the switching rule of A.8 applied to engineering attention, with an explicit exit criterion.

### A.11 Maintenance planning economics

| Measure | Value | Source |
|---|---|---|
| Wrench time (hands-on share of craft time) | 25–35% typical (Palmer: 35%); 45–55% often quoted as best in class | [V] A54; [S] A55 |
| Ready backlog | ~2–4 crew-weeks often cited; attribution unverified | [S] A56 |
| Planned share of hours | ≥80–85% commonly targeted | [S] |
| PM compliance window | Often ±10% of the interval | [U] |
| PM optimization | Heuristics: roughly 30% of PMs add no value; one review kept only 13% as they were; one case raised wrench time from 22% to 38% after pruning | [S] A57 |

Planning exists to raise wrench time: a planner's job plan, parts and access let each craft hour do
more. Priority is asset criticality × urgency. **Reliability engineers, Level 3s and planners spend
their time designing the programme** (RCM, intervals, job plans, pruning), not executing it [U].

### A.12 How these systems fail

| Failure mode | Mechanism | Evidence | Countermeasure |
|---|---|---|---|
| Pencil-whipping | Checks signed without being done | FAA: failure to follow procedures contributes to 40.5–87% of maintenance events [V, A18] | Short checklists; recorded values, not ticks; layered cross-checks |
| Normalization of deviance | Repeated anomalies redefined as acceptable | Vaughan (1996) on the Challenger O-rings [V, A58] | Low-threshold reporting; trending; fresh eyes from upper layers |
| Alarm fatigue | Non-actionable signals train people to ignore them | Milford Haven; Joint Commission SEA 50 [V] | Rate KPIs, rationalization, bad-actor removal |
| Audit theatre | Audits optimized for passing | [U] | Risk-based scope; rotated questions; escapes after a pass |
| Goodhart | A measure made a target stops measuring | [U, A61] | Paired metrics (compliance and failures caught) |
| Intake outruns triage | More reports than screening can evaluate | NRC, Cooper 2017 [V] | Budgeted screening; fix-and-trend class |
| Over-maintenance | Intrusive work induces early failures | Nowlan & Heap [V/U] | RCM; PM optimization |

### A.13 Cross-cutting principles

| # | Principle | Supported by | Reading for agent budgets |
|---|---|---|---|
| 1 | Effort follows consequence × likelihood, and severity dominates | RBI; RCM; Action Priority; IIA 9.4; ISO 9001 §9.2.2 | High-consequence subjects always get the expensive level, however good the cheap signal looks |
| 2 | Check more often than harm can develop | P-F (≤ P-F/2, tighter when severe); failure-finding intervals; RBI risk targets | Derive patrol cadence from how fast drift becomes harm |
| 3 | Earned trust lowers sampling; failure tightens it fast | Z1.4 switching; skip-lot; AS 2315; Maintenance Rule | Sample stable, agreeing levels; snap back on any escape; suspend sources that stay bad |
| 4 | The most expert tier designs the system and handles exceptions | NDT Level 3; ISO 18436 Cat III/IV; reliability engineers; alarm rationalization | Spend the frontier model on writing checks and cases and on adjudication |
| 5 | Certification delegates authority within a defined scope | ISO 9712; RII authorization; licensed operator roles | Cheap levels act only where the expensive level qualified them |
| 6 | Independence is reserved for high-consequence or irreversible steps | Concurrent vs independent verification; RII; double reading | Concurrent review before irreversible acts, independent review after for latent errors |
| 7 | Attention budgets are explicit | ISA-18.2 rates; 80/15/5 priorities; andon within takt | Cap escalations per owner; treat a flood as a system defect |
| 8 | Every signal is actionable or removed | Rationalization; bad-actor KPIs; PM optimization | Each check names its action and owner; retire checks that never change a decision |
| 9 | Machines stop on abnormality; people attend the exception | Jidoka; andon; ISO 13374 | Measured gates block; judgement is invoked by the stop |
| 10 | Layers audit the same short list at decreasing frequency | CQI-8; Gemba | Higher levels sample lower levels' work for drift and honesty |
| 11 | Breadth from rare deep audits; depth from frequent narrow checks | Letter checks; turnarounds; annual audits | A deep audit at release; cheap patrols between |
| 12 | Every finding has a disposition proportional to significance | CAP screening; audit grades; priority matrices | Most findings fixed or trended; few get cause analysis |
| 13 | Low-level findings are aggregated and trended | CAP trending; IP 71152 | Clusters earn expensive analysis |
| 14 | Monitoring adapts to performance, with goals for exit | Maintenance Rule (a)(1), (a)(3) | Raise a degraded subject's level with an exit criterion |
| 15 | Prepare work cheaply so expensive time is productive | Planning; kitting; wrench time | Deterministic briefs; measure the expensive run's productive share |
| 16 | Remove checks that add no value | Nowlan & Heap; PM optimization; alarm pruning | Prune by measured yield in each deep audit |
| 17 | Monitor the monitoring | Failure-finding tests; LPA; NRC oversight of CAP | Seeded defects; escape rates and false-alarm rates per level |
| 18 | Arbitrate only on disagreement | Double reading with arbitration; andon escalation | Two cheap looks, an expensive arbiter only when they disagree |

## Appendix B. Research: the frontier for tiered model judgement

*Research brief, 2026-12-05, kept as a reference. Hosts unreachable from this session:
github.github.com (gh-aw docs), inspect.aisi.org.uk, developers.openai.com, ai.google.dev and the
GitHub API (star counts). Licences were read from each repository's LICENSE file; Inspect's
`cascade()` and caching from its docs source on GitHub; the vendor pricing, cost guidance, subagent
and plugin-eval pages and the code-review plugin's source were read directly. Most cascade and router
results are on chat or QA benchmarks with 2023–2024 models, and checklist results use 2024–2025
judges; vendor agreement figures are self-reported. Source numbers refer to the B-list under
Sources.*

### B.0 Summary

1. **No framework offers the program.** Nothing found provides a declarative rule per rubric or
   criterion for which level judges it, how often, what share is audited, when a verdict escalates,
   and when an assessor has earned a cheaper level. Routers and cascades are trained, request-level
   Python services aimed at chat traffic.
2. **Cheap judges work on decomposed binary checks with risk-bounded escalation**, not on holistic
   scores (B.1, B.2).
3. **Measure the simple alternative first**: one model with an effort ladder (B.3).
4. **PPI is the right statistic for aggregate claims**, and only for them (B.7).
5. **Evidence formats exist; a record of who judged at which level, and who audited it, does not**
   (B.6).

### B.1 Cascades, routing, juries and escalation

| Technique | What it does | Evidence | Fit |
|---|---|---|---|
| FrugalGPT (Chen, Zaharia, Zou 2023) | Sequential cascade over APIs: a learned scorer, a stop rule, an optimizer for order and thresholds | Up to 98% cost reduction at best-single-model quality, as summarized by later work [B2] | Inspiration; the learned scorer is the costly part |
| AutoMix (NeurIPS 2024) | A small model answers, self-verifies; a meta-verifier decides whether to escalate | Over 50% cost reduction at comparable quality on five QA sets [B5] | Inspiration; QA, not rubric judging |
| RouteLLM (LMSYS) | Routers trained on Chatbot Arena preferences choose a strong or weak model per query | [B3], Apache-2.0 | Unsuitable: chat-trained, request-level, a Python service |
| Cascade routing (Dekoninck et al., ICML 2025) | Unifies routing and cascading; can skip, reorder or stop early; optimal given quality estimates | [B1] | Inspiration: the ladder need not be fixed |
| Mixture-of-Agents (ICLR 2025) | Layers of proposers plus an aggregator | Quality gains at higher cost [B6] | Unsuitable for budgets |
| PoLL, a panel of LLM evaluators (Verga et al. 2024) | Three small judges from different families, majority vote | Beat a single large judge on agreement with people across six datasets, with less self-bias, at over seven times lower cost [B4] | Inspiration: a cheap cross-family jury |
| Trust or Escalate (Jung, Brahman, Choi, ICLR 2025) | Estimates judge confidence, calibrates a threshold on a small set with fixed-sequence testing; low-confidence verdicts escalate to a stronger judge, then abstain | With a 7B judge first, guaranteed over 80% agreement with people at about 80% coverage where the strongest single judge rarely reached 80% [B7] | **Closest published match** to a level ladder with escalation; its calibration set has the shape of Seikika's cases |
| Conformal and selective judging (EMNLP 2025; SCOPE 2026) | Score intervals; judges that abstain with a bound on error among accepted verdicts | [B8, B9] | Inspiration for a calibrated `unsure` |
| Agent-as-a-Judge (Zhuge et al., ICML 2025) | The judge inspects the workspace, not only the output | About 90% agreement with experts against about 70% for a plain LLM judge, at about 2.4% of human cost on 55 tasks [B13] | Relevant: Seikika's subjects are files a judge must read |

**When do small judges agree with large ones?** Conditionally. In "Judging the Judges" only the
largest judges approached human agreement, percent agreement hid large score differences, and judges
were lenient [B11]; a TREC study found κ near zero for the smallest model tested [B12]. Small judges
do well when the task is decomposed into binary checks, pooled into a jury, or confidence-gated with
escalation. The plugin-eval documentation warns that a small judge can mark a correct answer wrong
over formatting and suggests a mid-tier judge [B17].

### B.2 LLM-as-judge reliability

| Bias | Evidence | Mitigation |
|---|---|---|
| Position | Depends on the quality gap between answers [B14] | Randomize order; Seikika's per-criterion verdicts are pointwise and mostly avoid it |
| Verbosity and leniency | [B11] | Track fail recall, not only agreement |
| Self-preference | Reported in 2024; a 2026 critique attributes most of it to evaluator uncertainty [B15] | Don't let the author's model judge its work; cross-family juries |
| Prevalence | A vendor's 96% headline agreement was mostly on true positives; agreement on false positives was 41% [B16] | Prevalence-resistant agreement plus minority-class recall: **Gwet's AC1 plus fail recall, which Seikika already uses** |

**Checklists.** CheckEval splits criteria into Boolean questions and raised average agreement across
twelve evaluator models by 0.45 with lower variance [B18]. TICK has the model write the checklist and
raised exact agreement with people from 46.4% to 52.2% [B19]. RocketEval has a strong model write
instance checklists and a 2B model grade them, reporting 0.965 correlation with people at over fifty
times lower cost [B20]; that correlation is over rankings of models on a benchmark, not over
per-item verdicts, so it says more about the method than about a cheap judge's per-subject
accuracy. **A strong model writes the rubric once; a cheap model applies it many
times.**

### B.3 Model tiers, prices and vendor guidance

| Fact | Value | Source |
|---|---|---|
| Per-token price spread within one vendor's current family | The smallest model costs a fortieth of the mid-frontier model and an eightieth of the largest per token, for prompts up to 100k tokens; above 100k the smallest model's price rises fivefold | [B21]; corrected after review |
| Batch processing | 50% off every token, cached tokens included, results within 24 hours; stacks with caching. Not available to managed agent sessions, so not to harness-run levels | [B21] |
| Cache reads | About a tenth of the input price or less; caches are per model | [B21, B22] |
| Vendor guidance on pairing models | "Tune one model before you add a second"; build a pairing only if it beats the single model's whole cost–score curve | [B22] |
| One model, low effort, failures re-run at high effort | About 97% at about $0.17 per task, against 95.3% at $0.29 with everything at high effort; it "needs a failure signal" | [B22], vendor-internal and labelled directional |
| Smallest-model subagents under a frontier model | Cost per attempt down 32%, pass rate down about 4 points (95% interval 1.3–7.1) | [B22] |
| Executor plus advisor | +1.7 points at about 2.1 times the cost on one coding benchmark; no gain when the executor rarely consulted the advisor. A separate post reports a small model with a frontier advisor far ahead of the small model alone, and cheaper than the mid-tier model | [B22, B23] |
| OpenAI and Google prices | Not verified; third-party figures disagree | [B26, B27] |

The guidance also says to compare models on **cost per completed task** and on the hardest tenth of
tasks, not on per-token price. All of its figures come from coding benchmarks, where a failing test
is the failure signal that triggers a re-run; judgement has no such oracle, so they transfer to
assessment only as a direction.

**Harness mechanisms.**

- **Subagent frontmatter** in Claude Code accepts `model` (a family alias, a full id, or `inherit`),
  `effort` and `maxTurns`; precedence is the invocation parameter, then frontmatter, then an
  environment variable, then the parent's model. There is no spending field [B24].
- **The official code-review plugin is a working level ladder**: the smallest model gates (closed,
  draft, trivial, already reviewed) and lists instruction files; a mid-tier model summarizes; two
  mid-tier and two frontier reviewers run in parallel (instruction compliance and bugs); then one
  verification subagent per finding confirms it, and unconfirmed findings are dropped. Its README
  still describes an older 0–100 confidence threshold [B25].
- **`claude plugin eval`** has free graders (`regex`, `tool_used`, `tool_order`, `file_exists`) and
  judge graders (`llm`, `baseline`, three short judge calls each), three runs per case by default, an
  optional no-plugin baseline, `--judge-model`, `--max-cost-usd` (exit 2 with `partial: true`) and
  JSON results. Its docs recommend free graders on every change and judges for slower runs [B17].

### B.4 Eval and assessment frameworks

| Framework | Licence | Per-scorer model | Cascade or jury | Cache | Repeats | Human review |
|---|---|---|---|---|---|---|
| Inspect AI (UK AISI) | MIT | Yes (`model_graded_qa(model=…)`, a grader role) | **`cascade()`** stops at the first scorer that settles a sample and records `decided_by`; `multi_scorer()` reduces by majority | Local cache keyed on model, prompt, epoch and config; provider caching | `epochs` with reducers | Not checked |
| `claude plugin eval` | Part of Claude Code | `--judge-model` | Three judge votes per grader | Mock replay | `--runs` | HTML report |
| promptfoo | MIT | Yes (not re-verified) | Assertion lists | Yes | Yes | Web viewer |
| DeepEval | Apache-2.0 | Yes | A DAG metric mixing deterministic and judge nodes (not re-verified) | Partial | | SaaS |
| Ragas | Apache-2.0 | Yes | | | | Retrieval-focused |
| OpenAI Evals; OpenAI graders | MIT; proprietary | Yes; `score_model`, `label_model`, `python`, `multi` | `multi` | | | |
| Braintrust | autoevals MIT; platform proprietary | Yes | | | | Yes |
| LangSmith | Proprietary | Yes | | | | **Annotation queues**; online evaluators with a `sampling_rate` and spend limits per project [B32] |
| Arize Phoenix | Elastic License 2.0 (not OSI) | Yes | | | | Traces via OTel |

Inspect's `cascade()` is the clearest precedent for measured first, judged second, and its warning
that "earlier scorers should not be prone to false positives" is the rule behind §3.6's audit of
`normal` answers [B29, B30].

### B.5 Agentic repository maintenance in CI

- **GitHub Agentic Workflows** (`github/gh-aw`, MIT): technical preview from February 2026, with a
  changelog announcing general availability in October 2026 that couldn't be read. Engines include
  Copilot, Claude and Codex. The agent runs read-only and its writes go through **safe outputs**,
  buffered and checked before they are applied. Cost controls: `stop-after`, step timeouts,
  `max-turns`, and fuzzy schedules (`daily around 14:00`) that spread load [B33, B34].
- **Claude Code GitHub Action** (MIT): `--max-turns` and `--model`, and targeted commands to control
  cost [B35].
- **Copilot code review** moved to usage-based billing in 2026, with GitHub estimating about $0.25,
  $1.50 and $10 per review for its three depth levels, and organization spending limits [B36]. Other
  review products price per seat with included review counts (third-party figures) [B37]. Priced
  depth levels are themselves an admission that review depth is a budget choice.
- **Deterministic first, model second, in static analysis.** IRIS has a model infer taint
  specifications and CodeQL do the analysis, finding 55 vulnerabilities to CodeQL's 27 with a lower
  false-discovery rate [B38]. Model adjudication of SAST alarms reports F1 of 0.91–0.96 (ZeroFalse)
  and removed 94–98% of false positives on 433 real alarms (Tencent) [B39, B40]; agent frameworks for
  triage differ widely in compute cost [B41].

### B.6 Evidence and provenance formats

| Format | Useful for | Gap |
|---|---|---|
| SARIF 2.1.0 | Findings as results with `rank`, `baselineState`, `suppressions` (waivers), level and assessor in `properties` [B42] | No standard property for who judged at which level |
| in-toto attestations and SLSA | An assessment as a custom predicate over subject digests [B43] | Subject digests should be full SHA-256; Seikika's subject hash is 12 hex characters |
| OpenTelemetry GenAI conventions | `gen_ai.usage.input_tokens` and `output_tokens`; a `gen_ai.evaluation.result` event; still in Development status [B44] | Attribute set for evaluations unconfirmed |
| Agent Skills specification | `metadata` for a level hint; `skills-ref` validates [B45] | |
| MCP | Seikika already serves `/mcp`; the brief and the plan can be tools any harness calls | |

### B.7 Sampling, audit and statistics

- **Prediction-powered inference** (Angelopoulos et al., *Science* 2023; PPI++; `ppi_py`, MIT)
  [B46, B47], as given in §3.11. A worked example: 400 skills, 40 audited. The cheap assessor passes
  80% overall and 85% of the audited ones, where the audit passes 75%; the rectifier is 0.10, which
  needs at least 4 disagreements among the 40, so the estimate is 70%. With 6 disagreements the
  interval is about ±0.12, against ±0.13 from the audits alone: a small gain. Fewer disagreements
  narrow it (a cheap assessor with a 5-point bias and 2 disagreements gives about ±0.08). **The cheap
  assessor's quality is what buys precision.** The formula is asymptotic and assumes a uniform random
  audit sample; a stratified draw needs inverse-probability weights. (Corrected after review: an
  earlier version paired the 0.10 rectifier with 2 disagreements, which is impossible.)
- **Confidence-driven inference** (Gligorić et al., NAACL 2025) uses the judge's confidence to choose
  which items get gold labels, cutting the labels needed by over 25% while staying no worse than
  labels alone [B48]. The hash-drawn sample of §3.6 could be stratified the same way, keeping the
  known inclusion probabilities PPI needs.
- **Evaluation on a budget.** tinyBenchmarks uses item response theory to choose 100 items that
  estimate a full benchmark within about 2% [B49]: a small, discriminating calibration set can
  qualify an assessor id cheaply, if its cases separate assessors rather than being easy passes.

### B.8 Gaps nobody fills off the shelf

1. A declarative per-assessment policy of level, effort, cadence, audit sampling, escalation and
   earned-trust switching (§3.13).
2. Calibration per assessor id and aggregate estimates computed from the same records.
3. A provenance record for judged verdicts: level, assessor, audit status, cost, and the sample it
   belongs to.
4. Staleness-aware re-judging: deciding cheaply whether a change needs a re-judge at all, and at
   which level.
5. A budget ledger per criterion and scorecard: existing caps cover a run, not the cost of keeping a
   standard's evidence fresh.

**Prior art found in review, and why it doesn't fill the gap.** These were seen by the reviewer as
search excerpts only (arXiv and langfuse.com were unreachable), so they are leads to read, not
verified claims:

| Prior art | What it does | Gap |
|---|---|---|
| Langfuse evaluator rules (changelog, August 2026) | Filters, a sampling rate, a judge model, a cost estimate, deterministic sampling | Per trace, not per repository entity; a hosted server |
| Braintrust online scoring | Sampled scoring with spend limits | SaaS; per log, not per entity |
| Anytime-valid auditing of LLM judges (arXiv 2611.30742; "Who Drifted", 2606.15474; E-valuator, 2512.03109) | Sequential tests and confidence sequences for judge drift | Statistics, which §3.6 should adopt; no entity model |
| Sample-size design for LLM plus human ratings (arXiv 2605.16354) | How many human labels a mixed design needs | Statistics for §6's power check |
| Risk-tiered review with sampled human audit and suspension on incident (Meta RADAR, arXiv 2605.30208; posts by Vercel, Intercom, Rootly) | Industry programs close to this proposal's shape | Internal, not reusable tools |

## Sources

### Seikika

- [assessment-trust.md](./assessment-trust.md), [pr-assessments.md](./pr-assessments.md),
  [writing-assessments.md](./writing-assessments.md), [campaigns.md](./campaigns.md),
  [dx-benchmarks.md](./dx-benchmarks.md), [seikika-and-tools.md](./seikika-and-tools.md)
- [The clean-room assessment design](../clean-room-assessments.md) §3.5 (rotation, spot audits,
  canary re-runs)
- [Agentic assessment audit](../audits/agentic-assessments-2026-11-26.md) and
  [assessment improvement retrospective](../audits/assessment-improvement-2026-11-28.md)
- D79 ([D01M7WHQA9G0000000000000000](../decisions/D01M7WHQA9G0000000000000000.md)),
  [D01M8VWHQNYQF2KWY07D1WS0X6V](../decisions/D01M8VWHQNYQF2KWY07D1WS0X6V.md),
  [D01M92BWVM0DGQ2WAM3F7CZGK53](../decisions/D01M92BWVM0DGQ2WAM3F7CZGK53.md)
- `.seikika/assessments/` (verdict counts in §2.3, counted with a short script on 2026-12-05)

### A. Industrial practice

1. Yokogawa / Control Engineering, Implementing alarm management per ANSI/ISA-18.2. https://www.yokogawa.com/us/library/resources/media-publications/implementing-alarm-management-per-the-ansi-isa-182-standard-control-engineering/
2. Emerson, Alarm management by numbers. https://d1-live.emerson.com/documents/automation/article-alarm-management-by-numbers-deltav-en-38292.pdf
3. Honeywell ASM Consortium, Achieving effective alarm system performance (2005). https://process.honeywell.com/content/dam/process/en/documents/document-lists/doc_asm-consortium/white-papers/February%2028%202005%20-%20Acheiving%20Effective%20Alarm%20System%20Performance%20Benchmarking.pdf
4. UK HSE, The explosion and fires at the Texaco Refinery, Milford Haven, 24 July 1994. https://www.hse.gov.uk/comah/sragtech/casetexaco94.htm
5. UK HSE, Why is alarm management an issue? https://www.hse.gov.uk/humanfactors/topics/alarm-management.htm
6. Process Engineering, Managing alarms to eliminate overload. https://processengineering.co.uk/article/1270106/managing-alarms-to-eliminate-overload
7. The Joint Commission, Sentinel Event Alert 50 (2013). https://jointcommission.org/sea_issue_50
8. sqconline, Switching rules (MIL-STD-105E, Z1.4) and (ISO 2859-1). https://www.sqconline.com/switching-rules-mil-std-105e-z14 ; https://www.sqconline.com/switching-rules-iso-2859-1
9. MIL-STD-105E. https://apps.dtic.mil/sti/tr/pdf/ADA284013.pdf
10. ASQ, ANSI/ASQ Z1.4-2003 (R2018). https://asq.org/quality-press/display-item?item=T1164
11. ISO 2859-3:2005, Skip-lot sampling procedures. https://www.iso.org/standard/34684.html
12. AIAG CQI-8 Layered Process Audits, preview. https://webstore.ansi.org/preview-pages/AIAG/preview_AIAG+CQI-8-2005.pdf
13. Ease.io, Core principles of the CQI-8 guideline (secondary). https://www.ease.io/blog/core-principles-of-the-cqi-8-layered-process-audit-guideline/
14. US DOE, DOE-HDBK-1028-2009 Human Performance Improvement Handbook (landing page). https://www.energy.gov/node/4857478
15. DOE-STD-1036-93 excerpt on independent and concurrent verification. https://nuclearpowerradiation.tpub.com/s1036cn1/Discussion-S1036Cn10017-17.htm
16. 14 CFR 121.371. https://www.law.cornell.edu/cfr/text/14/121.371
17. 14 CFR 121.369. https://www.ecfr.gov/current/title-14/chapter-I/subchapter-G/part-121/subpart-L/section-121.369
18. FAA, DOT/FAA/AM-22/01, Failure to follow procedures in aviation maintenance. https://libraryonline.erau.edu/online-full-text/faa-aviation-medicine-reports/AM22-01.pdf
19. 10 CFR 50.65. https://www.law.cornell.edu/cfr/text/10/50.65
20. NRC, Operating reactor maintenance effectiveness. https://www.nrc.gov/facilities-safety/operating-reactors/reactor-safety-information-topics/operating-reactor-maintenance-effectiveness
21. NRC Regulatory Guide 1.160. https://www.nrc.gov/docs/ML0037/ML003739233.pdf
22. NRC IP 71152, Problem Identification and Resolution (2026 revision). https://www.nrc.gov/docs/ML2623/ML26231A398.pdf
23. NEI 08-02, corrective action program guidance. https://www.nrc.gov/docs/ML0911/ML091170599.pdf
24. NRC inspection report, Cooper Nuclear Station PI&R (2017). https://www.nrc.gov/docs/ML1721/ML17219A742.pdf
25. IAEA-TECDOC-1581. https://www-pub.iaea.org/MTCD/Publications/PDF/TE_1581_web.pdf
26. NRC, Generic Issue 175: shift staffing. https://www.nrc.gov/sr0933/section-3-new-generic-issues/issue-175-nuclear-power-plant-shift-staffing
27. Nowlan & Heap, *Reliability-Centered Maintenance* (1978). https://apps.dtic.mil/sti/pdfs/ADA066579.pdf
28. SAE JA1011_202411. https://saemobilus.sae.org/standards/ja1011_202411-evaluation-criteria-reliability-centered-maintenance-rcm-processes
29. ReliabilityWeb, RCM on-condition task interval determination. https://reliabilityweb.com/articles/entry/rcm-on-condition-task-interval-determination
30. ReliaSoft Hotwire 76, On-condition maintenance using the P-F interval. https://help.reliasoft.com/articles/content/hotwire/issue76/hottopics76.htm
31. Bentley APM, Calculating a failure-finding interval. https://help-apm.bentley.com/7/en/eam/RCM_Creating_Calculating_FFI.html
32. ISO 17359:2018 preview. https://webstore.ansi.org/preview-pages/ISO/preview_ISO+17359-2018.pdf
33. ISO 13374-2:2007 preview. https://webstore.ansi.org/preview-pages/ISO/preview_ISO+13374-2-2007.pdf
34. ISO 9712:2021 preview. https://webstore.ansi.org/preview-pages/ISO/preview_ISO+9712-2021.pdf
35. LANL Engineering Standards, NDE personnel qualification. https://engstandards.lanl.gov/esm/welding/vol6/Ch13-6-02-Att1.pdf
36. ISO 18436-2:2014. https://www.iso.org/standard/50447.html ; O*NET summary: https://online.onetcenter.org/link/certinfo/7304-B
37. AIAG & VDA FMEA Handbook (2019). https://aiag.org/FMEA
38. Action Priority in new FMEA as factor for resources management. https://eprints.uklo.edu.mk/id/eprint/6566/1/Action%20Priority%20in%20new%20FMEA%20as%20factor%20for%20Resources%20Management%20in%20Risk%20Reduction.pdf
39. DNV, 3rd edition of the API RP 581 RBI standard. https://www.dnv.com/siteassets/images/pdf-documents/synergi-plant---3rd-edition-of-the-api-rp-581-rbi-standard-and-application-within-the-french-process-industries---esope---whitepaper.pdf
40. SKYbrary, MSG-3. https://www.skybrary.aero/index.php/Maintenance_Steering_Group-3_(MSG-3)
41. Wikipedia, Aircraft maintenance checks (orientation only). https://en.wikipedia.org/wiki/Aircraft_maintenance_checks
42. IIA, Global Internal Audit Standards (2024). https://www.theiia.org/globalassets/site/standards/globalinternalauditstandards_2024january9_printable.pdf
43. IIA, Developing a risk-based internal audit plan. https://www.theiia.org/globalassets/site/content/guidance/recommended/supplemental/practice-guides/developing-a-risk-based-internal-audit-plan/gpg_developing_a_risk-based_ia_plan.pdf
44. KPMG, Global Internal Audit Standards summary. https://kpmg.com/us/en/articles/2024/global-internal-audit-standards.html
45. Quality Magazine, ISO 9001 internal quality system audits. https://www.qualitymag.com/articles/90771-management-iso-9001---internal-quality-system-audits
46. PCAOB AS 2315, Audit Sampling. https://pcaobus.org/oversight/standards/auditing-standards/details/AS2315
47. Taylor & Potts (2008), Computer aids and human second reading in screening mammography. https://discovery-pp.ucl.ac.uk/id/eprint/5173
48. Taylor-Phillips & Stinton (2020), double reading in breast screening. https://pmc.ncbi.nlm.nih.gov/articles/PMC7055445
49. Western Electric rules (orientation) and Analyse-it, Shewhart control chart rules. https://en.wikipedia.org/wiki/Western_Electric_rules ; https://analyse-it.com/docs/user-guide/process-control/shewhart-control-chart-rules
50. Toyota, Toyota Production System. https://global.toyota/en/company/vision-and-philosophy/production-system/
51. Toyota UK Magazine, Andon. https://mag.toyota.co.uk/andon-toyota-production-system/
52. Industry Forum, Autonomous Maintenance. https://industryforum.co.uk/wp-content/uploads/2020/12/Autonomous-Maintenance1.pdf
53. Tajiri & Gotoh, *Autonomous Maintenance in Seven Steps* (not read). https://www.routledge.com/products/9781563272196
54. Palmer, Facts about maintenance wrench time. https://reliableplant.com/Read/32402/facts-about-maintenance-wrench-time
55. Reliable Magazine, Wrench time benchmarks (secondary). https://reliamag.com/topics/guides/wrench-time-benchmarks-typical-good-and-world-class-rates
56. ReliabilityWeb, Backlog tip (secondary). https://reliabilityweb.com/tips/article/backlog
57. Assetivity, PM cost reduction (secondary). https://ftp.assetivity.com.au/articles/PMCostReduction.pdf
58. Vaughan, *The Challenger Launch Decision* (1996). https://www.press.uchicago.edu/ucp/books/book/chicago/C/bo22781921.html
59. Moubray, *Reliability-Centred Maintenance (RCM II)*, 2nd ed. (1997) (not read).
60. Nakajima, *Introduction to TPM* (1988) (not read).
61. Strathern (1997), "Improving ratings": audit in the British University system, *European Review* 5(3) (not read).

### B. Tiered model judgement

1. Dekoninck et al., A unified approach to routing and cascading for LLMs (ICML 2025). https://arxiv.org/abs/2410.10347
2. Smart model routing for order-of-magnitude LLM cost reduction (summarizes FrugalGPT). https://arxiv.org/pdf/2611.15911
3. RouteLLM. https://github.com/lm-sys/RouteLLM ; https://arxiv.org/abs/2406.18665
4. Verga et al., Replacing judges with juries (PoLL). https://arxiv.org/abs/2404.18796
5. AutoMix (NeurIPS 2024). https://arxiv.org/abs/2310.12963
6. Mixture-of-Agents. https://github.com/togethercomputer/moa ; https://arxiv.org/abs/2406.04692
7. Jung et al., Trust or Escalate (ICLR 2025). https://arxiv.org/abs/2407.18370
8. Sheng et al., Interval evaluations with conformal prediction (EMNLP 2025). https://arxiv.org/abs/2509.18658
9. SCOPE: selective conformal optimized pairwise LLM judging. https://arxiv.org/abs/2602.13110
10. Moslem, Dynamic model routing and cascading survey (2026). https://arxiv.org/abs/2603.04445
11. Thakur et al., Judging the judges. https://arxiv.org/abs/2406.12624
12. Rankers, judges, and assistants. https://arxiv.org/abs/2503.19092
13. Zhuge et al., Agent-as-a-Judge. https://arxiv.org/abs/2410.10934
14. Shi et al., A systematic study of position bias. https://arxiv.org/abs/2406.07791
15. Are LLM evaluators really narcissists? (2026). https://arxiv.org/abs/2601.22548
16. Semgrep Assistant agreement and triage posts (vendor). https://semgrep.dev/blog/2025/building-an-appsec-ai-that-security-researchers-agree-with-96-of-the-time/
17. Claude Code, Test plugins with evals. https://code.claude.com/docs/en/plugin-evals.md
18. CheckEval. https://arxiv.org/abs/2403.18771
19. TICK. https://arxiv.org/abs/2410.03608
20. RocketEval (ICLR 2025). https://arxiv.org/abs/2503.05142 ; https://github.com/Joinn99/RocketEval-ICLR
21. Anthropic pricing. https://platform.claude.com/docs/en/about-claude/pricing.md
22. Anthropic, Optimizing for cost and intelligence. https://platform.claude.com/docs/en/about-claude/models/optimizing-for-cost-and-intelligence.md
23. Anthropic, The advisor strategy (2026). https://claude.com/blog/the-advisor-strategy
24. Claude Code subagents. https://code.claude.com/docs/en/sub-agents.md
25. Code-review plugin source. https://github.com/anthropics/claude-plugins-official/blob/main/plugins/code-review/commands/code-review.md
26. OpenAI pricing (official, not fetched). https://developers.openai.com/api/docs/pricing
27. Gemini pricing (official, not fetched). https://ai.google.dev/gemini-api/docs/pricing
28. Licences read from each repository's LICENSE file (Inspect AI, promptfoo, DeepEval, Ragas, OpenAI Evals, Phoenix, gh-aw, PR-Agent, RouteLLM, ppi_py, claude-code-action, tinyBenchmarks, autoevals).
29. Inspect AI, multiple scorers and `cascade()`. https://github.com/UKGovernmentBEIS/inspect_ai/blob/main/docs/multiple-scorers.qmd
30. Inspect AI, caching. https://github.com/UKGovernmentBEIS/inspect_ai/blob/main/docs/caching.qmd
31. OpenAI graders. https://developers.openai.com/api/docs/guides/graders
32. LangSmith online evaluations and annotation queues. https://docs.langchain.com/langsmith/online-evaluations ; https://docs.langchain.com/langsmith/annotation-queues
33. GitHub Agentic Workflows changelog and security architecture. https://github.blog/changelog/2026-02-13-github-agentic-workflows-are-now-in-technical-preview/ ; https://github.blog/2026/03/09/under-the-hood-security-architecture-of-github-agentic-workflows/
34. gh-aw reference: frontmatter, schedules, safe outputs (not reachable; from search excerpts). https://github.github.com/gh-aw/reference/frontmatter/
35. Claude Code GitHub Actions. https://code.claude.com/docs/en/github-actions
36. GitHub Copilot usage-based billing and code review billing controls. https://github.blog/changelog/2026/04/27/github-copilot-is-moving-to-usage-based-billing/ ; https://github.blog/changelog/2026-10-08-copilot-code-review-new-organization-billing-options-and-controls
37. AI code review pricing compared (third-party). https://toolradar.com/guides/ai-code-review-pricing-compared
38. IRIS. https://arxiv.org/abs/2405.17238 ; https://github.com/iris-sast/iris
39. ZeroFalse. https://arxiv.org/abs/2510.02534
40. Reducing false positives in static bug detection with LLMs. https://arxiv.org/abs/2601.18844
41. Sifting the noise. https://arxiv.org/abs/2601.22952
42. SARIF 2.1.0 errata 01. https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/sarif-v2.1.0-errata01.html
43. in-toto attestation framework and new predicate guidelines. https://github.com/in-toto/attestation
44. OpenTelemetry GenAI semantic conventions. https://opentelemetry.io/docs/specs/semconv/gen-ai/
45. Agent Skills specification. https://agentskills.io/specification
46. Angelopoulos et al., Prediction-powered inference. https://arxiv.org/abs/2301.09633 ; https://github.com/aangelopoulos/ppi_py
47. PPI++. https://arxiv.org/abs/2311.01453
48. Gligorić et al., Can unconfident LLM annotations be used for confident conclusions? (NAACL 2025). https://arxiv.org/abs/2408.15204
49. tinyBenchmarks. https://arxiv.org/abs/2402.14992
