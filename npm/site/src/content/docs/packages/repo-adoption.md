---
title: Repository onboarding
description: Find missing standards, connector evidence and unchecked services in a local Seikika implementation.
sidebar:
  label: Overview
  order: 1
---

Start with the first failed rule in **Repository onboarding**. Each rule
names a repair.

Bronze means you have a tested standard and a language
inventory. Silver adds assignments, fixture evidence, checks on standards
and a current review.

Gold requires closing every review finding and
checking [execution coverage](/operators/ci/#catch-a-service-that-disappears-from-a-report).
Enroll at least one scorecard and resolve every missing, skipped or unknown
result for the expected subjects. A failed check counts as executed.
The review still needs to establish which subjects belong on the list.

## Add the checklist

Use the CLI and package from the same source checkout. From the repository
you want to review, vendor the package into its existing portal.

```sh
seikika vendor /path/to/seikika/packages/repo-adoption --portal .seikika
```

Merge these entries into `.seikika/seikika.yaml`. Keep existing language
profiles and replace `repo` with the value of `portal.name`.

```yaml
languages: {}
include:
  - package: packages/repo-adoption
    with: {portalName: repo}
```

```sh
seikika validate .seikika
seikika report .seikika -o failures
seikika assess brief portal:repo --portal .seikika --rubric repo-adoption-review
```

Run reports only in trusted checkouts. Follow the brief to write a quoted
assessment, run `seikika assess check .seikika` and repeat the report.
Give each decision its own reasoning and relevant quotations. A review
with identical reasons or a single repeated excerpt remains open.
A failing verdict can count toward a current review. It leaves the
corresponding gold step open.

## Choose the next repair

If **Standards for standards** fails, include [meta-scoring](/packages/meta-scoring/)
and check its own ratchet settings. If **Assigned files** names a path, use
[language profiles](/operators/languages/) to assign an applicable scorecard.
Use [capability coverage](/packages/capability-coverage/) or equivalent job
evidence to check which files the runner actually evaluated.

If the portal describes other installations, use `reviewScope` to select
the local operator's responsibility, for example `entity.portal == 'repo'`.
Review a monorepo from its root and repeat in independently operated portals.
Compare the workspace member list with completed jobs for each component.
Reopen the review when membership, tools, jobs or exclusions change. A
portal graph hash can stay unchanged through those edits.

[Parameter reference](/packages/repo-adoption/reference/) · [Worked example](/packages/repo-adoption/example/)
