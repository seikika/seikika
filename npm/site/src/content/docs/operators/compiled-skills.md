---
title: Publish standards for people and agents
description: Author a standard once and publish it as a human reference, an Agent Skill, or an Open Code Review checklist.
---

You've changed a coding standard and updated the documentation. Your agent instructions and review checklist are now stale.

Keep the requirement, check and guidance together. Seikika can generate a reference, an agent skill and a review checklist from that source. [Try the publishing playground](/operators/compiled-skills/playground/)

## How publishing works

1. Author a scorecard with the rules, pass conditions, scope, owner and repair guidance. A track groups related scorecards. A rubric describes what a reviewer should judge and gives examples. A guide explains how to do the work and verify the result.
2. Load the standard in the consumer's portal. The loaded scorecard reflects the package version, local settings and assignments. A JSON recipe binds one scorecard and an optional rubric to named sections in a Markdown guide.
3. Publish the resolved standard. A person can read the portal or report or export a Markdown reference with `seikika report -o standard`. A team can render Markdown as HTML with its own documentation build, such as Astro. The skill compiler writes `SKILL.md` for editing agents and a Markdown checklist for Open Code Review. Generating `AGENTS.md` is a possible future target.

CI can run the same scorecard checks without relying on a model to interpret the prose. The review checklist lists the checks the team delegates to tools, then gives the reviewer criteria that require judgment. Configure and verify the corresponding CI checks before relying on that division of work. Use `--check` to keep generated copies in sync with the source. [Why Seikika publishes one standard for several audiences](/philosophy/#author-a-standard-once-and-publish-it-where-people-work)

Use a generated skill when agents repeatedly encounter a standard during editing and need help applying or questioning it. The package author supplies guidance and examples. The operator chooses the local scorecard, its scope and how agents discover the skill. An operator who owns a local standard can perform both roles. Agents with the Seikika operator plugin can use its `design-standard-skill` procedure for this workflow.

## Find standards before you edit

From the checkout root, pass an existing or proposed path and the portal your CI evaluates. For example, in the Seikika checkout run:

```sh
seikika skills preflight npm/site/src/content/docs/operators/assessments.md --portal .seikika
```

Read all the returned scorecards, owners and tracks. Campaigns list their lifecycle status and targets. Rubrics list criteria, evidence inputs when available, and the brief command for the saved subject. Use `--entity ID` when you already know the catalog identity. A recipe may set `preflightPortal` to the full consumer portal while keeping its ordinary draft check focused.

For a saved file, preflight collects records that can identify the path, then collects the remaining inputs for the matched catalog kinds and their direct relations. The JSON field `collectedConnectors` lists the connectors that ran.

For a new file, the lookup uses the path globs and record mappings of local measurement jobs and, in Seikika's own portal, the maintainer connector. It can resolve an explicit path-based exemption. A selector that needs file contents remains pending until you save the file and run the lookup again. The lookup does not cover paths that the connector excludes. An existing subject can belong to several scorecards.

The JSON lists matching GitHub Actions steps that invoke Seikika's report action with literal inputs. It gives the command, mode and job or step conditions. If every matching CI step uses the same skip list, the lookup uses that list unless you pass `--skip`. A campaign target by itself only describes a goal.

Check custom scripts, dynamic workflows and repository-wide gates separately. Prospective path matching covers file, doc, site-page, npm manifest, JSON Schema and example records. Run the full report after saving for indirect and externally collected obligations.

## Decide whether a skill will help

Start with a recent finding, delayed adoption or challenge. Ask the team which edit they were making, which requirement they missed and what successful behavior a user would observe. Use `seikika describe portal .seikika` from a checkout with that portal to find the configured scorecards and rules. Look at a real report for the affected entity. Record one successful example and one plausible edit that should fail.

| Observation | Rollout decision |
|---|---|
| An author can check the saved artifact promptly and exercise its consumer | Pilot the skill on that task. |
| A short existing guide already leads agents to the same result | Compare it with the generated skill before adding a discovery instruction. |
| Evidence arrives from a deployment, a scheduled scanner or another team | Keep that check in the operating procedure. A local skill may explain how to obtain the evidence. |
| The team has evidence that the rule itself is wrong | Give the owner the counterexample and record the disputed revision. [Review a challenge](/operators/standards/#hear-a-challenge-to-the-rule) |

## Publish guidance carried by a package

`seikika skills publish` is available since 0.7. A package can declare guidance next to its scorecard. From the consumer checkout, use the local scorecard name. For the vendored file-size example below, the consumer names it `receipt-size`.

```sh
seikika skills publish receipt-size --portal seikika.yaml --format reference
seikika skills publish receipt-size --portal seikika.yaml --format skill
seikika skills publish receipt-size --portal seikika.yaml --format json
```

The reference and skill show the package version, the local owner, the resolved check, and the author's procedure. The JSON lists commands to retrieve those views and identifies the matching section in `seikika report seikika.yaml -o standard`. Preflight includes the same guidance index for a matching scorecard and reports whether it applies to the subject. Check the assignment before running the rule. A missing scorecard or broken package reference exits 2.

Save the skill as `.agents/skills/receipt-size/SKILL.md` if that is a directory your agent reads. To detect drift, pass `--format skill --check .agents/skills/receipt-size/SKILL.md`. An exit of 1 means the copy is missing or stale. Regenerate it after updating the package or changing the local policy. [File-size consumer example](https://github.com/seikika/seikika/tree/main/examples/standard-skill-consumer)

## Package authors supply the procedure

Add a named level-two section to a guide in the package. State the intended outcome, how to reproduce it, and an example that can pass the rule while breaking that outcome. Put scorecard expectations in your package fixtures and run `seikika test tests` from the package directory. A consumer must be able to read the guide after installation or vendoring. Avoid instructions that depend on the author's checkout layout. [Publish a standard](/authors/)

## Operators bind the local standard

Start with the worked example, using the [CLI](/start/install/), [Runner connector](/connectors/runner/) and `seikika-facts` from the same 0.17 or later release. Use a fresh folder containing the example's `seikika.yaml`, `recipe.json`, `check-receipt.py` and `src` directory. Set `PACKAGE_DIR` to the absolute path of the author's file-size package. The example portal includes that package under the local scorecard name `receipt-size`. [Example files](https://github.com/seikika/seikika/tree/main/examples/standard-skill-consumer)

```sh
seikika vendor "$PACKAGE_DIR" --portal .
seikika validate seikika.yaml
seikika skills compile recipe.json --out-dir .agents/skills
seikika skills check recipe.json receipt-size:src/receipt.py
python3 -B -c 'from src.receipt import total; assert total(2, 3) == 5'
```

The first command copies the package to `packages/file-size`. Use a fresh destination because vendoring replaces an existing copy of that package.

The compiler reads the loaded scorecard and the guide headings named in the recipe. Review the resulting `.agents/skills/edit-receipt-modules/SKILL.md`, including the local owner, scope, pass condition, reason and repair. The file-size rule uses the consumer's configured limit.

A healthy example passes the size rule and computes five. A collected file exempted by the scorecard returns exit 2 with JSON level `skipped` and an empty rule map. A typo in the entity ID returns exit 2 with a lookup error.

The example recipe is a JSON file in the consumer checkout.

```json
{
  "name": "edit-receipt-modules",
  "description": "Use when maintaining receipt modules or responding to a size finding. Check the saved file and its behavior before submitting the repair.",
  "portal": "seikika.yaml",
  "scorecard": "receipt-size",
  "guide": "packages/file-size/README.md",
  "sections": ["Verify a file-size repair"],
  "exampleEntity": "receipt-size:src/receipt.py"
}
```

For your own portal, choose its actual scorecard and entity ID. Set the recipe's `guide` to the approved file in the consuming checkout and `sections` to its exact headings.

If your existing portal also runs expensive remote collectors, create a focused portal using the same package version, parameters and required records. Verify that its results agree with the operating portal on representative entities before using it as editing feedback. The same recipe works for a locally authored scorecard. If a federation parent sends only a report summary, obtain the authoritative scorecard and its guide from the issuer first.

## Test discovery, behavior and drift

1. Save an edit that exceeds the example's two-line limit. The check should exit 1 and print the file-size rule, the measured excess and the fix. Restore the file.
2. Change addition to subtraction without adding lines. The scorecard still passes. The Python assertion must fail. Restore addition and verify that both checks pass.
3. Change the local limit and run the following from the consumer root. Exit 1 indicates that regeneration is required. Regenerate, inspect the diff and repeat the comparison.

```sh
seikika skills compile recipe.json --check .agents/skills/edit-receipt-modules/SKILL.md
```

Add a short cue to the repository instructions where agents begin the task. Give fresh agents the same edit, one with the guide and one with the installed skill. Record discovery, scorecard results, consumer results, elapsed time and any unresolved concerns. Keep the simpler route when both perform equally well for your team. The example includes a single command that rehearses the author and operator checks in disposable directories. [Run the rehearsal](https://github.com/seikika/seikika/tree/main/examples/standard-skill-consumer)


## Give Open Code Review the same standard

From the checkout root, compile the same recipe as a review checklist.

```sh
seikika skills compile recipe.json --format review-rule --out-dir .opencodereview/rules
```

In the file-size package example the resulting file is `.opencodereview/rules/edit-receipt-modules.md`. In `.opencodereview/rule.json`, match the files the rule covers and point `rule` at that Markdown file. Set `merge_system_rule` to keep Open Code Review's built-in checklist for the language. [Open Code Review configuration](/packages/open-code-review/)

```json
{
  "rules": [
    {
      "path": "src/**/*.py",
      "rule": ".opencodereview/rules/edit-receipt-modules.md",
      "merge_system_rule": true
    }
  ]
}
```

With Open Code Review installed, run `ocr rules check src/receipt.py` from the checkout root. The resolved checklist should include the receipt-size rule. Use `ocr delegate preview` on a change to see whether the file is selected for review. If a different rule wins, check the matching paths and rule order. [Local review workflow](/packages/local-code-review/)

To check a stored review rule in CI, run the compiler with `--check` and the installed file path. Exit 1 means the file is missing or differs from the current sources.

```sh
seikika skills compile recipe.json --format review-rule \
  --check .opencodereview/rules/edit-receipt-modules.md
```
