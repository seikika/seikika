# Can an operator choose a standards package?

On November 30, 2026 the marketplace contained fourteen first-party standards packages. At revision `009e61ac` every package had a setup guide. The directory offered a short description per package, and readers often had to follow a repository link to inspect an input or figure out what a result meant. None of the fourteen had a dedicated public parameter page, a separately labeled worked-example page or a fixture screenshot in the marketplace. The earlier audit covered the original nine listings. [Earlier directory audit](package-directory.md)

![The directory shows two decisions per package in the Code health group.](evidence/package-marketplace-directory.png)

## What the market suggests

| Source | What a reader can do | How that changes this directory |
|---|---|---|
| Terraform Registry | Inspect the module version, inputs, outputs and examples before copying a module block. [Finding and using modules](https://developer.hashicorp.com/terraform/registry/modules/use) | Put the manifest version beside each listing. Show the immutable Git source separately. Generate the complete parameter table so the adoption decision survives changes to the README. |
| GitHub Actions Marketplace | Discover actions by task, then examine their inputs and copy a versioned invocation into the workflow. [Finding and customizing actions](https://docs.github.com/en/actions/how-tos/write-workflows/choose-what-workflows-do/find-and-customize-actions) | Group listings by the team's work. Keep two supported decisions visible on the card so the first example cannot define the whole package. |
| Artifact Hub | Inspect chart metadata and read a security report tied to the scanned artifact. [Chart metadata](https://artifacthub.io/docs/topics/repositories/helm-charts/) · [Security reports](https://artifacthub.io/docs/topics/security_report/) | Source settings from the shipped artifact and identify the revision behind a screenshot. Distinguish evidence from a packaged fixture, an adopting checkout and a live provider. |

April Dunford's positioning method asks what a buyer would use instead and which differences matter to that buyer. Here that means comparing a textual pattern, a structural Semgrep rule and an existing SARIF-producing scanner by the evidence each can return. Jobs to Be Done shifts the unit of comparison from the tool to the progress someone is trying to make. A file-size campaign owner deciding where to refactor and a reviewer deciding whether a patch can land have different jobs even though both read line counts. Diátaxis supplies the editorial distinction between the exact reference and the guided example. [Obviously Awesome](https://www.aprildunford.com/books) · [Christensen Institute on Jobs to Be Done](https://www.christenseninstitute.org/theory/jobs-to-be-done/) · [Diátaxis reference](https://diataxis.fr/reference/)

## Inventory review

For each shipped manifest, read the prior listing, identify two decisions supported by its artifacts, then replay one decision with the matching test portal. The evidence column names what to look for in the linked public example. Each example includes the commands, expected observation and next action.

| Package | Selection question the existing listing left to the reader | Evidence in the revised guide |
|---|---|---|
| File size | When should a team schedule debt reduction versus block a change? | Compare a file's excess lines with the baseline or prioritize the repository campaign. [Fixture](../../npm/site/src/content/docs/packages/file-size/example.md) |
| Pattern count | Will a text rule cover a migration and an approved exception? | Locate remaining call sites or exempt the approved helper while inspecting its callers. [Fixture](../../npm/site/src/content/docs/packages/pattern-count/example.md) |
| SARIF | Who fixes a finding and who chooses the suppression policy? | Inspect the scanner's rule and location, then choose whether suppressed findings count. [Fixture](../../npm/site/src/content/docs/packages/sarif/example.md) |
| Semgrep | Does the operator have an existing scanner report or a structural rule to enforce? | Apply a Semgrep rule and distinguish an active match from two inline suppressions. [Fixture](../../npm/site/src/content/docs/packages/semgrep/example.md) |
| Shell | Will formatting repair the reported defect? | One script has SC2155 but passes formatting. Another fails formatting and passes lint. [Fixture](../../npm/site/src/content/docs/packages/shell/example.md) |
| GitHub Actions | Which choices need access to remote run history? | Workflow files expose action pins. Branch history shows eleven consecutive failures. [Fixture](../../npm/site/src/content/docs/packages/github-actions/example.md) |
| Local code review | What can a later maintainer verify about the author's review? | A missing trailer fails the committed-diff check. The operator can also review the staged candidate before committing. [Fixture](../../npm/site/src/content/docs/packages/local-code-review/example.md) |
| OpenSSF Scorecard | Should an inconclusive check become a CI gate? | Compare a six-point pinning gap with an unknown Fuzzing result. [Fixture](../../npm/site/src/content/docs/packages/openssf-scorecard/example.md) |
| Infrastructure | Is the missing evidence about promotion or recovery? | The partial stack reaches bronze with an unknown preview. Durable targets have a separate recovery scorecard. [Fixture](../../npm/site/src/content/docs/packages/infrastructure/example.md) |
| Service catalog | Is a service declaration enough to investigate an environment? | Follow the declared owner or inspect a matched environment's observed schedule, including an observed empty trigger list. [Fixture](../../npm/site/src/content/docs/packages/service-catalog/example.md) |
| SRE | Can a prepared service still be burning its error budget? | Checkout reaches bronze for readiness while its health observation records a burn rate of 15. [Fixture](../../npm/site/src/content/docs/packages/sre/example.md) |
| pnpm and Expo | What sets the app scope, and which toolchain owns a failing check? | Inspect repeatable workspace installs or identify the two competing EAS files. App paths come from Workspace connector configuration. [Fixture](../../npm/site/src/content/docs/packages/pnpm-expo/example.md) |
| Storybook | What evidence does a project have before relying on its accessibility tests? | Inspect project configuration and the separate accessibility and CI wiring. Running the actual stories is the next check. [Fixture](../../npm/site/src/content/docs/packages/storybook/example.md) |
| Meta-scoring | Is a standard missing a test or does its human review need repeating? | Identify fixture coverage independently from an assessment whose rubric changed. [Fixture](../../npm/site/src/content/docs/packages/meta-scoring/example.md) |

## Result and limits

Each of the 14 packages has two supported decisions on the directory and overview, a manifest-backed reference, and a worked example with a screenshot from its own report. The 14 manifests declare 102 parameters in total. All 14 fixture portals validated and their 76 assertions passed. The Expo audit corrected a misleading parameter description. Its compatibility key is accepted, while actual app selection happens in the adopting Workspace connector. The other packages already supplied evidence for two jobs.

The review measures coverage, fidelity and navigation. Independent operators have yet to test whether they choose a suitable package faster. Provider observations in these examples are fixture records. Production access, freshness and permissions remain adoption checks. [Publication criteria](../design/package-field-guides.md)
