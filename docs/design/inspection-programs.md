# Inspection programs: spending agent judgement the way plants spend expert time

*Status: proposal and research record, 2026-12-05. Nothing here is decided or built. It extends
[assessment-trust.md](./assessment-trust.md), whose §7 set aside "rotation, spot audits, canary
re-runs, cost per case" because they need a scheduler that runs assessors. This document says how
Seikika can plan that work without running a model itself (D79,
[D01M7WHQA9G0000000000000000](../decisions/D01M7WHQA9G0000000000000000.md)). It is about the box
([seikika-and-tools.md](./seikika-and-tools.md)): what judgement to buy, from which level of
assessor, how often, and what to remember about it. The assessors and harnesses are tools, and are
adopted. It serves the maintainer SDLC first, proven on Seikika for Seikika, and its record shapes
are the ones the operator SDLC would get. Appendices A and B are the research it rests on and are
kept as a reference for later iterations.*

---

## 1. Conclusion

**Treat agent judgement as an inspection program, not a review queue. Build the program's policy
and memory into the assessment framework; keep execution in adopted harnesses; build no model
router or eval runner of our own.**

Heavily automated plants still spend expert human time, but they never spend it uniformly. They
put sensors and interlocks everywhere, send cheap trained eyes on frequent rounds with short
checklists, have technicians act on what the rounds find, sample the technicians' work from the
layer above, and reserve their scarcest experts for three things: designing the inspection program,
judging the highest-consequence equipment, and finding causes when the program fails (Appendix A).
Seikika's assessments today do the opposite. Every committed assessment came from a frontier-class
model, every subject gets the same full rubric, and reviews of assessments were run on all of them
rather than a sample (§2.3).

| Plant practice | What it becomes here | § |
|---|---|---|
| Sensors and interlocks first; inspect only what instruments can't see | Measured rules stay first; a criterion exists only where no check can decide | 3.1 |
| Certification levels (NDT Level I/II/III), per method | Assessor **levels** per rubric, earned in calibration; a level is a model and an effort, not a model name | 3.2 |
| Rounds, technician work, layered audits, turnarounds, root cause | Five **work types**: patrol, routine assessment, layered audit, deep audit, adjudication | 3.3 |
| Effort follows consequence × likelihood (RCM, risk-based inspection) | Each rubric (and each high-stakes subject) carries a **consequence class**; likelihood comes from change rate, yield and drift | 3.4 |
| Operator checklists of yes/no observations | Criteria gain **checks**: binary questions a cheap model can answer from the brief | 3.5 |
| Acceptance-sampling switching rules (normal, tightened, reduced) | **Earned trust**: the audit rate of each level moves with its measured agreement | 3.6 |
| Independent verification reserved for high-consequence steps | **Independence** required by consequence class, not everywhere | 3.7 |
| Alarm rate budgets and rationalization | A **findings budget** per owner; a criterion that fails most of its population is a standing alarm, routed to its rubric's owner | 3.8 |
| Planners kit the job so craft time goes into the work | Deterministic **briefs as kits**; measure how much of a run's spend went into judging | 3.9 |
| Backlog in crew-weeks; deferral is a decision | A **period budget** per level; the planner fills it by priority and records every deferral | 3.9 |
| PM optimization; install a sensor once a failure mode is understood | **Push-down**: stable checks move to a cheaper level, then to a measured rule | 3.10 |
| Statistical estimates from samples | **Prediction-powered estimates**: many cheap labels plus a few audited ones give campaign numbers with honest intervals | 3.11 |

**Recommendation on what to build (§5).**

| Option | Verdict | Why |
|---|---|---|
| Build into the assessment framework (the box) | **Yes, for policy and memory**: the inspection policy in the manifest, `assess plan` work orders, sampling, switching state, budgets and estimates | They need what only the box has: subject hashes, rubric revisions, findings, calibration and history. No framework found has an entity/rubric/finding model to hang them on (Appendix B) |
| Build a generic tool everyone could use | **Not yet**; ship thin fittings (adapter scripts, skills, subagent definitions) | The general parts (a switching-rule state machine, hash sampling, a PPI estimate) are small and well known; a standalone tool would be a statistics library without the memory that makes it useful. Reconsider when a second consumer outside Seikika asks for them |
| Adopt existing frameworks and build nothing | **Adopt for execution**: harnesses with per-agent model choice, scheduled agent workflows, eval runners for calibration runs, GenAI telemetry conventions | Routing and eval tools optimize one query or one test suite at a time; none provides a per-assessment program of level, cadence, sampling and escalation with earned-trust switching (Appendix B, gaps) |

**On cheaper models for cheaper assessments: yes, but as the second lever, not the first.** The
evidence (Appendix B) supports a cheap model applying a checklist that a strong model wrote, with
escalation on low confidence and an audited sample from above. It does not support a cheap model
answering the same open questions a frontier model answers: the vendor's own measurements show
cheaper subagents saving about a third of the cost and losing about four points of pass rate, and
recommend tuning one model's effort, with failures re-run at higher effort, before adding a second
model. So a level is a model *and* an effort (§3.2), the first rung of any ladder is the same model
at lower effort, and the cheapest models get the narrowest work: binary checks, gates and patrol.

The claim that cheaper assessors can carry routine judgement is not yet shown for Seikika's
rubrics. §6 pre-registers the benchmark that would show it, and nothing here should let a cheap
assessor sign a verdict of record before that benchmark passes.

## 2. The problem in Seikika's own numbers

### 2.1 What exists

The assessment framework already has most of the instruments a program needs. What it lacks is the
program: who looks at what, how often, and when to look harder.

| Instrument | Where | Plant equivalent |
|---|---|---|
| Measured rules, the ratchet, guards | scorecards, `results.json`, `.seikika/guards/` | Sensors, interlocks, alarms |
| `assess brief` packets with facts and a subject hash | `crates/seikika-api/src/assess.rs` | The planner's job kit |
| Staleness by subject and rubric hash | `assess check` | Inspection due dates |
| Findings with ids, owners, `since` and closure rules | [assessment-trust.md §5](./assessment-trust.md) | Work orders from inspections |
| Calibration cases, AC1 agreement, fail recall, stability | [assessment-trust.md §6](./assessment-trust.md) | Inspector certification exams |
| Assessor ids (`name/model@version#config`) | `assessorId` | The certified inspector's card |
| Release preflight re-assessing stale entities in one batch | [D01M8VWHQNYQF2KWY07D1WS0X6V](../decisions/D01M8VWHQNYQF2KWY07D1WS0X6V.md) | A scheduled turnaround |
| PR plan, admission limits, cycle caps, delegate adapters | [pr-assessments.md](./pr-assessments.md) | Work admission and permits |
| Campaigns over scorecards | [campaigns.md](./campaigns.md) | The remediation programme after an audit |

### 2.2 What the audits asked for

Two audits of the assessment system asked for exactly the missing program.
[agentic-assessments-2026-11-26](../audits/agentic-assessments-2026-11-26.md): "Give Seikika
responsibility for deciding what needs review, what evidence is sufficient, and when another run
is worth paying for." The [improvement retrospective](../audits/assessment-improvement-2026-11-28.md)
named "an incremental, reason-coded freshness queue" and "a practical way to route reviews to
independent reviewers" as the main changes to prioritize. The first audit's snapshot found 176
fresh, 565 stale and 8 missing rubric/subject pairs, 370 of the stale ones reviews of assessments.

### 2.3 What the committed assessments show

Counted from `.seikika/assessments/` on this branch (134 assessment files, 596 verdicts):

| Fact | Value | What a maintenance planner would read into it |
|---|---|---|
| Assessor class | Every assessment that names a model names a frontier-class model; the rest name a harness only | Only the most expensive inspectors are on the floor |
| Verdict mix | 374 pass (63%), 192 fail (32%), 30 unsure (5%) | Most looks find nothing: the case for cheap first looks |
| Criteria that never failed | `testing-contract-quality` (33 of 33 pass), `rubric-quality` `fails-when-it-should` and `right-grain` (8 of 8 each), `scorecard-quality` `one-concern` (57 of 60) | Low-yield inspection points: candidates for reduced sampling, a cheaper level, or a measured rule (§3.10) |
| Criteria that fail most subjects | `scorecard-quality` `no-obvious-gap` fails 48 of 60; `rubric-quality` `answerable` and `stable-subject` fail 6 of 8 | Standing alarms: one cause in the standard or rubric, not 48 owner problems (§3.8) |
| `unsure` clusters | `crate-design` `tests-match-risk` (4 of 20), `sdlc-stage-quality` `fast-feedback` (4 of 27) | Where the brief lacks evidence; a kitting problem before a model problem (§3.9) |

These are verdicts from frontier assessors, not gold labels. They describe where the effort went,
not whether it was right.

## 3. Design

### 3.1 Measured first, judged only where nothing can measure

This is already the rule (guards' `measured` before `judged`; D79's "a criterion is a question a
deterministic check can't answer"). A plant's version is blunt: you don't send a person to read a
gauge a sensor could read, and once a failure mode is understood you install the sensor or the
poka-yoke instead of inspecting for it (Appendix A, §A.9, §A.11). The program below only
schedules the remaining judgement, and §3.10 keeps pushing work back down to measured rules.

### 3.2 Levels are qualifications, not models

A **level** is what an assessor is certified to do for one rubric. It is earned the way the
existing calibration already qualifies an assessor id, with bars per level. It is modelled on NDT
certification (ISO 9712, ASNT SNT-TC-1A), where certification is per method: a Level II in
ultrasonics is not a Level II in radiography (§A.6).

| Level | Plant analogue | May do | Typical assessor | Qualified by |
|---|---|---|---|---|
| **L0** | Sensors, interlocks, SPC | Measured rules | A tool or connector | Rule fixtures (`seikika test`) |
| **L1** | Operator on rounds; NDT Level I | Answer a rubric's **checks** (§3.5) from the brief: normal, abnormal, can't tell. Never signs a verdict, never closes a finding | The cheapest model that meets the L1 bars | L1 bars on the calibration cases' checks: high abnormal-recall, abstention allowed |
| **L2** | Technician; NDT Level II | The verdict of record for the rubric's routine subjects; act on L1 escalations | A mid-tier model, or a frontier one until a mid-tier one qualifies | The existing bars (agreement, fail recall, stability) |
| **L3** | Reliability engineer, specialist; NDT Level III | Design the program (§3.4–3.5), audit L2, adjudicate disagreements, judge high-consequence subjects, find causes | A frontier model, with the owner | L2 bars plus adjudication cases (cases where L2 assessors disagree) |
| **Owner** | Plant manager, responsible engineer | Accept risk (waivers, `needs_owner_decision`), label gold cases, approve consequence classes | A person | Ownership in the catalog |

**A level is a model and an effort.** The vendor guidance found in Appendix B (§B.3) is to tune one
model's effort before adding a second model: in its own measurements, one model at low effort with
failures re-run at high effort beat running everything at high effort on cost, while handing
subtasks to the smallest model cut cost by about a third and lost about four points of pass rate.
Prompt caches are also tied to one model, so a cross-model ladder gives up cache reuse. So the first
rung of any ladder is the same assessor at a lower effort, re-run at a higher one when a failure
signal fires (`unsure`, a quote that doesn't hold, an `abnormal` check). A cheaper model is a second
rung that has to earn its place in the benchmark (§6).

Two properties follow and both matter:

- **A frontier model can work at L1, but shouldn't.** The level says what the work needs. The
  planner asks the harness for "an L1-qualified assessor for `skill-quality`", and the harness picks
  the cheapest assessor id it has that is qualified, using its measured cost (§3.9).
- **A cheap model can't sign at L2 until it qualifies.** Qualification is already per assessor id
  and rubric hash, so a new model or harness version qualifies again, as a recertified inspector
  does.

Seikika still calls no model. It records levels and bars, scores committed calibration runs,
and refuses an assessment of record from an assessor id that isn't qualified at the level the
work order required (or reports it, while qualification stays advisory as today).

### 3.3 Five kinds of work

| Work | Plant analogue (Appendix A) | Level | When | Scope | Output | Closes a finding? |
|---|---|---|---|---|---|---|
| **Patrol** | Operator rounds, CLIT, Gemba | L1 | Subjects a change touched; and a scheduled sweep of unchanged subjects whose context drifted | The changed subjects, plus a hash-drawn sample (§3.6) | A **condition report**: per check, normal / abnormal / can't tell, with a quote for abnormal | No. Abnormal or can't-tell escalates to L2 |
| **Routine assessment** | Technician work orders, Level II interpretation | L2 | An escalation, a due criterion, a stale fail, release preflight | One subject, the criteria the work order names | An assessment of record (today's format) | Yes |
| **Layered audit** | Layered process audits (AIAG CQI-8), supervisor spot checks | One level above the work it audits | Every period | A hash-drawn sample of the lower level's recent outputs at the current switching rate (§3.6) | An **audit record**: the blind re-judgement and whether it agrees | No; it moves trust and may reopen a finding |
| **Deep audit** | Turnarounds, aviation C/D checks, annual internal audits | L3 | Release preflight and a fixed calendar period | Breadth: every rubric, every high-consequence subject, a stratified sample of the rest | A remediation backlog, entered as findings and campaigns | Yes |
| **Adjudication and cause** | CAP root-cause evaluation, Level III disposition | L3, then owner | A disagreement, a fail→pass flip on a small diff, a finding that keeps returning, a standing alarm | The cluster, not the instance | A decision: a fixed rubric, a new check, a calibration case, a guard, a measured rule, or a waiver | Yes, through the change it makes |

The **program design** itself is L3 and owner work and is not scheduled by the program: setting
consequence classes, writing checks and calibration cases, reviewing yield, retiring checks. In
plants the most expensive people design the mixed system of people and machines, and spend their
time on the system and on exceptions, not on routine execution (§A.6, §A.11, principle 4 in §A.13).
The LLM-judge literature reaches the same split: a strong model writes the checklist once and a cheap
model applies it many times (§B.2).

Patrol covers something staleness can't. A subject hash changes only when the subject changes.
A design doc that hasn't changed while the code it describes has, a skill whose CLI flags were
renamed elsewhere, a standard whose upstream tool released a new major version: these subjects
"wear" without being touched. A plant schedules rounds for equipment that nobody touched because
equipment degrades in place. The scheduled patrol sweep is for this drift, and its interval should
be shorter than the time from a detectable drift to harm (the P-F interval, §A.5), and by the
plant convention no more than half of it, less for severe consequences. For most repository
subjects that horizon is the next release, so a sweep halfway through a release cycle and the deep
audit at release preflight cover it.

### 3.4 Consequence and likelihood decide interval, level and independence

Risk-based inspection (API 580/581) and RCM (SAE JA1011) set inspection effort from consequence ×
likelihood, not from habit (§A.4). The inspection policy gives each rubric a **consequence class**,
and lets a subject's facts raise it (a reserved kind, a public page, a security workflow). It is set
by L3 work and approved by the owner, like a criticality ranking.

| Consequence | Example subjects | Verdict of record | Independence (§3.7) | Base audit rate | Deep audit |
|---|---|---|---|---|---|
| **Low** | Internal maintainer docs, experiment write-ups | L2, or L1 conditions only (no verdict) | Self | 5% | Sampled |
| **Medium** | Skills, scorecards, crates | L2 | Peer | 10% | Sampled |
| **High** | Reserved-kind decisions, public docs, release workflows | L3 | Independent | 25% | Every subject |
| **Critical** | Authorization model, supply-chain gates | L3 plus owner decision | Independent and owner | 100% | Every subject |

**Likelihood** is computed, never declared: how often the subject's paths change (git), the
criterion's recent fail rate (yield), whether the last change was agent-authored, and whether the
subject's context drifted (a cited file changed). It orders work within a level's budget and shortens
patrol intervals; it does not lower the level a consequence class requires. That is the lesson of
the 2019 FMEA handbook replacing the multiplied risk priority number with severity-first Action
Priority (§A.4): a multiplied score lets a low likelihood hide a severe consequence, so **severity
has a veto**.

The rates in the table are starting points to be tuned, not findings.

### 3.5 Checks: checklists a cheap assessor can answer

An operator on rounds answers short yes/no observations ("is the seal weeping?"), not "is the pump
healthy?". Research on LLM judges finds the same: decomposing a rubric into binary checklist items
narrows the gap between small and large judges (Appendix B, §B.2). So a criterion may carry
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
| Escalation | Any `abnormal` or `cant-tell` makes the criterion due for L2 on that subject |
| Authority | A condition report never passes a criterion. All-normal leaves the previous verdict standing and is evidence that it still holds; it can let `assess refresh` re-pin when the policy allows |
| Versioning | Checks are part of a criterion's meaning for L1 only; editing them requalifies L1 assessors, not L2 ones |
| Calibration | Each calibration case may expect check answers too, so L1 is qualified on checks, not verdicts |

Checks are also where push-down starts (§3.10): a check that a regular expression could answer is a
measured rule waiting to be written.

### 3.6 Earned trust: switching rules decide how much of a level to audit

Acceptance sampling under ANSI/ASQ Z1.4 (ISO 2859-1) moves a supplier between normal, tightened
and reduced inspection according to recent lot results, and discontinues inspection under the plan
when tightened inspection keeps failing (§A.8). The program applies the same state machine to each
(rubric, level, assessor id) pair, with the higher level's audit as the "lot":

| State | Audit rate | Enter when | Leave when |
|---|---|---|---|
| **Normal** | The consequence class's base rate | Start; or one disagreement in reduced | 2 disagreements in the last 5 audits → tightened; 10 agreements in a row → reduced |
| **Tightened** | 2.5× base, at least 25% | 2 of the last 5 audits disagreed | 5 agreements in a row → normal; 5 disagreements while tightened → suspended |
| **Reduced** | 0.4× base | 10 agreements in a row, and no high-consequence subjects in scope | Any disagreement → normal |
| **Suspended** | The level does no work of record for this rubric | Tightened without recovery | Requalification in calibration |

The counts mirror Z1.4 and ISO 2859-1 (two of five lots rejected to tighten, five accepted to
relax, ten for reduced, one rejection to leave reduced, discontinuation after five lots not accepted
on tightened; §A.8). The rates are illustrative and are tuning parameters. The same shape is the
NRC Maintenance Rule's move of a degraded system from (a)(2) to (a)(1), where it gets goals and
closer monitoring until it meets them (§A.10): a suspended level returns only through a stated exit
criterion, requalification.

**An `all normal` patrol settles a subject, so it is the answer to audit.** Inspect AI's `cascade()`
scorer warns that earlier scorers "should not be prone to false positives" (§B.4), because what they
settle is never looked at again. L1's bar is therefore abnormal-recall, and the audit sample is drawn
from L1's `normal` answers first.

**Disagreement is asymmetric.** A lower level that said normal or pass where the auditor found a
fail missed a defect: that counts toward tightening. A lower level that escalated what the auditor
passed raised a false alarm: that counts toward the findings budget (§3.8), not toward distrust.
This is how plants treat missed defects and nuisance alarms differently.

**Samples are drawn by hash, not by choice.** An item is audited when
`H(salt ‖ rubric ‖ subject ‖ subjectHash) / 2^64 < rate`. The salt is fixed after the work it audits
(the release tag, or the merge commit of the period's last change), so an author can't know which
subjects will be audited when writing them, and anyone can recompute which were. Assessment-trust's
clean-room source proposed spot audits "sampled with probability ∝ risk tier"; this makes them
reproducible from git alone.

### 3.7 Independence where consequence needs it

Nuclear human-performance practice distinguishes self-check, peer check, independent verification
and concurrent verification, and requires the more expensive ones only for steps whose error would
be severe or hard to detect (§A.7). Aviation requires a second, separately authorized inspector for
Required Inspection Items only. Seikika's analogue:

| Independence | Means | Required for |
|---|---|---|
| **Self** | The authoring agent's own assessment | Low consequence |
| **Peer** | A different session, any model, briefed from the packet only | Medium |
| **Independent** | A different assessor id from a different model family than any recorded author of the subject's last change, with no shared context | High |
| **Owner** | Independent, then a person's `needs_owner_decision` | Critical |

The nuclear distinction between *concurrent* and *independent* verification is about timing, and it
maps onto Seikika's two moments of review. An irreversible act (a release tag, a published package,
a merged decision) needs its check **before** the act: the PR route's review obligation. A latent
error that can still be caught (a wrong verdict sitting in an assessment file) can be checked
**after**, by a sampled audit. Most assessment work is latent and recoverable, which is why sampling
is enough for it.

**Arbitrate only on disagreement.** Double reading in screening mammography raises detection and
lowers recalls only with arbitration, a third reader called when the first two disagree (§A.7); a
panel of small judges from different model families has beaten a single large judge at a fraction of
the cost (PoLL, §B.1). For medium-consequence criteria, two L1 or L2 looks from different families
with an L3 arbiter on disagreement is an alternative to one L3 look, to be measured in §6.

The existing rule that a review of an assessment needs a different assessor becomes the peer level,
applied where the class needs it instead of everywhere.

### 3.8 Findings are alarms: budget them and rationalize them

Alarm-management standards (ISA-18.2, EEMUA 191) set a target alarm rate an operator can actually
respond to, define floods, and require every alarm to be rationalized: a cause, a consequence, a
response and a priority (§A.9). Findings are Seikika's alarms, and two of the plant failure modes are
already visible in §2.3:

- **Standing alarms.** A criterion that fails most of its population (`no-obvious-gap`, 48 of 60) is
  not 48 owners' problems. When a criterion's fail rate in a population passes a threshold, the
  planner opens one **systemic finding** on the rubric or standard, owned by its author, routes it to
  L3 adjudication, and suppresses per-subject escalation for that criterion until it is resolved.
- **Nuisance alarms.** Escalations that L2 passes are tracked per check. A check whose escalations are
  mostly passed is rewritten or retired in program review, like a rationalized nuisance alarm.
- **Floods.** A per-owner budget of new findings per period. Above it, the planner defers the
  lowest-priority work orders with a recorded reason rather than burying the owner, the way alarm
  shelving and flood suppression work in a control room.

Every finding has a disposition path, as every condition report does in a nuclear corrective-action
program: fix and trend (L2), apparent cause (L2), or root cause (L3), chosen by consequence
(§A.10).

### 3.9 Budgets, kits and wrench time

**Kitting.** Planner-scheduler practice exists because craft time spent finding parts and
information is lost; wrench time, the hands-on share of a technician's day, is typically 25–35%
(§A.11). The brief is the kit. The more of the evidence the deterministic packet carries
(quotes, the diff, check outputs, cited sections), the more of an expensive model's tokens go into
judging rather than searching. Measure it: the share of a run's input tokens spent on what the packet
named, against tool reads it went looking for. `unsure` clusters (§2.3) are first read as kitting
failures.

**Budgets.** Each level gets a period budget in tokens or currency, set by the owner. Per-token prices differ
by more than an order of magnitude between a vendor's smallest and largest models (forty times on
one vendor's current list), and batch processing halves them again for work that can wait a day
(§B.3), so a patrol sweep or a deep audit that isn't on a PR's critical path should run in batch. `assess plan`
orders work orders by priority (consequence, then likelihood, then the age of an open finding),
fills each level's budget, and lists the rest as `deferred: budget` with their priority. The
backlog is reported in the same units, per level, as maintenance backlog is reported in crew-weeks
(§A.11). Deferral is visible and owned, never silent.

**Metering comes first.** A budget needs usage per run. The PR pilot's adapters already record token
totals where the harness reports them ([pr-assessments.md](./pr-assessments.md)); the assessment
record should carry `assessor.usage` (input, cached input, output, and its source: reported,
estimated or unknown), and Q21 in [questions.md](../questions.md) asks the same for benchmarks.

### 3.10 Push-down: every level tries to make itself unnecessary

RCM and PM optimization remove inspections that never find anything and replace inspection with
design changes where a failure mode is understood (§A.4, §A.11). The program reviews yield each deep
audit:

| Signal | Action |
|---|---|
| A check or criterion has found nothing in many periods, and its audits agree | Lower its audit rate; move its verdict of record down a level |
| A judged criterion's verdicts stop varying for the same facts | Write it as a measured rule (the guards' "candidate for a measured one") |
| A check is answered by string matching every time | Make it a `counts` jig or a rule |
| L1 escalations are mostly passed by L2 | Rewrite or retire the check |
| A criterion keeps returning `unsure` | Fix the brief before buying a bigger model |

### 3.11 Estimates for campaigns from cheap labels

Campaigns count entities that meet a bar. With levels, most subjects will have a cheap label and few
will have an audited one. Prediction-powered inference (Angelopoulos et al., 2023) gives an
unbiased estimate with a valid confidence interval from exactly that (§B.7):

```
θ̂ = mean over all N of f  −  mean over the n audited of (f − Y)
95% interval: θ̂ ± 1.96 · √( Var(f)/N + Var(f − Y)/n )
```

where `f` is the cheap label (1 for pass) and `Y` the audited one. The second term, the rectifier,
removes the cheap assessor's bias as measured on the audit sample. PPI++ weights the cheap term so
that a useless cheap assessor falls back to the audited-only estimate: it is never worse than
ignoring the cheap labels, and how much better depends on how often the two agree. Three limits
matter. It estimates aggregates (a campaign's share, a criterion's pass rate), never one subject's
verdict. The audit sample must be random or of known probability. And when the audits come from a
frontier model, the guarantee is against what that model would say, so the frontier level is in turn
audited against the owner's labels in calibration. The report would show "71% meet `steps-reach-outcome` (95% CI 64–78%,
from 120 L1 conditions and 14 L3 audits)" instead of a count over whatever happened to be assessed
by the expensive tier. The estimate needs the audited sample to be random, which §3.6 provides.

### 3.12 Failure modes the design must resist

| Plant failure mode (§A.12) | Agent version | Defence |
|---|---|---|
| Pencil-whipping: checklists ticked without looking | An L1 assessor answering `normal` without reading | Abnormal answers need quotes; audits are blind and hash-drawn; calibration cases include planted abnormalities |
| Normalization of deviance | Standing fails accepted as background | Systemic findings (§3.8); waivers expire |
| Alarm fatigue | Owners ignoring findings | Findings budget; nuisance-check retirement |
| Audit theatre | Audits that can't fail | Asymmetric disagreement counts; suspended state; owner sees audit agreement in the report |
| Goodhart | Subjects written to the checklist | Checks phrased as reader outcomes; L3 deep audits judge the criterion, not the checks; checks are versioned and rotated |
| The inspector is the author | The agent that wrote the change judges it | Independence by consequence (§3.7) |
| Hidden failure of a protective device (§A.5) | A vendor updates a model behind the same name and an assessor degrades silently | Failure-finding tests: canary re-runs of the calibration cases on a fixed interval and whenever usage telemetry shows a new model version; a miss sets the level to tightened |
| Intake outruns triage (§A.10) | Patrols raise more escalations than L2's budget can answer | Escalations are work orders with priorities; the backlog per level is reported; a sustained backlog lowers patrol sampling before it buries L2 |

### 3.13 The policy, in one place

An illustrative shape, not a schema. It would sit on a rubric beside `calibration`, written by L3
work and approved by the owner:

```yaml
rubrics:
  - name: skill-quality
    kind: Skill
    calibration:
      cases: calibration/skill-quality
      levels:                                  # bars per level; L2 keeps today's bars
        L1: {minAbnormalRecall: 0.95, maxAbstain: 0.3}
        L2: {minAgreement: 0.6, minFailRecall: 0.7, minStability: 0.85}
    inspection:
      consequence: medium                      # raised per subject by facts, e.g. public: true → high
      record: L2                               # the level whose verdict is the verdict of record
      escalateOn: [abnormal, cant-tell, unsure, quote-failed]
      patrol: {on: [change], sweep: {every: release, sample: 0.25}}
      audit: {by: L3, base: 0.10}              # switching state (§3.6) scales it
      independence: peer
      deep: {on: release}
      budget: {L1: 2M, L2: 1M, L3: 400k}       # tokens per period, owner-set
      findings: {perOwnerPerPeriod: 10, standingAlarm: 0.5}
```

Everything Seikika does with it is computed from the manifest, the catalog and git: the plan, the
sample, the switching state, the backlog and the estimates. Nothing in it names a model.

## 4. Where each part lives

The brief asked for a mix of determinism, CLI tools, evidence formats and agent skills. Each part of
the program has one home.

| Part | Deterministic (rules, CI) | CLI, the box | Evidence (records) | Skills and agents | Harness (adopted) |
|---|---|---|---|---|---|
| Measured rules | Yes | `report`, ratchet | `results.json` | | |
| Policy: consequence, levels, rates, budgets | Validated | `validate` | `inspection:` on rubrics in the manifest | `design-inspection` (L3, owner) | |
| Work orders | Computed: same inputs, same plan | `assess plan` (extends the PR plan) | Plan JSON with a reason per item and deferrals | | Reads the plan, runs each order |
| Patrol | | `assess brief --checks` | Condition reports (CI artifacts; only escalations persist) | `patrol` (L1: answer checks, abstain, quote) | Cheap subagents, scheduled workflows |
| Routine assessment | | `assess brief`, `check` | Assessment files, plus `work`, `level`, `usage` | `assess-entity` (L2) | |
| Layered audit | Sampling by hash | `assess plan`, `assess trust` | Audit records naming what they audit | `audit-assessment` (blind re-judgement) | A different model family where independence needs it |
| Switching state | Computed from audit records | `assess trust` | Derived, never hand-edited | | |
| Calibration and levels | | `assess calibrate --level` | Cases with expected checks and verdicts; runs with usage | | Eval runners for running cases at scale |
| Budgets and backlog | | `assess plan --budget` | Usage on records; OpenTelemetry GenAI attributes | | Native caps where the harness has them |
| Estimates | Computed | `report`, campaigns | PPI estimate and interval per criterion | | |
| Adjudication and cause | | `assess findings` | Systemic findings; calibration cases from disputes | `adjudicate` (L3) | |

## 5. Build, generic tool, or adopt

**Build the policy and memory into the assessment framework.** Every part of the program depends on
things only the box knows: which subjects exist and who owns them, subject and rubric hashes,
criterion revisions, finding ids and their history, calibration runs per assessor id. A switching
rule needs a history of audits for this rubric and level; a hash-drawn sample needs subject hashes; a
standing alarm needs the fail rate of a criterion over its population; a budget needs to know which
findings are high-consequence. Outside the box these would be re-derived from scratch. Inside it they
are small additions to records and commands that exist. D79 holds: `assess plan` writes work orders;
something else runs them.

**Don't build a generic tool yet.** The reusable pieces are a state machine, a hash test and a
two-line estimator. Packaged alone they are a statistics library, and libraries for PPI already exist
(Appendix B). The box principle allows a standalone tool when it does work no existing tool does;
here the work that no tool does is the program, and the program is the memory. Ship the execution
side as fittings: an adapter that reads `assess plan` and runs it on a harness (the PR pilot's
`scripts/assessment-codex.py` is the pattern), skills for each level, and subagent definitions that
pin a model tier per level. Reconsider a standalone `inspection` tool when a second consumer outside
Seikika asks for the policy without the catalog, the same test
[writing-assessments.md](./writing-assessments.md) applies to promoting a binding.

**Adopt everything that runs models.** They move faster than Seikika could, and they stay
replaceable behind the plan's JSON contract, which is charter goal 3. None of them provides the
program (§B.8): they decide which model answers one request, or how to grade one test suite, not
which subjects deserve which level of attention this period and how far to trust each level's past
work.

| Adopted piece (§B) | Role in the program | How |
|---|---|---|
| Harness subagents with a per-agent model and effort (Claude Code `model:`, `effort:`, `maxTurns`; Codex `exec`; OpenCode agents) | Run each level | Ship one subagent definition per level in `plugins/`; the adapter maps a level to the assessor ids it has qualified |
| The multi-agent code-review pattern (a cheap gate, a mid-tier summary, frontier search, per-finding verification) | The PR-time shape of patrol → assessment → verification | Inspiration for the PR route's delegate |
| Scheduled agentic workflows (GitHub Agentic Workflows: schedules spread across the day, `stop-after`, timeouts, safe outputs; the Claude Code GitHub Action with `--max-turns`) | Scheduled patrol sweeps and deep audits | Run `assess plan` in the workflow, the harness on its orders, and write results through safe outputs |
| `claude plugin eval` (free graders on every change, judge graders on a schedule, `--judge-model`, `--max-cost-usd`) | Skill evals in `plugins/` | As it is |
| Inspect AI (`cascade()` recording which scorer decided, `multi_scorer()` juries, caching, epochs) | Running calibration cases across many assessor ids | An optional runner whose logs convert to calibration runs; never a dependency |
| Checklist judging (CheckEval, TICK, RocketEval) | The method behind checks (§3.5) | Adopt the method, not code |
| Selective and cascaded evaluation with guarantees (Trust or Escalate) | A calibrated escalation threshold | Inspiration; calibration cases are its calibration set |
| PPI and PPI++ (`ppi_py`) | Campaign estimates (§3.11) | Implement the mean estimator in Rust; a parity test against `ppi_py`, as `validate-parity.py` does for `validate` |
| SARIF, in-toto attestations, OpenTelemetry GenAI usage attributes, Agent Skills `metadata` | Export and telemetry | Seikika's records stay canonical; findings export as SARIF, usage uses the GenAI attribute names, a level hint goes in skill `metadata`. An in-toto predicate needs full digests, not the 12-character subject hash |
| Trained routers (RouteLLM), FrugalGPT, AutoMix, Mixture-of-Agents | — | Not adopted: request-level Python services trained on chat or QA, or (MoA) a design that adds cost |

**Forgoing the build entirely** would leave the two failures the audits found: a queue that treats
all stale pairs alike, and reviews that are either universal or absent. The frontier offers parts,
not the program.

## 6. Prove it before trusting it

The claim "cheap assessors can carry routine judgement at a fraction of the cost without missing
the fails that matter" is a DX Benchmark claim and needs one ([dx-benchmarks.md](./dx-benchmarks.md)).
A proposal for its registration, to go through the
[benchmark authoring skill](../../.agents/skills/author-benchmark/SKILL.md) before any run:

| Item | Proposal |
|---|---|
| Question | On Seikika's rubrics, does a tiered program (L1 checks on every subject, L2 on escalations, L3 on a hash-drawn audit sample) find the fails a frontier-only program finds, for less spend? |
| Arms | (A) frontier-only at high effort, today's practice; (B) the tiered program; (C) a single cheap model on full criteria, no checks (tests whether checks matter); (D) the strongest rival, the vendor's own recommendation: the frontier assessor at low effort, re-run at high effort when `unsure` or a quote check fires (§B.3). Trained routers (§B.1) are not a fair rival: they are trained on chat preferences, not rubric verdicts |
| Corpus | Calibration cases plus held-out subjects with adjudicated labels: two blinded frontier assessors from different families, disagreements resolved by the owner. Reuse `skill-quality`'s cases; add cases for one high-yield rubric (`scorecard-quality`) and one low-yield one (`testing-contract-quality`) |
| Bars (pre-registered) | (B) recalls at least 90% of adjudicated fails that (A) recalls, per rubric; (B) costs at most 40% of (A) in metered tokens; the PPI interval from (B) covers (A)'s pass rate on every criterion; L1 escalates under 40% of subjects that adjudication passes |
| Repetitions | At least three runs per arm, five where the cost hypothesis is registered (protocol 2) |
| Losses published | Including if (C) matches (B), which would mean the checks don't earn their authoring cost, and if (D) matches (B), which would mean a second model isn't worth its place and levels should be efforts of one model |

Until it passes, cheap assessors produce condition reports and audits, never verdicts of record.

### 6.1 Order of work

1. **Meter.** `assessor.usage` on assessments and calibration runs, with its source.
2. **Checks on two rubrics**, one low-yield and one high-yield (§2.3), with calibration cases that
   expect check answers.
3. **`assess plan`** with work types, reasons and deferrals, extending the reason-coded queue the
   retrospective asked for. Release preflight becomes the plan's deep audit.
4. **Sampled audits** replacing universal reviews of assessments, with hash-drawn samples and
   switching state (`assess trust`).
5. **The benchmark** (§6). Only after it, verdicts of record from levels below frontier.
6. **Estimates** in campaigns once audit samples exist.

## 7. Open questions

| Question | Current answer |
|---|---|
| Should condition reports be committed? | No: they are high-volume CI evidence. Only escalations, audit records and assessments of record persist, so git stays the memory of decisions, not of every look |
| Does a level belong to the rubric or to each criterion? | The rubric, until a rubric shows one criterion needing a higher level than the rest; then split the rubric |
| Who sets consequence classes in a federated portal? | The package author proposes; the operator's owner approves, as with waivers |
| Can the planner pick the model? | No. It names a level and lists qualified assessor ids by measured cost; the harness chooses (D79) |
| Is the switching table right? | Unknown. It is Z1.4's shape; its counts and rates are to be tuned on audit history |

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
   severity has a veto.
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
  rating hide a catastrophic severity: **severity needs a veto**.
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
| Normal | Reduced | 10 consecutive lots accepted, steady production, authority approval (Z1.4-2008 uses a switching score with threshold 30 [U]) |
| Reduced | Normal | One lot rejected, or irregular production |
| Tightened | Discontinue | 5 lots not accepted while on tightened (ISO 2859-1) |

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
| 1 | Effort follows consequence × likelihood, and severity has a veto | RBI; RCM; Action Priority; IIA 9.4; ISO 9001 §9.2.2 | High-consequence subjects always get the expensive level, however good the cheap signal looks |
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
times lower cost [B20]. **A strong model writes the rubric once; a cheap model applies it many
times.**

### B.3 Model tiers, prices and vendor guidance

| Fact | Value | Source |
|---|---|---|
| Per-token price spread within one vendor's current family | The smallest model costs a fortieth of the largest frontier model per token (input and output) | [B21] |
| Batch processing | 50% off every token, cached tokens included, results within 24 hours; stacks with caching | [B21] |
| Cache reads | About a tenth of the input price or less; caches are per model | [B21, B22] |
| Vendor guidance on pairing models | "Tune one model before you add a second"; build a pairing only if it beats the single model's whole cost–score curve | [B22] |
| One model, low effort, failures re-run at high effort | About 97% at about $0.17 per task, against 95.3% at $0.29 with everything at high effort; it "needs a failure signal" | [B22], vendor-internal and labelled directional |
| Smallest-model subagents under a frontier model | Cost per attempt down 32%, pass rate down about 4 points (95% interval 1.3–7.1) | [B22] |
| Executor plus advisor | +1.7 points at about 2.1 times the cost on one coding benchmark; no gain when the executor rarely consulted the advisor. A separate post reports a small model with a frontier advisor far ahead of the small model alone, and cheaper than the mid-tier model | [B22, B23] |
| OpenAI and Google prices | Not verified; third-party figures disagree | [B26, B27] |

The guidance also says to compare models on **cost per completed task** and on the hardest tenth of
tasks, not on per-token price.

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
  80% overall and 85% of the audited ones, where the audit passes 75%; the rectifier is 0.10, so the
  estimate is 70%. If the two disagree on 6 of the 40, the interval is ±0.12 against ±0.13 from the
  audits alone, a small gain; if they disagree on 2 of 40, ±0.08. **The cheap assessor's quality is
  what buys precision.**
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
