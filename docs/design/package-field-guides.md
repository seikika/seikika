# Publishing a first-party standards package

*Status: Implemented for the fourteen first-party packages on November 30, 2026 (D01M8N0K002F6RRCGYPKVRWNYVY).*

A team trying to stop new lint findings may already have a working linter. Can they keep it? Which output should they collect? What will the next contributor see if a check fails?

Answer those questions for the operators who adopt a package, the people who act on its results and the authors who maintain it. Apply this standard to every shipped `packages/*/seikika-package.yaml`.

## Publication criteria

| Reader question | Required evidence | Maintainer check |
|---|---|---|
| Which package fits my task? | A task group and at least two distinct uses on the directory card and overview. For each use the overview names a reader, the evidence and the decision. | Compare the actions the reader could take. Installing and running the same check is one use. For overlapping packages explain which input, rule language or result would change the choice. |
| What will I have to supply? | Identify the connector, tool, credentials or local input needed for the task. Show the resulting scorecard, kind, finding or campaign. Link the relevant technology. | Follow the input through the package fragment or adapter to the claimed result. State the limits of the evidence, including when missing inputs produce unknown results. |
| Which version am I evaluating? | Show the manifest version, maintainer, source pin and an include or explicit local setup. Explain the lockfile and what must be installed in the consuming portal. | Match the manifest at the documented Git revision to the package being published. Use the specific checkout for fixture commands. |
| Can I configure it? | Give each package a dedicated reference listing every declared parameter, type, description, default or required status, and tightening direction where applicable. Keep connector configuration with the setup instructions. | Render from the shipped manifest. Inspect the consumer of a setting when its effect is unclear. Preserve the distinction between a null default and a required value. |
| What does a result look like? | After the supported uses, link a separate page labeled **Worked example**. Give the starting role, question, runnable commands, fixture entity, expected observation, a real screenshot with equivalent text, and a next action. | Replay the packaged test and report. Find the entity, compare the screenshot with the text, and identify which claims would require a live provider or test on the adopting repository. |
| Can readers get there? | Connect the directory, overview, reference and example. Preserve existing URLs and setup anchors. | Compare directory and sidebar coverage with the manifest inventory. Follow the links with a keyboard and inspect screenshots, parameter tables and page width on a narrow screen. |

If a second decision is hard to name, record the missing job in the audit. Compare the package with the upstream tool or a neighboring package. Extend and test a capability, or reconsider the package boundary, before publishing a second claim. Two tools producing the same result do not establish two different uses.

## Maintaining an entry

1. Add its two evidence-backed decisions, inputs, outputs, limits and upstream links to the [package profiles](../../npm/site/src/data/package-profiles.ts). Place the setup guide, parameter reference and example in the [public directory](../../npm/site/src/content/docs/packages/).
2. With the CLI built from the documented checkout, run `seikika validate packages/NAME/tests` and `seikika test packages/NAME/tests`, replacing `NAME` with the package directory. Run the report command printed on the example and inspect the named entity.
3. Register the example entity and report region in [package captures](../../npm/report-ui/scripts/package-captures.mjs). From the repository root run `node npm/report-ui/scripts/package-captures.mjs` with Playwright Chromium installed. Name the new slug (`node npm/report-ui/scripts/package-captures.mjs SLUG`) to capture only it and leave the other screenshots as they are. Check each changed image against its description.
4. Run `pnpm docs:build` and `pnpm --filter @seikika/astro-report smoke`. The [browser check](../../npm/site/scripts/check-package-guides.mjs) compares the published reference and navigation with the shipped manifests. Review interpretation, distinct uses and wording in the PR. Automated counts alone cannot establish those qualities.

## Sources

- [November 2026 marketplace research and package audit](../audits/package-product-marketing.md)
- [Package author lifecycle](package-author-sdlc.md) and [connector publishing standard](connector-field-guides.md)
- [Publishing decision](../decisions/D01M8N0K002F6RRCGYPKVRWNYVY.md)
