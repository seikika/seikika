# Assessment trust: guarded decisions, checkable verdicts, findings that close

*Status: decided for guards (D01M92BWVB63N28XT73VD7BR2V0), quotes
(D01M92BWVDKYNJ0Z8V319RV4E96), revisions (D01M92BWVFY8EDK7BBMXPY80K1G), findings
(D01M92BWVJ8GY2QDM4CWQ0H5RMR), calibration (D01M92BWVM0DGQ2WAM3F7CZGK53) and the skill rubric
(D01M92J9CE7BXAQVSM820PZ8EY6), and built; §8 records where. This document is about the box: how Seikika
remembers agents' judgements, decides when they still hold, and reports what they found. The
judging itself stays with the developer's own agent (D79). It is a maintainer SDLC design first,
proven on Seikika for Seikika, and its record shapes are the ones operators get. It adopts parts of
an outside [clean-room design](../clean-room-assessments.md), written without this repository; §7
says what was adopted and what was not.*

---

## 1. Conclusion

**Judgement is only as good as what checks it.** A review of the rubric and assessment system found
five problems: most verdicts were stale, renaming a criterion orphaned every verdict, findings had
no owner or way to close, decisions were checked only for form, and whole kinds had no rubric. A
clean-room design reached the same fixes and added one area Seikika lacked: measuring whether the
judges can be trusted. This design closes the five problems in that order of risk.

| Problem | Fix | § |
|---|---|---|
| A decision can regress unnoticed | Guards: what each decision forbids and the check or criterion that catches it | 2 |
| A verdict can't be checked against what it read | Verdicts quote their evidence; `assess check` finds each quote in the cited file | 3 |
| Editing a rubric orphans its verdicts | Criteria carry revisions; rewording keeps verdicts and a renamed criterion names what it replaces | 4 |
| Findings have no owner and never close | Findings are records with an id and an owner, closed only by a fresh pass or a waiver that expires | 5 |
| Nothing says how far to trust an assessor | Assessors are identified; rubrics carry calibration cases an assessor must agree with | 6 |
| Skills and rules had no rubric | `skill-quality`, built with the above from its first commit; rules stay parts of `scorecard-quality` | 6.3 |

## 2. Separate the record from the obligation

[D01M9R6J82V1DHWVGAJTQFCND7H](../decisions/D01M9R6J82V1DHWVGAJTQFCND7H.md)
changes the coverage policy. Record the owner, alternatives, source, decision,
consequences and reopen trigger. Cite the prior record and state which part survives.
Use a disposition with one source and a reason for a supersession, historical context
or adoption by a standard. Keep a separate guard for a distinct enduring breach.
The ledger reuses the decision evidence connector. Measured guards, direct suite cases and judged criteria
claim protection. Review the outstanding historical roster on changes to that area.

The skill file rating describes packaging. Skill review reaches gold only with a
current cited review and successful use of that skill revision. Record a task and
expected outcome before execution. Retain the actual output and adverse attempts in
the trial log. A task success cannot establish comparative benefit or human adoption.


A **guard** is one thing a decision forbids, stated as what must stay true, and what catches a
change that breaks it (D01M92BWVB63N28XT73VD7BR2V0). Guards live in `.seikika/guards/*.yaml`,
because decision files are never edited, and the workspace connector reads them as
`DecisionGuard` entities.

| Basis | What catches a breach | Cost per change |
|---|---|---|
| `measured` | A check CI runs: a test file, a validate code | None beyond CI |
| `suite` | A named case in an existing CI suite | None beyond CI |
| `judged` | A criterion of a PR assessment route (`.seikika/assessment-pr.json`): a change to the route's paths must answer it | One assessment |
| `unguarded` | Nothing; the guard says why | None, and nothing is caught |

Measured comes first. A judged guard is for what no check can decide, such as whether core code
depends on a kind's meaning. When its verdicts stop varying, it is a candidate for a measured one.

[Shared invariants and suite links](../decisions/D01MB4VTP9F851CJ3RQXX41Y1Y6.md)
extend the original single-decision format. Run `python3 scripts/decision-id.py --index`
from the repository root to look up either an ADR or a former guard identifier.

- When several decisions require the same behavior, use one measured guard with
  `decisions` and `evidence`. Each evidence item pairs a file (`check`) with a
  selector (`name`) and an optional `runner`. Every pair must resolve. Keep old
  identifiers as `aliases`. See [the OCI pin](../../.seikika/guards/packages.yaml).
- When a named test already owns the behavior, add a case to its
  [suite](../../.seikika/dispositions/suites.yaml). Give the case its own stable
  id, decision, name, statement and scope. Moving the suite changes the path
  once. Sibling cases do not confer coverage on each other's decisions.
- A standard disposition requires a reason and the exact clause path from
  an adopted guide. Preserve independent checks for portions outside that scope.

For a standards fixture with a negative control, name the assertion in
[the probed suite](../../.seikika/dispositions/standards-fixtures.yaml). Its `probe` lists the scorecard, the
fixture subject and one or more failing rules. The CLI test
`decision_fixtures_reject_false_passes` checks that the suite is registered and the named
assertion passes exactly once. It then turns each listed failure into a pass in isolation.
The same assertion must evaluate to false. Keep separate checks for behavior the fixture
cannot exercise, such as whether CI runs a command.

Two maintainer scorecards hold guards to account:

| Scorecard | Kind | Rules | Ratchet |
|---|---|---|---|
| `maintainer-decision-guard` | DecisionGuard | `names-the-breach` (a decision id and a statement), `catches-something` (the basis has its check, route or reason), `resolves` (the files exist, CI runs the check, the policy names the criterion) | New guards must pass |
| `maintainer-decision-coverage` | New records and previously classified decisions | `disposition` | Account for new decisions. Unclassified earlier records stay in the inventory. |

### Historical review

At [03f34298](https://github.com/seikika/seikika/tree/03f34298527599b25dc43f67425bf94ab7fb83ae/docs/decisions)
the log held 311 decisions. The maintainers compared every record with the guard
and disposition files by decision ID, checked the named paths and inspected
the surviving obligation. Conflicts, trust boundaries and missing evidence
came first because a passing reference check can conceal a changed obligation.

The [guard roster](../../.seikika/guards/historical.yaml), direct suite links and
[disposition roster](../../.seikika/dispositions/historical.yaml) account for
the 229 previously unclassified decisions. The following counts describe that
review. Count a decision once even when it has several checks.

| Classification | Decisions |
| --- | ---: |
| Measured checks | 79 |
| Measured checks with an additional open gap | 2 |
| Open gap only | 8 |
| Historical context with source | 76 |
| Obligation assigned to an adopted standard | 44 |
| Provision replaced by a later decision | 20 |

### Follow-up on the ten gaps

The follow-up to [the classification](https://github.com/seikika/seikika/pull/968)
added checks for the ten open obligations. All 89 decisions with live guards in that review
now have measured evidence. Two also need reviewer judgment.

- The CLI accepts local plans and rejects remote inputs. Before enabling publication,
  replace that refusal test with a reader access test. The
  [PR assessment](../../.seikika/assessment-pr.json) asks who can see the PR,
  artifacts and logs, including copies from forks.
- The connector browser check compares the directory and guide and checks for a
  source per use. Reviewers decide whether the sources support two different actions.

The builder checks cover TypeScript output and Rust manifest loading. When
`seikika build` ships, run the same sentinel test on its emitted file.
The npm smoke test checks the registry's trusted publisher and verified workflow
provenance. Operators still need to verify the environment restriction in npm settings.

An owner changing an affected area should search the [decision index](../decisions/README.md#browse-and-check)
for its obligations. For an unguarded entry, replay the named failure beside a
healthy case before replacing the reason with a measured check. For example,
matching a CODEOWNERS path does not establish that competing claims freeze.
Approval by a second person does not prove the session was interactive.

The catalog surface now tests write refusal and the Backstage connector runs
conformance tests. The [remaining review](../../.seikika/guards/backstage-compatibility.yaml)
covers plugin loading and distribution. The [image staging list](../../scripts/stage-image-archives.sh)
selects binaries for both architectures. Recheck the delivered image when it changes.

The [decision checker](../../scripts/decision-id.py) catches a lost final mapping
through D01MAV4TT4P8YSHQ2VRVW8CTHET, even when removing it would take an
older record out of the portal filter. The portal evaluates new decisions.
A reference to a fixture establishes where to look. Reopen the classification
if the fixture moves, the control changes or an adverse example escapes.

### 2.1 The reserved-kind decisions

The first guards hold the four reserved-kind decisions (D01M91JBXQ58ZQ5ECCKPE4DJB9W,
D01M91JBYV2Z4TGTJ6YQ1XVXJ61, D01M91JBZYCJTWTDF6KFTVT5YPK, D01M91JC11SHN4M9K4K4T60AV3Q).

| Guard | Basis | Where |
|---|---|---|
| Exactly the fifteen decided kinds | measured, `reserved.count` | `reserved::contract` |
| Every kind and field typed and described | measured, `reserved.undescribed` | `reserved::contract` |
| No released field or relation removed unless deprecated first | measured, `reserved.removed` | `reserved::contract` against `reserved/released.json` |
| No released field retyped or relation retargeted | measured, `reserved.retyped` | `reserved::contract` |
| The reserved kinds' file declares kinds only | measured, `reserved.judgement` | `reserved::contract` |
| Reads of a deprecated field warn | measured, `reserved.deprecated` | `seikika validate` |
| No portal redeclares a reserved kind, or binds one the core feeds | measured, `reserved.redeclared`, `reserved.bound` | `seikika validate` |
| Membership tuples only for the model's types; interaction relations emit none | measured | `reserved/authz.rs` tests |
| A kind is reserved only when core code depends on its meaning | judged, `needed-by-core` | route `reserved-kinds` |
| Reserved fields are facts; packages judge | judged, `facts-not-opinions` | route `reserved-kinds` |
| Operators arrange pages but don't reword the shipped questions | judged, `pages-keep-questions` | route `reserved-kinds` |

`reserved/released.json` is the shape a release promises: each kind's fields with their types and
deprecation, and its relations. Version Packages rewrites it whenever it changes the Cargo version,
so a field can be added and renamed freely until a release ships it, and then only expanded,
deprecated and, in a major release, removed. Descriptions and feeds are not part of the shape.

**Measuring the guard.** Seeded violations in `reserved::contract`'s tests make each forbidden
change on a copy of the shipped file: a fourteenth kind, a dropped kind, a removed field (and the
same field removed after its release deprecated it, which passes), a retyped field, a retargeted
relation, a scorecard in the core, an undescribed field. Each must be caught, and a described new
field must not be. This is the clean-room design's measure M9, seeded regressions, made executable.

## 3. Verdicts quote their evidence

A **quote** is text a verdict rests on, copied from a repository file, with the line it starts on
or spans (D01M92BWVDKYNJ0Z8V319RV4E96). Citations prove a file exists; a quote proves the verdict
read it, and a reader, or a check, can find one without opening every file.

```yaml
verdicts:
  - criterion: names-the-breach
    verdict: pass
    reason: The guard states the forbidden change in one sentence (.seikika/guards/reserved-kinds.yaml).
    quotes:
      - {path: .seikika/guards/reserved-kinds.yaml, line: 12, text: "The core reserves exactly the fifteen kinds"}
```

| Question | Answer |
|---|---|
| When does a quote hold? | The file is inside the checkout, the text occurs in it verbatim with whitespace runs counted as one space, and the text is at least 8 characters. `line` locates it for a reader and isn't checked: unrelated edits shift lines, and only an edit that removes the text may falsify the verdict |
| Where are paths from? | The checkout: the nearest directory with `.git` at or above the portal |
| Who checks? | `seikika assess check` refuses a current assessment whose quotes don't hold. `seikika assess refresh` refuses to re-pin a stale one whose quotes moved, since a re-pin claims every verdict still holds. The workspace connector records `unverifiedQuotes` and `unquoted` |
| Are they required? | Per rubric, `requireQuotes: true`. Turning it on changes the rubric's version, so assessments go stale rather than invalid |
| How are they scored? | `meta-assessment` `quotes-hold`, at bronze, the ratcheted floor |
| What stays judgement? | Whether the quoted text supports the verdict. Seikika calls no model (D79) |

A stale assessment is not held to its quotes in `assess check`: the change that made it stale may
have moved them, and staleness already reports it. The clean-room design's *drifted* state (§3.3
there) would use quotes to tell a stale verdict whose evidence is untouched from one whose evidence
moved; `refresh` is the first use of that idea, and §4's per-criterion pins carry it further.

## 4. Criteria carry revisions

A rubric whose criteria all carry a `revision` is versioned criterion by criterion
(D01M92BWVFY8EDK7BBMXPY80K1G). A verdict records the revision it answered, so the rubric can be
edited without discarding the judgement already made with it.

```yaml
criteria:
  - name: reader-fit            # renamed from audience-fit: its verdicts carry over
    replaces: [audience-fit]
    revision: 2                 # raised: the question now asks about a second reader
    question: Does the page serve the reader it names, and a newcomer to the topic?
```

| Edit | Verdicts | Class in `assess impact` |
|---|---|---|
| Reword the question or guidance, same revision | Kept; a reviewer checks the meaning held | `reworded` |
| Rename, old name in `replaces` | Kept, and recorded under the new name | `renamed` |
| Raise the revision | That criterion is due | `revised` |
| Add a criterion | That criterion is due | `added` |
| Remove a criterion | Its verdicts are retired, not errors | `removed` |
| Any edit to a rubric without revisions | Every criterion is due | `rewritten` |
| Lower a revision | Refused | `invalid` |

A due criterion and a retired verdict are not errors, so no rubric edit invalidates an assessment;
`assess check` reports it stale until its due criteria are answered. The rubric's hash covers only
meaning (each criterion's first name, revision and evidence fields), and lifecycle pins use
`criterion/v2` on the same terms. The assessments connector records `dueCriteria` on each Assessment,
and `rubricCurrent` means none is due; meta-scoring's review states accept it.

**Rewording is the judged part.** Whether a new wording still asks the same thing is a judgement,
so it goes to a reviewer: the PR route `rubric-wording` runs `seikika assess impact .seikika
--changed-since origin/main` and asks whether every `reworded` criterion kept its meaning. The rest
is measured.

**Adoption is free.** Verdicts without a revision answered the first, so adding `revision: 1` to
every criterion makes nothing due. This repository's rubrics adopted it in the change that built it,
except the release retrospective's lifecycle rubrics, whose per-criterion pins would all change.

## 5. Findings have ids, owners and an exit

A **finding** is one fail or unsure verdict of the latest assessment of a subject against a rubric,
or one part such a verdict names (D01M92BWVJ8GY2QDM4CWQ0H5RMR). The core's `seikika-assessments`
connector sends a `finding` record for each, beside the assessment, and meta-scoring catalogs them
as `Finding`. No kind is reserved for it: nothing in the core depends on what a finding means.

| Question | Answer |
|---|---|
| What is its id? | `finding:<rubric>/<subject>#<criterion>`, with `/<part>` when the verdict names parts. The criterion is named by its first name, so rewording, renaming with `replaces` and re-assessing keep the id |
| Who owns it? | The subject's owner, resolved as an entity page resolves it |
| How old is it? | `since`, the day it was first raised. `assess brief` carries it into the template for each criterion the replaced assessment left open; it must not follow `at` or sit on a pass |
| How does it close? | Only by a fresh pass, or because its subject or criterion is gone |
| How is it accepted? | A waiver on `meta-finding`, entity the finding id. Waivers already need a decision and an expiry, and lapse at it |

`seikika assess findings` lists the open findings with their owners and states, and, given
`--changed-since`, how each finding of the merge base closed:

| State or closure | Meaning | Allowed |
|---|---|---|
| `open` | The latest assessment fails the criterion and still holds | |
| `stale` | The subject changed since; it may be fixed, and a fresh assessment will say | |
| `due` | The rubric revised or added the criterion since | |
| `orphaned` | The subject is gone from the portal | |
| `passed` | A later assessment (a new `at`) passes the criterion or drops the part | Yes |
| `retired`, `subject-removed` | The rubric dropped the criterion, or the portal the subject | Yes |
| `edited` | The verdict turned to pass with the same `at` and `subjectHash` | No: exit 1 |
| `deleted` | The assessment is gone while its subject and criterion remain | No: exit 1 |

**The closure check is measured; whether the pass is honest is judged.** A new `at` proves a new
assessment, not a new reading. The PR route `assessment-findings` runs the check on every change to
`.seikika/assessments/` and asks whether each `passed` finding closed because a re-reading found the
subject fixed.

`meta-finding` scores findings, not subjects: `current-question` (bronze) fails a finding whose
criterion is due, since acting on it may fix what the rubric no longer asks, and `shows-evidence`
(silver) fails one that quotes nothing. It is advisory to the ratchet: findings come and go with judgement, and a rubric revision that makes some due is not an error.
Assessments gain `finding.open`, the ids of the findings each raised.

**The campaign stays on scorecards.** `close-review-findings` counts scorecards whose review passes.
A closed finding leaves the catalog, so a campaign over findings would count only the open ones and
show no progress until the last closed.

## 6. Assessors are identified and calibrated

Seikika calls no model (D79), so it cannot test an assessor itself. It can score the answers an
assessor commits to cases whose verdicts are known (D01M92BWVM0DGQ2WAM3F7CZGK53).

### 6.1 Identity

An assessment's `assessor` names its harness (`name`), `model`, harness `version` and `config` (a
skill or prompt version, or a digest of the configuration). Its **assessor id** joins them:
`name/model@version#config`, leaving out what isn't given. The reserved Assessment kind carries
`assessorId`, and calibration qualifies ids, so a new model or harness version is a new assessor
that has to qualify again.

### 6.2 Calibration

A rubric's `calibration` names a directory of **cases** and the bars an assessor must meet:

```yaml
rubrics:
  - name: skill-quality
    calibration: {cases: calibration/skill-quality, minAgreement: 0.6, minFailRecall: 0.7, minStability: 0.85}
```

| File | Holds |
|---|---|
| `<cases>/<case>.yaml` | `description` and `facts`, what the brief shows; `expected`, the verdict per criterion. At least one case expects a fail |
| `<cases>/runs/<run>.yaml` | `assessor`, the `rubricHash` it answered, `at`, and `answers`: a verdict, or `{verdict, reason}`, per case and criterion |

`seikika assess calibrate PORTAL --rubric R --brief` shows the cases without `expected`, with the
rubric hash and a run template. Without `--brief`, it scores every assessor id that has runs:

| Measure | Of | Default bar |
|---|---|---|
| Agreement | Gwet's AC1 between the assessor's verdicts and the expected ones, over pass, fail and unsure | 0.6 |
| Fail recall | Expected fails the assessor also failed | 0.7 |
| Stability | Pairs of its runs that agree on a case and criterion, when it has two or more | 0.85 |

AC1, not Cohen's kappa: when pass dominates, as it does in most rubrics, kappa falls towards zero
even for an assessor that agrees on almost every case. An assessor is **qualified** when its runs on
the current rubric hash meet every bar. A run on another hash, or that leaves a case unanswered, is
listed as set aside. The hash ignores examples and calibration, and under revisions (§4) it ignores
rewording, so only a change to what the verdicts answer asks the assessors to qualify again.
`assess calibrate` exits 1 when the set itself is broken: no cases, two cases with one name, an
unknown criterion or verdict, a case that expects nothing, no case that expects a fail, or a run without `assessor.name`.

**Qualification is advisory.** Assessments under a calibrated rubric carry `assessorQualified`;
`assess check` names an unqualified assessor without failing, and `meta-assessment`'s
`qualified-assessor` fails it at silver. Under a rubric without calibration the field is null and
the rule passes.

**The holdout is a convention.** The brief withholds the expected verdicts, but the case files sit
in the checkout the assessor reads. Qualification shows an honest assessor can do the job; it does
not stop a dishonest one. A portal that needs a real holdout keeps its cases outside the checkout
and passes their directory as `cases`.

### 6.3 A rubric for skills, none for rules

`skill-quality` (D01M92J9CE7BXAQVSM820PZ8EY6) is the first rubric built with every part above from
its first commit: a revision and a passing and failing example on each criterion,
`requireQuotes: true`, and calibration cases written before any assessor answered them.

| Criterion | What `maintainer-skill` checks instead | Why it needs judgement |
|---|---|---|
| `routes-precisely` | A trigger word in the description | Whether the trigger is distinct from the siblings' |
| `steps-reach-outcome` | Numbered steps and a code block | Whether the commands and flags exist and the last step checks the outcome |
| `forbids-the-shortcut` | A boundary word such as "never" | Whether the boundary names the shortcut the skill's own check leaves open |
| `evals-discriminate` | At least one eval case | Whether any case would fail an agent that ignored the skill |

The maintainer connector's skill record gains `hash`, a digest of every text file in the skill's
directory, so a review goes stale when the evals or a linked reference change, not only SKILL.md.
`review-skill` scores the review and is advisory. Bronze needs a current review.
Silver also requires no gaps. Gold adds observed use of that skill revision.
A successful exercise is necessary but cannot outweigh a failed attempt on the same revision.

The nine cases in `.seikika/calibration/skill-quality/` cover a pass and a fail of each criterion.
Their descriptions say what a case shows, never its verdict. The PR route `calibration` runs
`assess calibrate` on any change to them and asks whether a changed expected verdict follows from
the case rather than from an assessor's answers, and whether a new run was answered from the brief
alone.

**Rules get no rubric.** They are judged as parts of their scorecard (D01M8Y571ZWW2ETYM027VJ8N5AX):
`scorecard-quality` names each failing rule in `parts`, and each part is its own finding (§5). A
rubric on Rule would ask the same questions once per rule and fail `meta-portal`'s
`judges-each-chain-once`.

## 7. What the clean-room design changed

| Its proposal | Here | Why |
|---|---|---|
| ADR guards in the decision's front matter, deterministic first, scoped judged guards, coverage rule (§3.7) | Adopted, with guards in `.seikika/guards/` | Decision files are never edited |
| Promotion of stable judged guards to deterministic checks | Adopted as guidance | Needs verdict history per guard before it can be automated |
| Seeded regressions as a success measure (M9) | Adopted, as tests | |
| Evidence quotes verified verbatim at their span (§3.1, §3.2 step 5) | Adopted, verified in the file rather than at a span, whitespace squeezed; `line` only locates | A span check fails on every edit that shifts lines, and a repository changes under its assessments constantly; input digests are the subject hash Seikika already has |
| A failed verification makes the judgement invalid | Adopted for current assessments | A stale one's quotes may have moved with the change that made it stale |
| Stable criterion ids, semantic change classes, editorial changes keep verdicts (§3.4) | Adopted as `revision` and `replaces`, opt-in per rubric | Seikika already had names; a revision count says what a version number would without a second identifier |
| Re-run the changed rubric on sample cases before merging (§3.4) | Replaced by `assess impact` plus a judged criterion | Seikika calls no model (D79); the reviewer's agent judges rewordings |
| Findings with ids that survive re-runs, owned by the entity's owner (§3.6) | Adopted; the id names the criterion's first name rather than a quote fingerprint | One verdict per criterion per subject already makes a finding unique; a fingerprint of moving text would change the id on edits the criterion doesn't care about |
| Closure only by a fresh authoritative pass (§3.6) | Adopted as a check against the merge base, plus a judged criterion | Without a results store, history is git: an edited or deleted verdict is what a dishonest closure looks like in a diff |
| Waivers as reviewed git files with an expiry (§3.6) | Adopted by reusing Seikika's waivers on `meta-finding` | Waivers already need a decision and an expiry, and lapse when a pinned file changes |
| States *acknowledged* and *disputed* (§3.6) | Not adopted | An open finding with an owner is acknowledged by the owner's next change; disputes are new assessments by another assessor |
| Ownership findings for unowned entities, remedy owners (§3.6) | Not adopted | Every entity resolves an owner, falling back to its kind's or the portal's |
| Sync to a tracker, OSCAL export (§3.6) | Not adopted | `assess findings -o json` is the export |
| Assessor identity of harness, model and config (§3.5) | Adopted, as `assessorId` | |
| Qualification on a holdout by chance-corrected agreement, fail recall and test–retest stability (§3.5) | Adopted as `calibration` and `assess calibrate`, with AC1 for nominal verdicts | Seikika scores committed runs; it runs no assessor |
| A holdout private from rubric authors (§3.5) | Not enforced | Cases sit in the checkout; the brief withholds expected verdicts, and a portal can keep its cases elsewhere |
| Human-adjudicated labels, bars relative to human–human agreement (§3.5) | Not adopted | The rubric's author commits the expected verdicts; a fixed bar works before there are two labellers |
| Unqualified assessors are advisory (§3.5) | Adopted | `assessorQualified`, `qualified-assessor` at silver |
| Re-qualification when the rubric, harness or model changes (§3.5) | Adopted | A new id or rubric hash has no counted runs |
| Rotation, spot audits, canary re-runs, cost per case (§3.5) | Not adopted | They need a scheduler that runs assessors; a portal's own CI can |

## 8. What is built

| Part | Where | Checked by |
|---|---|---|
| Guards and coverage (§2) | `.seikika/guards/`, `.seikika/standards/guards.yaml`, workspace connector `decision-guard` records | `.seikika/tests/standards.test.yaml` |
| Reserved-kinds contract (§2.1) | `crates/seikika-model/src/reserved/contract.rs`, `reserved/released.json`, `reserved.deprecated` in `validate` | its seeded violations; `crates/seikika-model/tests/reserved.rs` |
| Quotes (§3) | `quote_problems` in `crates/seikika-connect/src/assessment.rs`; `assess check`, `assess refresh`; `requireQuotes`; `quotes-hold` | its tests; `crates/seikika-cli/tests/assess.rs` |
| Revisions (§4) | `revisioned`, `due_criteria`, `canonical` in `crates/seikika-connect/src/assessment.rs`; `assess impact` (`crates/seikika-cli/src/assess/impact.rs`); `rubric.revision`, `rubric.replaces`; route `rubric-wording` | their tests; `crates/seikika-cli/tests/assess.rs` |
| Findings (§5) | `crates/seikika-connect/src/finding.rs`; `finding` records of `seikika-assessments`; `assess findings` (`crates/seikika-cli/src/assess/findings.rs`); `since` carried by `assess brief`; `Finding` and `meta-finding` in `packages/meta-scoring/fragments/findings.yaml`; route `assessment-findings` | their tests; `crates/seikika-cli/tests/assess.rs`; `packages/meta-scoring/tests`; `.seikika/tests/standards.test.yaml` |
| Calibration (§6) | `crates/seikika-connect/src/calibration.rs`; `assessorId`, `assessorQualified` on Assessment; `assess calibrate` (`crates/seikika-cli/src/assess/calibrate.rs`); `qualified-assessor` in `packages/meta-scoring/fragments/assessments.yaml` | its tests; `crates/seikika-cli/tests/assess.rs`; `.seikika/tests/standards.test.yaml` |
| Skill rubric (§6.3) | `skill-quality` and `review-skill` in `.seikika/standards/skills.yaml`; skill `hash` in `crates/seikika-maintainer-facts/src/skills.rs`; cases in `.seikika/calibration/skill-quality/`; route `calibration` | `.seikika/tests/standards.test.yaml`; `assess calibrate .seikika`; its unit tests |

## Sources

- [The clean-room assessment design](../clean-room-assessments.md) and its own sources.
- The review of the rubric and assessment system that preceded it, recorded in the
  [research log](../research-log/README.md).
- `crates/seikika-connect/src/assessment.rs`, `crates/seikika-cli/src/assess.rs` and
  `crates/seikika-cli/src/lifecycle.rs` for the assessment records and staleness.
