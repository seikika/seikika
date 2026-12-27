# Repo Portals: Seikika Without a Server

*Status: built 2026-11-20 (D66); the static-site extensions in §5 are proposals. A **repo portal**
is a Seikika manifest in one repository, run by `seikika report` locally and in CI. Seikika for
Seikika ([portal/](../../.seikika/README.md)) is the first one. It is the leaf of
[federation](./federation.md) and the first step of the go-to-market path. Proving its value is the
current focus: [repo-value.md](./repo-value.md).*

---

## 1. Conclusion

A team can adopt Seikika in one repository with no infrastructure:
- a `seikika.yaml`;
- in-image connectors that read the checkout;
- a committed baseline;
- one CI step.

They get the same scorecards a fleet portal would run, with evidence an agent can act on, a
Betterer-style ratchet, and a single HTML page to publish. When the company later runs a central
portal, these repos are already its children ([federation.md](./federation.md) §4, option A).

| Capability | Command | State |
|---|---|---|
| Score the repo | `seikika report [--skip <connector>] [-o md\|json\|html] [--out FILE]` | ✅ |
| Ratchet | `--baseline FILE` (+ `--update`, `--ci`) | ✅ ([ratchets.md](./ratchets.md)) |
| Evidence for failing rules | rule `evidence:` CEL, shown by `report`, `scorecard_status`, `explain`, `scorecard_report` | ✅ |
| Work lists | `seikika scorecard <name> --rule R` / MCP `scorecard_report` (needs `serve`) | ✅ |
| Live, agent-driven loop | `seikika serve` + `seikika mcp`, with refreshes that report what changed | ✅ |
| Static publishing | `report -o html`: one self-contained page. `report -o web`: the same page plus `<seikika-report>` and its JSON, so a host fills header, nav, and footer slots | ✅ (§4); a multi-page site is a proposal (§5) |
| **GitHub Actions** | Set up the CLI, ratchet, or build a static portal in separate steps. Use `actions/report` for the bundled workflow. | ✅ (D69, [D01M8DGVXNG05GF6W3996FEFT6C](../decisions/D01M8DGVXNG05GF6W3996FEFT6C.md), §6) |
| Readers for existing ratchets | Betterer results files; ESLint, PHPStan and basedpyright baselines | Betterer ✅; others proposed (ratchets.md R2) |

## 2. What runs where

```
seikika report .seikika --baseline .seikika/results.json --ci
  ├─ for each in-image connector (in parallel, except --skip): spawn, send one resync, collect records
  ├─ full recompute (the same pipeline as serve)
  ├─ compare with the baseline: worse → exit 1; stale under --ci → exit 1; --update → write
  └─ print md / json / html
```

- **Remote connectors are skipped** with a note, since they push to a server.
- **Native values** (fields edited in a portal's UI) don't exist without a server. A repo portal's
  facts come only from its files and commands.
- **There is no authorization.** `report` runs as whoever runs it and shows everything (§4).

## 3. Making it cheap in CI

| Concern | Approach |
|---|---|
| Slow connectors (tests, builds) | Split them into their own connector and `--skip` them in the ratchet step. Seikika for Seikika runs `workspace` + `surfaces` (about 1 s), and its `runner` (tests, clippy, MCP trace) only in full runs |
| Deterministic baselines | Results are pure functions of the files. Keep time-dependent data (`lastChange`, durations) out of rules that the baseline records |
| Merge conflicts in the baseline | Rerun `--update` on the merged tree; never hand-merge |
| Pre-commit | A hook running `seikika report --skip runner,github-actions --baseline … --update` (documented; packaging is ratchets.md R4) |
| Tools a rule needs (zizmor, actionlint) | Install the pinned versions in CI; where they're missing, their rules are `unknown`, reported but not compared, and `--ci`/`--update` refuse unless the rule's `dataFrom` connector was skipped ([github-actions-standards.md](./github-actions-standards.md) §4, D01M7Y5VWKW5TDS0VQWZFPRQ27N) |

## 4. One page to publish: `report -o html`

**What it is.** A single self-contained HTML file. It embeds:
- the report as JSON (portal, snapshot, scorecard definitions, scores, and a slim `catalog` of
  entity ids by kind);
- the `<seikika-report>` element: three modes — **Overview** (fleet health), **Catalog** (kinds →
  entities → scores), and **Scorecards** (level bars, filters, and every rule outcome with fix and
  evidence on failures) — see [report-ux.md](./report-ux.md) (D01M7XY1QYKW2D0HMSG50R0XTQH);
- light and dark themes;
- a layout that works at phone width.

There are no external requests. The page is large because it inlines the full score evidence.

**Why one file.** Storybook's `storybook build` emits a static directory that teams host on GitHub
Pages or Chromatic (secondary). A repo portal wants the same "build once, host anywhere" property
with even less: one file can be:
- a CI artifact;
- a GitHub Pages page;
- an attachment on a PR comment;
- a shared Claude artifact;

and it never goes stale relative to the commit it describes.

**Publishing recipes**

| Where | How |
|---|---|
| CI artifact | `seikika report … -o html --out report.html` and upload it |
| GitHub Pages | The same, in a Pages workflow on the default branch |
| PR | Upload it as an artifact and link it from the ratchet's summary comment |

**Hosting it in another site.** `seikika report -o web --out DIR` writes `report.json`,
`seikika-report.js`, and a standalone `index.html`. An Astro site imports
[`@seikika/astro-report`](../../npm/report-ui/README.md) with that JSON and can supply its own Astro
layout. The integration and the hosted portal share the Vue entity and scorecard views. The CLI
uses the same integration to produce its offline HTML document.

**Visibility.** A local report has no caller. The entity overview exports fields declared visible
to the general catalog audience. Other report content can include evidence and findings from the
whole snapshot. Publish only data approved for the site's readers and use the hosted portal for
viewer-specific permissions.

## 5. Proposed: a static site, and static federation

| # | Proposal | Why |
|---|---|---|
| S1 | `seikika report -o site --out DIR`: an index plus one page per entity (fields, provenance, relations, scores, evidence) | Browse a repo portal like the minimal UI, offline |
| S2 | **Static federation:** an index page that loads several children's `report -o json` files (by URL or path) and shows them together, like Storybook composition (secondary) | A "parent" with no server, the minimal answer to [federation.md](./federation.md) FQ5 |
| S3 | Embed the snapshot id and git commit in the page; link entities to files at that commit | Every claim on the page is checkable |

## 6. GitHub Actions for the operator SDLC

Copy the starter to `.seikika/` or initialize a repo portal with `seikika init`. Choose the
steps that match the job.

| Action | Job boundary |
|---|---|
| [`actions/setup`](../../actions/setup/README.md) | Set PATH for later steps. Accept a published CLI version or prebuilt directory. Run validate, test, and other CLI commands directly. |
| [`actions/ratchet`](../../actions/ratchet/README.md) | Compare against a committed baseline. Give the caller a failed step, structured verdict, annotations, and Markdown evidence as appropriate. |
| [`actions/build-portal`](../../actions/build-portal/README.md) | Generate a host-ready directory, independent of baseline contents. Use the caller's artifact or deployment steps. |
| [`actions/catalog-check`](../../actions/catalog-check/README.md) | Run `seikika catalog check` on a pull request to a repository with Backstage catalog files. It needs no portal in the repository. |
| [`actions/report`](../../actions/report/README.md) | Keep one step for scorecards, baseline management, artifacts, and a cached source build. |

Keep baseline updates explicit. Run `seikika report --baseline … --update` or the bundled
action's update mode, review the result, and commit it. For pull request scoring, use
`pull_request` and read-only checkout permissions. A portal can run commands in the checkout.
Grant publication credentials to the deployment job on a trusted ref.

The required consumer pilot runs the bundled action from a cached source build. It exercises
the independent actions and checks that strict mode rejects an unrecorded improvement,
regression-only mode allows it, and a real regression fails both gates. The HTML and web
builds leave the baseline unchanged. The pilot also checks that setup rejects a release
archive with a mismatched checksum. [Consumer pilot](../../.github/workflows/ci.yml)

After a stable release, the consumer smoke test installs the published CLI and connectors
on Linux x64 and ARM64. It uses those binaries to enforce the starter's baseline and build
its static portal. The scheduled and manual runs use the starter's pinned version.
[Release smoke workflow](../../.github/workflows/mise.yml)

[Consumer action comparison](../audits/consumer-github-actions.md) ·
[Operator workflow examples](../../npm/site/src/content/docs/operators/ci.mdx)

## Sources

- Implementation: `crates/seikika-cli/src/report.rs`, `report.html`;
  [seikika-for-seikika.md](./seikika-for-seikika.md); [ratchets.md](./ratchets.md).
- Storybook static builds and composition: Storybook documentation (secondary; not re-read in this
  session).
