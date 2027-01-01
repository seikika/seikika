# Meta scoring

[Score the standards in a portal](https://seikika.com/packages/meta-scoring/).

Use these standards to check a portal’s own configuration. They are a recommended set of opinions,
not part of Seikika: fork them under another namespace, replace them or leave them out
([reserved kinds](../../docs/design/reserved-kinds.md)). Seikika itself declares the kinds they
rate in every portal (`Portal`, `Scorecard`, `Rule`, `Kind`, `Field`, `PortalConnector`, `Rubric`,
`Track`, `Campaign` and `Assessment`) and feeds them by describing the portal and reading its
assessment files. This package adds the signals its rules read, in the `meta` namespace on those
kinds (`entity.meta.reviewState`), and the `Waiver` and `Finding` kinds. The package’s definitions are in scope
too.

From a repository with its manifest in `.seikika/seikika.yaml`, vendor the package and include it.

```sh
seikika vendor /path/to/seikika/packages/meta-scoring --portal .seikika
```

```yaml
include:
  - package: packages/meta-scoring
    reviews: true
    with:
      owner: group:platform
      track: standards
tracks:
  - name: standards
    title: Standards that check themselves
    owner: group:platform
    description: Give every standard a tested example, a counterexample and a review of what passing means.
    links:
      - title: Standards for standards
        url: https://seikika.com/packages/meta-scoring/
```

If you already have a track for standards, use its name and keep its existing definition.
Use the matching CLI and package from this checkout. The connector check needs
`PortalConnector.withoutFixtures`. Regenerate older portal descriptions to report coverage
by record kind. A total alone leaves every kind unverified.

Inspect [reviews.json](reviews.json) before opting in. The rubric budget applies separately to
the reviews a portal maintains and those refreshed by package authors. A local assessment
replaces an imported one, even when stale. The portal-wide refresh budget counts
local work. The rubric's separate `packageAssessments` count shows the publisher's share.
The author reviewed 18 cards and three rubrics. A fresh review can report a defect.
An adopter still judges the local portal, its goals and locally authored standards.
The assessment under `tests/assessments` concerns the source checkout's fixture portal.
Its references point into this repository. Installing the package never applies that
portal assessment to a consumer.

## Challenge a passing standard

Run `seikika test packages/meta-scoring/tests` from the source checkout. Then run
`seikika report packages/meta-scoring/tests --skip seikika-languages -o failures` to
inspect the definitions themselves. This second command leaves out language inventory.
A passing test can demonstrate that a flawed standard fails exactly where expected.

| Trial | What passing establishes | What a reviewer still needs to check |
| --- | --- | --- |
| Copy a field description to a sibling in the same namespace | Distinct text and a typed fixture value | Compare the documented unit with the producer and the value a rule reads. |
| Put opposite labels on the same rubric example | No identical normalized case gets opposing labels | Ask another reviewer to classify a near miss without seeing the answer. |
| Replace a family's only rule with a constant | One rule has both fixture outcomes | Change a relevant field and verify that the verdict changes for the right reason. |
| Repeat a campaign's final percentage as its only checkpoint | A long campaign has a target strictly between zero and its goal | Schedule a review early enough to act. A percentage carries no date. |
| Give a rule the fix “Please resolve this matter in config.yaml” | The placeholder fails while “Set present to true in config.yaml” passes | Try the edit. A different vague paraphrase may still pass the form check. |

Version 2 of the review file requires a quote from the reviewed definition for each verdict.
The verifier rejects a reason copied from the question or quote. It cannot tell whether
a real excerpt supports the conclusion. Try replacing it with an unrelated passage from
the same subject and ask what evidence would change the decision. Version 1 remains readable
under its original rules. See [review authoring](../../docs/design/packages.md).

## Check an installation

In an empty repository with a Markdown page, use the matching CLI and connectors.
Run `seikika init --yes`, `seikika install .seikika`, `seikika validate .seikika` and
`seikika test .seikika`. Keep the generated standards track and review opt-in.

1. In `seikika assess check .seikika -o json`, expect 18 scorecards and three rubrics
   with a `packageReview`, a fresh state and a passing verdict. The local docs card
   and portal should still need assessment.
2. In `seikika report .seikika -o json`, inspect the rules on those subjects,
   their rules, assessments, kinds, fields and connector. Require each outcome to
   pass. Check the actual entities so missing data cannot masquerade as success.
3. In the local docs card, replace the repair for `links-resolve` with
   `Please resolve this matter in config.yaml`. Run `seikika report .seikika -o failures`.
   Expect `meta-rule/explains-fix` on that rule. Restore the original repair and
   check that this finding clears without changing the inherited reviews.

In the Seikika repository, `mise run test:starter-portal` checks step 1 against the package
in the working tree. It names each review that is missing, unexpected, duplicated or no longer
bound to its definition.

A new portal still owns its charter, objection record and local reviews. This trial
does not evaluate those obligations.

## Write the first card

1. Name one reader, one risk and a decision the reader can make. Assign a track that explains
   that goal. For a documentation reader, the risk is losing the path to the next page.
2. Give the rule a good example and a near miss. Move a linked target, check for its exact
   path in the failure and restore the target. Assert both outcomes and every intended level.
3. Try the cheapest shortcut. Deleting the link can clear a broken-link counter while leaving
   the reader stranded. If a particular destination is required, add a separate check for
   that destination. Have a reviewer follow the instructions to judge whether they still work.
4. Read `seikika assess check .seikika --queue --with-briefs` before publishing. Cite
   the actual check, repair and counterexample. Keep unresolved questions visible. When a
   shortcut recurs, make it a failing fixture and keep its genuine repair as a control.

## Verify the portal

Run the CLI from the repository root with `seikika` and its runner and Workspace connectors
available, and the package's own tool, [`seikika-meta-signals`](../../crates/seikika-meta-signals/README.md),
next to the runner (release archives and `cargo build` put it there). The package's `meta-signals`
connector runs that tool on the portal that includes the package, at its path as Seikika was given
it (`.seikika` above), and maps its signals into the `meta` namespace. Set `portal` to describe
another one.

```sh
seikika validate .seikika
seikika test .seikika
seikika report .seikika -o failures
seikika assess check .seikika
```

The `meta-*` cards check properties a tool can observe, such as runnable fixtures, useful field
descriptions, evidence attached to rule failures and, in `meta-rubric`, a rubric's guidance and
passing and failing examples, and that no criterion asks what a rule could decide
(`judgement-only`). Use `review-scorecard` to judge the substance of each scorecard and its rules
in one cited review of the current definition: rules are judged as parts of their scorecard, not
one by one. Use `review-rubric` to judge each
rubric once against `rubric-quality`, the rubric for rubrics, which judges itself too. It asks
whether each criterion needs judgement at all, whether the named sources support a clear decision, whether the
criteria cover the subject's known risks, whether a criterion that always passes is earned, and
whether the rubric judges the coarsest subject and identifies when to revisit the evidence.
Definition and rubric pins invalidate automatically. For a live policy, producer or finding
sample, record the observed revision or date and reopen manually when the facts change.
Assessments are not reviewed: `meta-assessment` checks their form, that their quotes hold and,
under a rubric with calibration cases, that their assessor qualified on them
(`qualified-assessor`, `seikika assess calibrate`); the rubric that guided them is what gets judged. Use `seikika assess brief <id> --portal .seikika` to prepare each review.

The root question, whether the portal has good meta-standards, is one assessment:

```sh
seikika assess brief portal:<name> --portal .seikika
```

Its facts roll up the whole graph: nodes per family, families no scorecard covers, tracks with
their goal documents, rubrics with what they cost and found, the parents of each judged kind,
waivers and campaigns, and, when the portal keeps a `results.json` baseline, each meta card's
committed levels and each campaign's shortfall. `meta-portal` checks the structural part deterministically;
`portal-quality` asks five questions it leaves open, and `review-portal` reports the answer. The
root's subject is what those questions read, so judging it never makes it due again ([standards graphs](../../docs/design/standards-graph.md)).
The brief adds `gatedBy` (the meta rule that already decides each fact), `rollUps` (how often
siblings under one parent agree; `rollUpAgreement`, default 80, marks a candidate to judge at the
parent), `owners` and `deferredToJudgement`. `portal-quality` applies within `reviewScope`.

Two cards close the root's other questions ([root findings](../../docs/design/root-findings.md)):

| Card | Kind | Checks |
|---|---|---|
| `meta-waiver` | `Waiver` | A waiver has not lapsed (expiry, pinned file), still covers a failure, ends within `waiverMaxDays` (180) of its decision, and a mitigated one's controls pass |
| `meta-voice` (advisory) | `Portal` | A complete rebellion charter, no overdue case, and at least one answered case with no rule contested on more than `contestedRulePercent` (10) of its entities |

Each fail or unsure verdict is also a `Finding` ([assessment trust](../../docs/design/assessment-trust.md#5-findings-have-ids-owners-and-an-exit)),
whose id survives rewording and re-assessing and whose owner is the subject's. `meta-finding` fails
one whose criterion the rubric has since revised (bronze) or that quotes nothing (silver); waive it
there, with an expiry, to accept it for now. `seikika assess findings` lists them.

`health-campaign/closes-when-met` flags an open campaign every entity in scope already meets.

`meta-language/has-standards` checks that each maintained file in a detected programming
language has a scorecard declared in its language profile or a matching dialect. Enable
`languages: {}` in the portal to start inventorying the checkout, then use the report's
example paths to develop `languages.profiles`. Use `seikika resolve PATH --portal .seikika`
to read the effective assignment and `seikika tools coverage --path PATH` to find candidate
checks. Run the package with the matching CLI release for the language coverage fields.
The card is advisory by default. Set `languageStandardsAdvisory: false` on the package
include when you are ready to gate new languages and regressions with a report baseline.
An enforced report requires `languages` and a completed `seikika-languages` inventory.
[Language standards](../../docs/design/meta-standards.md#314-language)

Gold on the review cards requires a complete assessment of the current definition and rubric,
with no failing criterion and a citation in every reason.
Assessor names are declared in the assessment files. An older assessment can still show its
findings after the rubric changes, and one without a rubric hash can reach silver if its criteria
and subject still match.

Seikika describes the portal it loads and reads `assessments/` beside its manifest. To describe
other portals with it, list them in `portal.describes`; to read assessments kept elsewhere, use
`portal.assessmentDirectories`. If your portal has a quality track, set `track` to its name. Without it, the package's own cards have no
track and fail `meta-scorecard/in-track` at silver, as every other orphan scorecard does. A first
adoption can declare the `portal-quality` track ("Standards people can trust, read and afford to
keep", [meta-standards.md](../../docs/design/meta-standards.md) §4.3) and pass
`with: {track: portal-quality}`.

The package's cards, rules, kinds and fields are tested here, in [`tests/`](tests/seikika.yaml),
and a portal that includes the package is credited with those tests for every definition it
leaves unchanged ([credit for package tests](../../docs/decisions/D01M99N8QYMHMHDV1N7H97AV9EZ.md)).
So they reach their meta levels out of the box. A parameter that changes a rule's check, such as
`titleChars`, makes that rule untested until you test it in your own portal. The `exercised` rule replaces `in-use`.
It accepts a recorded use or a current, cited rubric review with no findings or doubts
and contrasting examples for every criterion. This lets a reviewer challenge a new
rubric before it has local subjects. Check local adoption separately with
`seikika describe portal .seikika` and read the rubric's `assessments` count.
Keep `tests/` when you copy the package. Add a campaign with a concrete scope and target
for the gaps you intend to close. The [organization portal](../../examples/github-org-federation/meta.yaml)
tracks review coverage, and [Seikika for Seikika](../../.seikika/campaigns.yaml) tracks open findings
and, in `sharpen-rubrics`, rubrics at gold on both `meta-rubric` and `review-rubric`.

## Integer boundary fixtures

Gold on `meta-rule` requires passing assertions for adjacent decisions on
direct comparisons of the form `entity.field <= 500`. Pin the rule by
name and entity ID. A level assertion alone cannot identify the rule.
Default fixtures and independent fixture sets can supply the two sides
separately. Shipped assertions count for matching package definitions.

For `<=` or `>`, exercise the literal and the next integer. For `<` or
`>=`, use the preceding integer and the literal. Equality uses the
literal and the preceding integer, except that zero uses zero and one.
This check covers a single direct field and a nonnegative integer
literal. Compound expressions, fractions and other exceptional values
need dedicated tests. Missing evidence from an older describing CLI
leaves the check open.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `criteriaBudget` and the maximum rubric size.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/meta-scoring/tests` and inspect the 118 fixture checks.
This check covers Seikika rule and assessment records. Verify other provider versions separately.
A documented rule with passing fixtures can still measure the wrong behavior. Challenge it on a separate case.
