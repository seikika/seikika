---
title: Build Seikika
description: Build from source, run the checks, and contribute changes to Seikika or its documentation.
sidebar:
  order: 1
---

If you’re changing Seikika itself, start here. These guides cover the source code, first-party connectors and public docs. To change your own portal, see [Build a portal](/operators/).

Test whether a change helps a team make better software. For a new rule, try both a passing and a failing case and check that a contributor can act on the finding. [Project charter](/philosophy/)

To decide whether a change belongs in the core, a connector or a package, read [What belongs in the core](/maintainers/architecture/).

## Build and test a change

Follow [Run Seikika locally](/start/run/) to build and validate the reference portal. It contains fixtures and expected results for entities, scorecards, permissions, and action options. If a behavior change alters those results, review the difference before updating them.

Run the checks for the code you changed from the repository root. Use the mise setup from the build guide.

```bash
mise exec -- cargo fmt --all --check
mise exec -- cargo clippy --all-targets --locked -- -D warnings
mise exec -- cargo test --locked
```

Use the [repository working rules](https://github.com/seikika/seikika/blob/main/AGENTS.md) for the project's acceptance checks, tool pins, and decisions.

## Contribute to the docs

1. Find the page under `npm/site/src/content/docs/`. Follow the [documentation style guide](/maintainers/writing/) and verify any changed command with the stated version.
2. With the checkout's tools installed through mise, run the site checks from the repository root. Build the CLI first because the site reads its help output.

   ```bash
   mise exec -- pnpm install --frozen-lockfile
   mise exec -- pnpm --filter seikika-site check:cli-docs
   mise exec -- pnpm docs:build
   ```

3. Run `mise exec -- pnpm --filter seikika-site preview`. Check the rendered page, local links, headings, and code blocks. Review the change on a narrow screen and check that you can use the page with a keyboard.
4. Identify the decision the reader can now make. Include the exact page or heading, the fixture or contract you checked, and the result in your pull request. The [Pages workflow](https://github.com/seikika/seikika/blob/main/.github/workflows/pages.yml) builds the site and publishes changes from `main`.

The [public docs scorecard](/concepts/scorecards/#this-site) checks page structure. The [documentation gap analysis](https://github.com/seikika/seikika/blob/main/docs/audits/public-docs-2026-11-26.md) explains how the docs are evaluated against Backstage and other open-source projects. The [internal capability audit](https://github.com/seikika/seikika/blob/main/docs/audits/internal-capabilities-2026-11-26.md) checks whether readers can use the features Seikika already implements.

## Check the repository standards

Seikika scores its own code, docs, and workflows. Run this check from the checkout root after you install the required tools. The `--skip` flag leaves out the `runner` and `github-actions` connectors, matching how the committed baseline is recorded.

```bash
mise exec -- target/debug/seikika report .seikika \
  --skip runner,github-actions \
  --baseline .seikika/results.json \
  --ci
```

The check compares the current results against the committed baseline. Review the differences before updating it. See the [repository portal README](https://github.com/seikika/seikika/blob/main/.seikika/README.md) for the full check and tool setup.

Report bugs and propose changes in [GitHub Issues](https://github.com/seikika/seikika/issues). For vulnerabilities, follow the [security policy](https://github.com/seikika/seikika/security/policy).

## Check a package or schema before release

Build Seikika and its connectors from source with `cargo build`. The schema recipe reads the maintainer connector, which is not released and exists only in a source build. From the repository root, check the saved manifest or schema. Replace the example entity path with the one you changed.

```sh
seikika skills check .seikika/edit-package/recipe.json package-json:npm/site/package.json
schema=crates/seikika-model/schema/connector-messages.schema.json
seikika skills check .seikika/edit-schema/recipe.json "json-schema:$schema"
```

On a failed rule, use the reported evidence and fix, save the change and rerun. A gold result covers the declared rules.

For an npm package, run the actual package check and confirm it fails on a temporary broken implementation. For a protocol schema, run the reference validator against both a permitted message and one missing a required field, such as a `run` command without its `run_id`.

Record what the consumer accepted and rejected. Each recipe links the owning guide and lists the manual review steps.
