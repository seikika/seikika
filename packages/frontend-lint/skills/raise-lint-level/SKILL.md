---
name: raise-lint-level
description: >-
  Raises a front-end package's frontend-lint level (bronze, silver, gold) in
  the repository's own checkout, one failing rule at a time, re-scoring after
  each change and keeping the ratchet green.
---

# Raise the front-end lint level

Use this skill in a repository that includes the `frontend-lint` package in `.seikika/`. You score
the checkout locally with the same standard the platform team's fleet report uses. The entity
ids are the same, so the levels match once your change reaches the default branch.

1. **Score the checkout.** Run the command below from the repository root. The portal's runner
   connector runs the installed ESLint (its JSON report and `--print-config`), so install
   dependencies first. For each `unit:` (a package.json directory) in scope, note the level and
   the failing rules. Treat an `unknown` rule as missing data: no result was read. It is not a
   pass. `blocks-ci` is always unknown in a checkout, because only GitLab knows whether its job
   may fail; the fleet report scores it.

   ```sh
   seikika report .seikika -o json | jq '.scores["frontend-lint"]'
   ```

2. **Pick the lowest level's failing rules first.** Bronze before silver before gold. Each
   rule's `evidence` names the file or line, and its `fix` gives the command. Fix in this order:

   | Rule | Change |
   |---|---|
   | `linter-configured` | Add `eslint.config.js` spreading the org config (`fix` names it). |
   | `supported-version` | `npx @eslint/migrate-config .eslintrc.json`, then upgrade ESLint. |
   | `measured-clean` | `eslint --fix .`, then fix what remains by hand. Bulk-suppress only with the owner's agreement: `eslint --suppress-rule <rule>`. |
   | `blocks-ci` | Include the shared lint job; remove `allow_failure` once the errors are gone. |
   | `measured` | Use the shared lint job, which keeps `eslint-report.json` as an artifact. |
   | `guarded-before-commit` | husky and lint-staged (`eslint --fix` on staged files), or lefthook. |
   | `agents-know-the-command` | Name the lint command in `AGENTS.md`. |
   | `org-rules` | Spread the org config. Do not turn its rules off. The shared job keeps `--print-config` so CI can read them. If the linter cannot load them (Biome), ask the platform team for a waiver. |
   | `suppressions-paid-down` | Fix suppressed violations, then `eslint --prune-suppressions`. |

3. **Do not game a rule.** Never add `eslint-disable` comments, turn an org rule off, or loosen
   a level's rule to pass. A `measured-clean`
   that passes because a rule was disabled is a regression the reviewers will see.

4. **Re-score after each change** with the command from step 1. Confirm the rule you targeted
   now passes and no other rule got worse.

5. **Record the gain with the ratchet.** Commit `.seikika/results.json`, so CI fails any later
   change that lowers a level:

   ```sh
   seikika report .seikika --baseline .seikika/results.json --update
   ```

6. **Hand off.** Report the level before and after, the rules fixed, and any you could not fix,
   with the reason. Gold also needs the default-branch pipeline to publish a current result.
   Until it runs, the fleet report shows the older level.
