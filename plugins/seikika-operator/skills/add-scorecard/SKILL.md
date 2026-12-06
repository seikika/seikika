---
name: add-scorecard
description: Add or change a Seikika scorecard, its CEL rules, levels, waivers or visibility (summary vs details facets and declassification). Use when asked to create standards, maturity levels, production readiness checks or scorecard rules in a Seikika portal.
metadata:
  status: pre-release
---

# Add a scorecard

From the checkout root, run `seikika skills preflight PATH --portal .seikika` on the owning YAML file before editing. Use the consumer's portal path. Read the checks for both the scorecard and its rules, including any review rubrics and campaign targets. For a new definition, inspect `standardSource.possibleNewDefinitions` and rerun after saving to resolve its catalog ID.

1. **Write the fixture tests first.** For every rule, add at least one passing and one failing entity
   under `tests/fixtures/`. Add `skip` and `unknown` cases where the rule uses `applies_if` or
   `stale_after`.
2. **Define the scorecard** in the owning module:
   - `owner`
   - `appliesTo` (a kind or a CEL predicate)
   - `levels`
   - each rule's `check` (typed CEL), `fix` text and optional `remediation` action
3. **Visibility:**
   - Rule outcomes inherit the facet labels of the data they read.
   - If outcomes computed from restricted details must be visible to everyone, add an explicit
     `declassify: { outcome: "summary" }`, and expect reviewers to ask why.
   - Summaries over fewer than the minimum cardinality are suppressed automatically.
4. **Run** `validate` and `test`. Then run `plan` and check the "Scorecards" and "Declassifications"
   sections: how many entities change level, and who will be notified.

In a Seikika source checkout with `openfga` installed, check the reference
portal's current standards and fixtures:

```sh
seikika validate examples/reference-portal
seikika test examples/reference-portal
```

Do not treat a failed validation or test as a plan ready for review; fix the
diagnostic and rerun the checks first.
