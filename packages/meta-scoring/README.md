# Meta scoring

Use these standards to check a portal’s own configuration. The package derives catalog entities
for the portal’s scorecards, rules, kinds, fields, connectors, rubrics, tracks and campaigns, and
one `Portal` entity at the root of that graph. It reads assessment files
from the checkout and scores the review evidence. The package’s definitions are in scope too.
It configures Seikika’s Runner and Workspace connectors for these checks.

From a repository with its manifest in `.seikika/seikika.yaml`, vendor the package and include it.

```sh
seikika vendor /path/to/seikika/packages/meta-scoring --portal .seikika
```

```yaml
include:
  - package: packages/meta-scoring
    with:
      owner: group:platform
```

Run the CLI from the repository root with `seikika` and its runner and Workspace connectors
available. Use a build that supports `describe portal`.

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
whether each criterion needs judgement at all, whether two assessors would agree, whether the
criteria cover the subject's known risks, whether a criterion that always passes is earned, and
whether the rubric judges the coarsest subject and goes stale only when what it reads changes.
Assessments are not reviewed: `meta-assessment` checks their form, and the rubric that guided them
is what gets judged. Use `seikika assess brief <id> --portal .seikika` to prepare each review.

The root question, whether the portal has good meta-standards, is one assessment:

```sh
seikika assess brief portal:<name> --portal .seikika
```

Its facts roll up the whole graph: nodes per family, families no scorecard covers, tracks with
their goal documents, rubrics with what they cost and found, the parents of each judged kind,
waivers and campaigns, and, when `describeCommand` passes `--results`, each meta card's committed
levels and each campaign's shortfall. `meta-portal` checks the structural part deterministically;
`portal-quality` asks five questions it leaves open, and `review-portal` reports the answer. The
root's subject is what those questions read, so judging it never makes it due again ([standards graphs](../../docs/design/standards-graph.md)).

Gold on the review cards requires a complete assessment of the current definition and rubric,
with no failing criterion and a citation in every reason.
Assessor names are declared in the assessment files. An older assessment can still show its
findings after the rubric changes, and one without a rubric hash can reach silver if its criteria
and subject still match.

For layouts other than `.seikika`, set `manifest` to the portal path,
`describeCommand` to the argument vector for `seikika describe portal <manifest>`,
and `assessments` to globs. All paths are relative to `root`. If your
portal has a quality track, set `track` to its name. Without it, the package's own cards have no
track and fail `meta-scorecard/in-track` at silver, as every other orphan scorecard does. Add a campaign with a concrete scope and target
for the gaps you intend to close. The [organization portal](../../examples/github-org-federation/meta.yaml)
tracks review coverage, and [Seikika for Seikika](../../.seikika/campaigns.yaml) tracks open findings
and, in `sharpen-rubrics`, rubrics at gold on both `meta-rubric` and `review-rubric`.
