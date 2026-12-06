---
date: 2026-11-29
pr: 206
commit: c48962bb1f
---

# Project charter entry points

On Linux, from a checkout based on `ee627417`, followed the [project charter](../../npm/site/src/content/docs/philosophy/index.md) from the places each role starts. The public home led to each role guide, and each guide linked to the charter in its opening text.

| Starting role | Additional entry point checked | Decision the reader can make |
|---|---|---|
| Maintainer | Followed the relative link at the top of `AGENTS.md` in the checkout. | Test whether a rule helps a contributor repair a real defect. |
| Operator | Loaded the plugin’s `init` skill outside the checkout and followed its public audit and charter routes in the local build. | Record a baseline and owner before choosing a package or gate. |
| Package author | Followed the packaged `design-standard-skill` route to the charter. | Ship examples that another team can reproduce and question. |
| User | Opened the hosted-docs route `/agents/reads/` directly in the local build and followed “Seikika project charter.” | Inspect a score and take contrary evidence to its owner. The operator’s local policy determines authority to act. |

Built the docs with `pnpm docs:build` and exercised the nine edited pages in Chromium at 375 pixels. Checked local content links and fragments, keyboard navigation to the charter, and keyboard copying of the first quickstart command. All nine pages passed the six automated `maintainer-site` rules. The CI guide had linked to a removed quickstart heading for the starter files. The page score checks destination files, so checking the rendered fragment separately mattered.

With the Seikika 0.2.1 CLI and Workspace connector built from this checkout, ran the [quickstart](../../npm/site/src/content/docs/start/quickstart.md) in a disposable directory. Both the wizard defaults and `init --yes` created the manifest. Validation and baseline creation passed. Renaming the linked file produced exit 1 and named `portal.md`. Restoring it produced exit 0. In a standalone plugin copy, `skills-ref validate` accepted all 48 skills and the bundled 1.0.0 schemas accepted both plugin manifests. These checks establish local navigation and command behavior. Independent reader comprehension and spontaneous agent discovery remain unmeasured.
