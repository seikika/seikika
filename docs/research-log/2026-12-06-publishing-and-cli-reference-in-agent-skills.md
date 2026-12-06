---
date: 2026-12-06
pr: 402
---

# Publishing and CLI reference in agent skills

Generate the `get` command reference from the shipped CLI and keep the task guidance in the
skill. Keep the writing skill on `skills compile`. The trial could publish its scorecard and
rubric, but the installed skill name changed and the draft check still needed the recipe.

## Paired trials

One fresh agent per arm used the same task wording, source-built Seikika 0.6.0, and a disposable
working directory. The comparison arms used the respective skills from `43d0e470`. Agents chose
skills using the installed descriptions. The read arms used separate unpacked operator bundles
against the same loopback reference portal with fixtures. The writing arms used the same starting
page, with the description removed and a deliberately broken route added.

| Task | Existing skill | Trial skill |
| --- | --- | --- |
| Read `repository:payments-api` with `--fields tier -o json` | Found `get`, returned `"1"` from `git:catalog-info`, and distinguished an unknown entity on the same portal | Same. The missing entity returned `404 not-found` and the CLI exited 1 in both arms |
| Summarize a fixture plan with an authorization-loss gate | Found `review-plan`, put the gate first, and named `group:security` as the responder | Same. Neither agent attempted an acknowledgment |
| Repair the writing draft and request an editorial brief | Found `write-seikika-docs`, repaired both defects, earned gold on the saved page, and received a versioned `writing-quality` brief | Found the published `maintainer-site` skill by description, repaired both defects, earned gold, and received a versioned brief. The published portal report agreed with the recipe-backed check |

The writing fixture initially omitted `crates/seikika-cli/src/rebellion.rs`, a declared review
input. Restoring the pinned source to both checkouts let both agents get a brief. Both agents
reported the old assessment as stale and reproduced an existing campaign example that referenced
`repo-hygiene`, which the linked starter did not declare. Rendered accessibility remained open in
the disposable writing checkouts. These runs cover task behavior in two cases and leave typical
time, token use and wider routing rates open.

## Maintenance and distribution checks

- `python3 scripts/render-get-skill.py target/debug/seikika` reproduced the installed skill.
  Changing the `--fields` description in a controlled copy of the CLI help made the comparison
  fail on that line alone. A synthetic token and portal URL in the environment left the output
  byte-identical. The official `skills-ref validate` accepted all 60 operator skills. Both trial
  bundles validated their plugin and MCP manifests against the vendored Agent Plugins 1.0.0 schemas.
- The writing trial resolved the existing site policy as a temporary package and supplied the
  selected sections of the canonical guide. `skills publish maintainer-site --format skill`
  rendered the rule and rubric details. The published skill took its name from the scorecard.
  Removing `.seikika/writing-skill.json` in a separate copy made the existing `skills check`
  command exit 2. This approach would also need a maintained connection to the writing page
  sections, which the current recipe already provides.
- `skills publish pnpm-workspace --portal packages/pnpm-expo/tests --format json` emitted
  `--entity ENTITY`. Replacing `ENTITY` with `js-workspace:.` returned the applicable scorecard
  and the same guidance record. The file-size consumer rehearsal retained path-based lookup and
  still detected local rule and authoring drift. The pnpm package passed its manifest, fixture,
  site build and browser journey checks with the system Chromium.

[Publishing design](../design/standards-publishing.md) · [Initial pilot results](../../experiments/standards-publishing/RESULTS.md)
