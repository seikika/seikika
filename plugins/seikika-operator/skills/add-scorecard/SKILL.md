---
name: add-scorecard
description: Add or change a Seikika scorecard, its CEL rules, levels, waivers or who can read its summary and details. Use when asked to create standards, maturity levels, production readiness checks or scorecard rules in a Seikika portal.
metadata:
  status: pre-release
---

# Add a scorecard

From the checkout root, run `seikika skills preflight PATH --portal .seikika` on the owning YAML file before editing. Use the consumer's portal path. Read the checks for both the scorecard and its rules, including any review rubrics and campaign targets. For a new definition, inspect `standardSource.possibleNewDefinitions` and rerun after saving to resolve its catalog ID.

1. **Write the tests first.** For every rule, add fixture data under the portal's `fixtures/` for
   one entity that passes and one that fails. Then add expectations to a `tests/*.test.yaml` file that
   the manifest's `tests` lists, such as `score('<scorecard>', '<id>').level == 'bronze'`. An entity
   that `appliesTo` excludes scores `skipped`.
2. **Define the scorecard** in the owning module:
   - required: `name`, `kind`, `owner`, `levels` (ordered) and `rules`
   - optional `appliesTo`: a CEL predicate over `entity` that narrows the kind
   - per rule: `name`, `level`, `check` (CEL) and `fix`, usually with `evidence` and `rationale`
   - `facets: {summary: public, details: owner}`: who reads the level and who reads rule details
     (`public`, `owner` or `operator`)

   `seikika validate` rejects a key the manifest schema doesn't define. A waiver goes in the
   top-level `waivers` list and needs `entity`, `scorecard`, `rule`, `decision`, `reason` and
   `expires`.
3. **Run** `seikika validate <portal>` and `seikika test <portal>`, and fix every diagnostic.
4. **Run** `seikika plan <portal> --base <base-manifest>`. Write the base revision's manifest into the
   portal directory first, for example `git show main:seikika.yaml > seikika.base.yaml`, so its
   `include` paths resolve, and delete it afterwards. The **Scorecards** section lists each entity
   whose level changes and the rules behind it. Put that table in the pull request.

From a Seikika source checkout with `openfga` installed, check the reference
portal's current standards and fixtures:

```sh
seikika validate examples/reference-portal
SEIKIKA_OPENFGA_BIN="$(command -v openfga)" seikika test examples/reference-portal
```

Do not treat a failed validation or test as a plan ready for review. Fix the diagnostic and rerun the
checks first. Never loosen a rule's `check` or edit an expectation just to make a fixture pass.
Explicit declassification of a rule outcome and suppression of small aggregates are designed (D15)
but not built: to show an outcome more widely, change `facets` and say why in the pull request.
