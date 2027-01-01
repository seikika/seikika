---
title: Assess a catalog entity
description: Get a rubric and evidence, record a human or agent judgment, and check its freshness.
sidebar:
  order: 12
---

Tests can tell you whether a program passed every case you gave it. Did you give it the right cases?

For a question like that, write down what a reviewer should look for. Those criteria form a **rubric**. A person or agent checks the evidence and records a verdict for each criterion. Seikika stores the resulting **assessment** so a scorecard can use it.

## Browse assessments

Open **Assessments** in the served portal or report. **Recent runs** lists the latest published result for each subject and rubric, with the recorded date and time when available. Open a result to read the criterion verdicts, evidence, assessment quality scorecards and any recorded review.

When reviewing a verdict, distinguish the record and citations supplied by the assessor from the links that explain the rubric. If the record gives no reference for a claim, ask for the source before relying on it.

**Rubrics** lists the questions and guidance for assessing each kind. A rubric can include `links:` with a `title` and `url` for each supporting document.

Give each criterion a representative passing and failing example. They show assessors where the criterion draws its line, and a brief lists them under the guidance. Gold on the `meta-rubric` scorecard requires both for every criterion. Examples don't change the rubric's version, so adding one leaves existing assessments current.

```yaml
criteria:
- name: meaningful-oracles
  question: Do the assertions distinguish correct outcomes from plausible wrong ones?
  examples:
  - verdict: pass
    case: A refusal compares the target branch's commit before and after, and a planted commit fails it.
  - verdict: fail
    case: A refusal is checked by searching one file for an address.
    reason: An unrelated commit to the branch still passes.
```

## Get a brief

This worked example uses Seikika's own portal, which needs the `maintainer` connector. No release ships that connector, so [build Seikika from source](/start/install/#build-from-source) and run the command from that checkout. Install the tools listed in [Build Seikika](/maintainers/#check-the-repository-standards).

```bash
seikika assess brief scorecard:seikika/meta-rule --portal .seikika --skip runner,github-actions
```

Look for the scorecard's facts, rubric criteria, the `subjectHash`, and the path and template for an assessment file. The subject hash identifies the version you review. If your portal has more than one rubric for the kind, add `--rubric NAME`.

## Write and check the assessment

1. Follow the facts to the source files and review each criterion. Record `pass`, `fail`, or `unsure`. Give a reason that cites the evidence. Under `quotes`, copy the text the verdict rests on with its `path` and `line`. For a failure or uncertainty, suggest a concrete change or say what evidence you need.
2. Use the template from the brief. Keep its `subjectHash`, record the assessor and date, and write the file to the suggested path in your portal. Use your own judgments if the checkout already has an assessment.
3. From the portal repository, run `seikika assess check PATH_TO_PORTAL`, passing the directory that contains the manifest. Use the same fixture and connector settings you used for the brief.

The check searches for each quoted text in the file at its `path`. Paths start at the root of the Git checkout, wherever you run the command. If a portal is in `billing/`, quote its `src/receipt.py` like this:

```yaml
quotes:
  - {path: billing/src/receipt.py, line: 2, text: "return price - tax"}
```

Outside a Git checkout, paths start at the portal directory, or at its parent when the portal is `.seikika`. The `line` only helps a reader find the text. A current assessment fails the check if a quoted text isn't in its file. A rubric with `requireQuotes: true` also needs at least one quote under every verdict.

For rubrics without lifecycle assignments, freshness follows the subject and rubric version policy. For lifecycle rubrics, each criterion must match its saved evidence fingerprint for the assessment to be fresh. The check reports `missing` when no assessment exists.

For stale results, get a new brief and review the changed evidence. If every verdict still holds, run `seikika assess refresh ENTITY --portal PATH_TO_PORTAL --by NAME`. It updates the saved versions and records you as a contributor.

When a verdict changes, edit the assessment instead. An invalid file fails validation. Add `--require-fresh` when your check should also fail on stale assessments.

For Git-based reviews, commit the assessment file with the change. A served portal can also receive an assessment from a configured remote connector. With its credential in `SEIKIKA_CONNECTOR_TOKEN`, use `seikika assess submit FILE --portal PATH_TO_PORTAL --url PORTAL_URL`. Replace the uppercase values with the reviewed file, local manifest directory, and server URL.

See the [assessment schema](https://github.com/seikika/seikika/blob/main/crates/seikika-model/schema/assessment.schema.json) for required fields and [the CLI reference](/start/cli/) for command options.

## Read the writing assessment for a public guide

In Seikika's own catalog, open **Assessments → Rubrics → Writing quality**. The coverage counts include the task guides selected by the portal’s writing scope. Open a page in the catalog to see its structural score and writing assessment together. Follow the assessment link for the criterion verdicts, reviewer, evidence and suggested changes.

The writing portal also uses the `maintainer` connector. From a source checkout with the CLI and connectors built (`cargo build`), run:

```sh
page=site-page:npm/site/src/content/docs/operators/standards.md
seikika skills check .seikika/writing-skill.json "$page"
seikika assess brief "$page" --portal .seikika/writing --rubric writing-quality
seikika assess check .seikika/writing --rubric writing-quality
```

The draft check prints each structural rule of the site scorecard with its outcome. A zero exit code means those rules passed. Read `assessment.state` and `assessment.verdict` for the separate editorial result. A fresh review can still be unsure. If the page, guide, rubric or required evidence changes, use the new brief to review it again. Missing required inputs can prevent a brief. The focused portal and main catalog share the same assessment files.

## Edit a rubric without discarding its assessments

Give every criterion of a rubric a `revision`. Each verdict then records the revision it answered, and the template from the brief fills it in. Adding `revision: 1` to every criterion of an existing rubric leaves its assessments fresh, because a verdict with no revision counts as an answer to revision 1.

| Edit | Effect on assessments |
| --- | --- |
| Reword a question or its guidance and keep the revision | Verdicts are kept |
| Rename a criterion and list the old name in `replaces` | Verdicts are kept under the new name |
| Raise a criterion's revision | That criterion is due |
| Add a criterion | That criterion is due |
| Remove a criterion | Its verdicts are ignored |
| Any edit to a rubric without revisions | Every criterion is due |

A due criterion makes the assessment stale, not invalid. Before you commit a rubric edit, list what it changes:

```sh
seikika assess impact PATH_TO_PORTAL --changed-since origin/main
```

Read each criterion it reports as `reworded`. If the new wording asks something different, raise the revision. If it asks a new question, give it a new name. `--base DIR` compares with another copy of the portal instead. The command exits with 1 if a revision went down.

## Close a finding

Each `fail` or `unsure` verdict is a finding with its own id, `finding:RUBRIC/SUBJECT#CRITERION`. The id stays the same when you reword or rename the criterion, or assess the subject again. List the open findings and their owners:

```sh
seikika assess findings PATH_TO_PORTAL
```

| State | What to do |
| --- | --- |
| `open` | Fix the subject, then assess it again |
| `stale` | The subject changed since the assessment. Assess it again to see whether the change fixed it |
| `due` | The rubric changed the criterion. Answer it again |
| `orphaned` | The subject is gone. Remove the assessment |

Only a new assessment that passes the criterion closes a finding. When you get a brief for a subject with open findings, its template sets `since` on each one, the day the finding was first raised. Keep `since` while the criterion still fails, and remove it once the criterion passes. Before you push, run the check against your branch point:

```sh
seikika assess findings PATH_TO_PORTAL --changed-since origin/main
```

It exits with 1 if a finding closed because a verdict was changed to `pass` with the same `at` and `subjectHash`, or because an assessment was deleted while its subject remains. If you accept a finding for now, waive it on the `meta-finding` scorecard: set `entity` to the finding id, name the rule it fails, and give a decision, a reason and an `expires` day. The finding is scored again after that day.

## Check whether an assessor can be trusted

An assessment records its assessor: the harness `name`, its `model`, `version` and `config`. Seikika joins them into an assessor id, `name/model@version#config`, so a new model or harness version counts as a new assessor. To find out whether an assessor's verdicts on a rubric can be trusted, give the rubric calibration cases whose verdicts you already know:

```yaml
rubrics:
  - name: thing-review
    kind: Thing
    criteria:
      - {name: useful, question: Is it useful?, revision: 1}
    calibration: {cases: calibration/thing-review}
```

Each file in `calibration/thing-review/` is one case: a `description` and optional `facts`, which the assessor sees, and `expected`, the verdict per criterion, which it doesn't. At least one case must expect `fail`:

```yaml
description: A thing nobody has opened in years.
expected: {useful: fail}
```

The assessor prints the brief, answers every case without opening the case files, and saves its answers as a run in `calibration/thing-review/runs/`. The brief ends with a template that includes the current `rubricHash`:

```sh
seikika assess calibrate PATH_TO_PORTAL --rubric thing-review --brief
```

Score every assessor that has runs:

```sh
seikika assess calibrate PATH_TO_PORTAL
```

```text
| Assessor | Runs | Agreement | Fail recall | Stability | Qualified |
|---|---|---|---|---|---|
| `careful` | 2 | 1.0 | 1.0 | 1.0 | yes |
| `generous` | 1 | 0.385 | 0.0 | one run | no |
```

| Measure | What it counts | Default bar |
| --- | --- | --- |
| Agreement | Gwet's AC1 between the assessor's verdicts and the expected ones. Unlike Cohen's kappa, it stays meaningful when most expected verdicts are `pass` | `minAgreement: 0.6` |
| Fail recall | The share of expected fails the assessor also failed | `minFailRecall: 0.7` |
| Stability | How often two runs by the same assessor agree, measured once it has two runs | `minStability: 0.85` |

An assessor qualifies when its runs meet every bar. Only runs on the current `rubricHash` count, so when a rubric changes what a criterion asks, each assessor must answer the cases again. The command exits with 1 if the cases themselves are broken, for example when no case expects a fail.

Qualification is advisory. `seikika assess check` lists an assessment by an unqualified assessor without failing it, and the `meta-assessment` scorecard limits that assessment to bronze. The case files sit in the same repository the assessor reads. Calibration therefore shows that an honest assessor can do the job, but it can't stop an assessor that opens the expected verdicts. To hold the cases back, keep them outside the checkout and point `cases` at their directory.

## Adapt the writing recipe

Operators adapting the recipe can set `rubric` to a rubric for the scorecard's entity kind. A rubric's optional `scopeField` names the boolean field that selects applicable subjects. Its `requireRubricHash` setting marks an unversioned legacy review as stale. A focused portal can point `portal.assessmentDirectories` at its canonical assessment directory for each rubric. Those paths resolve from the portal directory.

## Require a judgment at a lifecycle stage

A package author or portal operator can add a `lifecycle` map to a rubric or scorecard. An agent can then discover the same requirements before editing that CI will enforce later. For example, a writing rubric can make its criteria advisory before editing and require a current passing judgment before opening a PR and in CI.

```yaml
name: page-review
kind: Page
lifecycle: {pre-edit: advisory, pre-pr: required, ci: required}
criteria:
  - name: purpose
    question: Can a reader tell what task the page helps them finish?
    evidenceFields: [introduction]
  - name: example
    question: Does the example work against the documented CLI version?
    evidenceFields: [exampleText, cliVersion]
```

Declare each evidence field on the entity kind and populate it through the catalog. Include every input that could change the answer. For example, pinning a path alone misses edits to its contents. Use a content digest when the assessor reads a file.

Omitting `evidenceFields` uses the rubric's subject field. A change to a criterion's evidence makes its judgment due again. So does a change to its question or guidance, unless the rubric's criteria carry revisions.

In that case, only a higher revision makes the judgment due. A change from advisory to required preserves a current judgment.

```sh
seikika lifecycle plan --portal .seikika --at pre-edit
seikika assess brief page:install --portal .seikika --rubric page-review
seikika lifecycle plan --portal .seikika --at pre-pr
seikika lifecycle plan --portal .seikika --at ci -o json --web ./review-report
```

Use the brief to review the evidence and save the assessment at its indicated path. For partial reassessment, preserve unchanged criterion rows and copy the new fingerprint only after judging the changed evidence. The fingerprint identifies the inputs. The assessor supplies the verdict and reason.

| Stage | Inputs |
| --- | --- |
| `pre-edit`, `draft`, `pre-pr` | The local checkout and its configured connectors |
| `pre-commit` | The staged Git tree, including staged policy, fixtures and assessment files |
| `ci`, `audit` | The checkout and connectors supplied to that job |

Use `--fixtures` for repeatable connector inputs. External services can change independently of Git. Only standards assigned to the selected stage appear.

The command evaluates scorecard rules and reads saved rubric judgments without calling a model. A required rubric blocks on a missing judgment, absent evidence, a changed fingerprint, a legacy verdict without a fingerprint, or a current fail or unsure. A required rubric with no observed subjects also blocks. Advisory findings remain visible.

Exit status is 0 for a passing plan, 1 for a blocked plan and 2 for an evaluation error. The local web report includes the same plan as the JSON output.
