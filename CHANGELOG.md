# Changelog

## Unreleased

## 0.5.0

### Minor Changes

- Discover applicable tools and new file types. Compare a team's required capabilities against current-revision execution evidence from its existing tools. Publish per-team coverage and implementation counts in the portal.
- Expose portal-defined consumer checks for paths in preflight. Verify first-party package fixtures and published guide navigation locally. Collect executable-bit coverage from saved Super-Linter v9.0.0 worker results.
- Track every merged release candidate and assess its release retrospective in the maintainer audit.

## 0.4.0

### Minor Changes

- Plan releases across Cargo, npm, Seikika packages and Actions. Version Packages explains inferred changes, embedded outputs and publication prerequisites.
- Scorecards can require a reviewed inventory of expected subjects. Reports identify missing or skipped subjects, and the gate refuses to record an incomplete baseline.
- Assign scorecards and rubric assessments to lifecycle stages and inspect the results in the CLI or exported portal. Reuse current criterion judgments across stages.
- SARIF consumers can pass a portal-relative expectedInventory roster to check that every enrolled file received a score.

### Patch Changes

- Clarify that skills preflight takes one file or one catalog entity per invocation.
- Attach SARIF findings to the covered file when its artifact URI contains escaped characters such as spaces. Path preflight now shows the scorecards for files already observed by a local runner connector.
- Require explicit shared authentication and authorization settings, coordinate catalog permissions across replicas, and persist action confirmation and recovery before reporting success.

## 0.3.0

### Minor Changes

- Include observed failing-rule evidence in preflight for collected subjects. The benchmark authoring standard uses this field to surface the registered practice command when the current draft needs calibration.
- Allow operators to bundle trusted catalog field renderers and named entity layouts into the live portal, Astro reports and single-file CLI reports. Include a framework-neutral authoring contract and React, Svelte and Vue examples.
- Expose versioned editorial assessments beside structural writing scores, including scoped rubric coverage, stale evidence, and actionable review briefs.
- Compile reviewed scorecards and guide sections into task skills, check installed skills for drift, and inspect a working draft through a focused portal.
- Show the configured scope, owner, rule conditions, rationale and repair in generated skills. Return a structured skipped result when a collected entity is exempt.
- Compose independent GitHub Actions for CLI setup, baseline enforcement, and static repo-portal builds.
- Add `seikika init` to choose first-party connectors and standards packages and write a starter portal manifest. Use `seikika init --yes` to set up the Workspace connector and a Markdown link check in scripts.
- Challenge the governing requirement behind an adoption decision or definition and prepare a hearing draft for its maintainer, operator or package author.
- Declare local component portals in a monorepo, validate their standards tree,
  and compose their independently scored reports. GitLab project records now
  expose the project ID and full owning namespace.
- Discover path and entity obligations before editing with `seikika skills preflight`. Generated skills use the same command and can name a separate CI portal. The lookup also resolves the meta standards for definitions in a portal manifest and its local file includes.
- Explore federation sources, team ownership and catalog relationships with reusable disclosure tables and directed graph neighborhoods. Group visible entities by properties and relationships and retain a reader's view across navigation.
- Show the resolved scorecard description in compiled skills so an operator's configured thresholds appear in the agent's instructions.
  
  The operator plugin includes a procedure for authors and operators to select, author and test a standard-derived skill in a consuming checkout.
- Let portal adopters challenge or reject a versioned standard from any source, review the evidence, and independently govern a scoped local gate. Report deliberate rejection and verified recovery across federated portals.
- Show configured Cloudflare Cron Triggers alongside Worker deployments in a service environment. Operators can enable the new read with `includeSchedules`.

### Patch Changes

- Preserve federation scope and alias observations, distinguish identically named filters, and find scoped results across live search pages. Report conflicting component publication keys and validate organization inventory in compact reports.
- Merge the rolling Version Packages PR to release its changed npm packages and portable artifacts after main CI and the release checks pass. Check registry checksums against the approved packages before resuming an interrupted release.
- Plan independent npm package versions alongside portable releases, including internal workspace dependencies. Version Packages preserves a generated branch when opening its pull request needs a maintainer.
- Generated authoring skills defer to the operator's discovery policy and recommend preflight when scope is uncertain.
- Prepare Version Packages candidates with the upstream Changesets planner. Preserve multiline release notes and update internal npm dependency ranges when required.

## 0.2.1 — 2026-11-26

- First GitHub release under the Seikika name. Toolbox users should update the CLI and connector names, manifest headers, environment variables, and report-action references together. The release includes the portal and report UI, public SDK and package guides, and a mise starter that pins the CLI and workspace connector to the same version.

## 0.2.0 — 2026-11-26

- Build the hosted portal and offline report from Astro and Vue. The report uses the same shared entity and scorecard components as the live portal. Publish the report and UI Storybook with the docs. Embed the Astro builds in Seikika so the binary and offline report can run without a JavaScript build tool.
- Scorecards and rules take a `rationale` and `links`, manifests group kinds with `kindGroups`, a kind may carry a reader-facing `title` (the `sarif` package sets it through `kindTitle`), and every rule has a computed basis (measured or agent-judged). Every package scorecard and rule now says why it exists. The HTML report gains Tracks, kind groups in the catalog, rule pages, Measured and Agent-judged badges wherever a result is shown, and a Compare view that explains its verdict and how it was measured. The markdown report and the ratchet's gate summary mark agent-judged rules with ✦. Links are titled by what they say rather than by a decision id, and the HTML report drops parentheticals that only cite internal ids or doc paths. The overview marks standards at their top level and names a standard that caps the repository level; a level that rests on unrun checks is drawn as provisional everywhere; no page scrolls sideways on a phone. A kind page says why some of its entities are not scored, and the design-audit capture counts WCAG 2.2 rules such as target size.
- Rename the project, CLI, package identifiers, portal manifests, protocol fields, environment

## 0.1.1 - 2026-11-21

### Added

- `packages/pnpm-expo` (0.1.0): `pnpm-workspace` and `expo-app` scorecards for pnpm monorepos and Expo apps (D01M7Y6X38AERPBT0YH1AG5TBRD).
- Workspace connector facts: `jsWorkspace` → `js-workspace` records; `expoApps` globs → `expo-app` records (`packageManager`, linker, mise, frozen CI, EAS, doctor-in-CI).

## 0.1.0 - 2026-11-21

First installable release (D90).

### Added

- Attested per-platform archives and shell/PowerShell installers for `seikika` and the first-party connectors (`github`, `git-files`, `runner`, `workspace`, `scim`).
- Container image workflow (`ghcr.io/<owner>/seikika:<version>`) built from the Linux archives.
- `actions/report` input `seikika-version` to download checksum-verified binaries instead of compiling.
- Repo portal starter (`examples/repo-portal-starter`) and packages (`packages/github-actions`).
- `seikika install` / `seikika doctor` for released executable connectors and declared tools.

### Notes

- M0–M4 are implemented; M5 (actions) and M6 (hosted operator loop) are paused while repo-level value is proven.
- Homebrew, npm and aqua install channels are not shipped in this release.
