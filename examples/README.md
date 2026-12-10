# Publish a worked example

For a local software catalog with shared standards, overlapping views and typed dependencies,
follow [Catalog software assets and reuse a standard across kinds](mixed-software-inventory/README.md).

Place a runnable example under `examples/<slug>/`. Add a `story.md` there to publish it in the
[examples directory](https://seikika.com/examples/). The directory name becomes the URL slug.
The site validates the frontmatter and renders the same Markdown an engineer reads in the checkout.

```yaml
---
title: Audit CI across a GitLab group
description: Score projects before repository adoption and verify a proposed fix.
tool: GitLab CI Lint
fixtureReport: true
evidence:
  label: Acceptance workflow history
  url: https://github.com/seikika/seikika/actions/workflows/ci.yml
---
```

Describe the reader, starting state, commands, expected observations, one failure, and the
limits of the evidence. The evidence link is optional. Set `fixtureReport: true` to have the site generate an
openable scorecard from the example’s manifest and fixtures during each docs build. The build
validates the manifest and runs its fixture assertions before publishing the scorecard. Label a fixture, local run or CI run
precisely. Keep fixtures and acceptance assertions with the example. Build the docs with
`pnpm docs:build` and open `/examples/<slug>/`. Removing the story removes its directory entry
and detail route on the next build.

For a scenario that needs the real disposable GitLab CE instance, place an
`acceptance-gitlab.py` in the example directory. The existing GitLab acceptance CI job
discovers and runs each such script after setting up the CLI, connector and harness. It publishes files the scenario
writes to `EXAMPLE_REPORT_OUT` in the `gitlab-example-reports` artifact.

[Example standards](../docs/design/example-standards.md)
