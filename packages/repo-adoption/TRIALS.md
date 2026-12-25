# Repository adoption trials

## Success criteria set before implementation

A repository operator should be able to run a local Seikika report, pick the
next unfinished step, repair it and see the score change. No cloud discovery.

1. Ship a reusable Seikika standards package with a runnable consumer, stable
   checks, visible repair instructions and no mandatory CI gate.
2. Separate demonstrated use of meta-scoring, language and component coverage,
   assessments, connector reuse and gaps, and maintenance cost. Include a way
   to tell whether the checks can catch a regression.
3. Missing evidence must never earn completion. An unattended monorepo child
   must remain visible even with a healthy root. Allow justified absence of
   custom integrations. Count outcomes, never reward more code.
4. Exercise a starter and a nested repository, plus broken and healthy controls.
   Record what changed after each trial. Verify a clean installation and repeat
   runs. Distinguish executable facts from reviewer judgments.

## Selection

At bdf81e22 run this screen from the checkout root.

```sh
for d in packages/*/ examples/*/; do
  echo "$d" "$(find "$d" -name seikika.yaml | wc -l)" "$(grep -ril meta-scoring "$d" --include='*.yaml' | wc -l)"
done
```

Across 25 top-level package directories and 33 example directories only meta-scoring itself, cloudflare-containers,
github-org-federation and nested-monorepo mention meta-scoring in YAML.
Actual use remains unknown from this screen. Start with repo-portal-starter
(one manifest, zero mentions) and nested-monorepo (four, one) because they
exercise local onboarding and delegation. Defer hosted and fleet examples.
Inspect meta-scoring, languages and capability-coverage first for reusable
evidence. Presence alone cannot establish effectiveness.

## Checks against the criteria

| Trial | Observation | Change or decision |
| --- | --- | --- |
| Fixture replay | The first two controls separated an empty start from a healthy portal. One completion flag hid which judgment failed. | Split the five decisions. Read explicit passing verdicts. Pin the measured and judged boundaries individually. |
| Vendored starter | The trial's own Python code appeared as the first uncovered file. | Move the harness outside the package. The consumer now sees its own `main.py`. |
| Same starter with meta-scoring | The meta rule changed to pass. The language and assessment gaps stayed open. | Keep the checks independent. A package include earns no blanket approval. |
| Nested checkout | The report named `web/src/app.ts`. The new root size policy also lacked its own fixture evidence. | Reuse both runtime controls for the same limit and assign TypeScript. Check that the live report includes both source paths. |
| Review controls | A recorded scope failure held the checkout at silver. A passing review reached gold twice. | Keep a current review separate from closing its findings. Compare the entire scorecard on replay. |
| Regression | Adding `importer.py` reopened file coverage despite a current graph review. Changing a quoted line invalidated the review. | Test both independent routes back to bronze. Reopen execution judgments manually when the hash cannot detect a change. |
| Review by meta-scoring | Fixed sentences hid the evidence, repairs lacked locations and four criteria had unclear verdict conditions. | Show only the relevant reviewer suggestion, point repairs at the criterion or file, and state the decision boundaries. A fresh run found no remaining meta-rule failures for these rules. |

The first four success criteria are exercised by the package tests and
`python3 -B scripts/repo-adoption-trial.py` in the source repository.
The trial uses synthetic reviews solely to test the scoring path. The real
job inventory, exemptions, costs and ownership still need local review.
A pass here does not establish that an independent operator agreed with
the rubric. Revisit these decisions when a missed component, misleading
pass or unusable repair is reported.
