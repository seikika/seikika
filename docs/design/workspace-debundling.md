# Debundling the Workspace Connector

*Status: implemented. Packages now run independent measurement commands.*

[D01MA792GR2F8M6AVHR8VWVGR9D](../decisions/D01MA792GR2F8M6AVHR8VWVGR9D.md)
retires the standalone connector. The [measurement reference](../reference/workspace-connector.md)
covers configuration, migration and direct NDJSON use. The original proposal follows for context.

*Original status: steps 0–3 of §4 are built (D01M94HAJTXVYWXFT058HMQYGA6, 2026-12-06); steps 4 and 5 are
proposals. §7 records where the build departs from the proposal. It extends the extractor review in
[seikika-and-tools.md](./seikika-and-tools.md) §6 (D01M7ZRAJT47W11X5X3FEJ6QTX8) with a destination for
every record kind and a migration order. It is about the box (what `builtin:workspace` carries and
how it is distributed) and about the tools that leave it. Layers: the **maintainer SDLC** does the
split; the **package author SDLC** publishes the tools and packages that come out of it; the
**operator SDLC** is who it is for.*

---

## 1. Conclusion

**Shrink `builtin:workspace` to the checkout and the jig bench, move the box's own plumbing into
connectors named for what they do, move facts only Seikika's own repository reads out of the
operator-facing build, and graduate the reusable extractors into standalone tools carried by
packages.** One rule sorts every record kind:

> A record kind lives where its first outside consumer can get it without taking anything else.

| Destination | What goes there | Record kinds |
|---|---|---|
| **`builtin:workspace`** (kept, narrowed) | The checkout and the jig bench: files, docs, regex counts and captures, declared data, the repository's own files, the Betterer fitting; until steps 4 and 5, also the extractors bound for tools | `file`, `doc` (generic fields), `data` kinds, `repo`, `betterer`; for now `crate`, `dependency`, `workflow`, `action-ref`, `package-json`, `js-workspace`, `expo-app`, `storybook` |
| **`builtin:federation`** (new, from existing code) | How a parent portal finds and reads its children, locally or through the GitHub API | `portal`, `federated-repo`, `federated-workflow` |
| **`builtin:assessments`** (new, from existing code) | The reserved connector for agents' judgements (D79) | `assessment`, `finding` |
| **Standalone tools + packages** | Reusable facts with no existing tool, emitted as NDJSON (facts) and SARIF (spec violations), run by `builtin:runner`, carried by a package | `agent-doc`, `skill`, `plugin` (held by `builtin:maintainer` until then), then the JS facts (`package-json`, `js-workspace`, `expo-app`, `storybook`) |
| **Replaced by existing tools** | §6 of seikika-and-tools.md already decided this; still open | `crate` metrics (clippy JSON), `dependency` (cargo-deny, `cargo metadata`), link and secret checks (lychee, gitleaks), most of `workflow` (zizmor, actionlint) |
| **`builtin:maintainer`** (new, unpublished crate `seikika-maintainer-facts`) | Facts about Seikika's own repository that no operator reads | `connector`, `standard-package`, `json-schema`, `site-page`, `example`, `doc-conventions` (`hasStatus`, `hasSources`, `missingDecisions`) |

What operators gain: a workspace connector with about 10 config keys instead of 33, a reference page
with no "for Seikika's own standards" row, a binary that matches its starter's comment ("reads the
checkout; no network, no build"), and packages that bring the tool they need instead of asking the
operator to configure a shared connector.

## 2. The problem, measured

Measured on `main` at the commit this doc was written on (counts from `wc -l` and `grep` over the
crate and the repository's manifests).

| Fact | Value |
|---|---|
| Lines of Rust in `crates/seikika-connector-workspace/src/` | 10,975 in 23 modules; `main.rs` alone is 2,029 |
| Lines when [seikika-and-tools.md](./seikika-and-tools.md) §6 reviewed it | about 6,600 |
| Record kinds it can emit | 25 (plus any `data` kind) |
| Config keys | 33 |
| Its §7 instruction | "**Not next:** more jigs, more record kinds in the workspace connector" |

The crate grew by two thirds after it was told not to. Nothing enforced the instruction, and the
workspace connector was the only place a new fact could go without a new crate, a release asset and
a guide.

### 2.1 Three audiences share one binary

| Audience | Modules | What is wrong with sharing |
|---|---|---|
| **The box itself** (reserved and federation connectors the core injects) | `portals.rs`, `clones.rs`, `github_org.rs`, `org_workflows.rs`, `portal_report.rs`, assessments in `main.rs` | `reserved.rs` and `federation.rs` inject `builtin:workspace` three times under different names (`assessments`, `federation`, `self`). The GitHub API mode links `reqwest` and the GitHub App client into a connector the starter describes as "no network". A panic in a page extractor stops federation |
| **Seikika maintainers only** | `connectors.rs`, `specs.rs`, `site.rs`, `examples.rs`, decision-id checks in `main.rs` | They read `crates/seikika-connector-*`, `crates/seikika-model/schema/`, Starlight plus `.seikika/writing-scope.json`, and our `D…` decision ids. The default `schemaSources` names our own crate. The generic `doc` record carries our doc conventions (`hasStatus`, `hasSources`, `missingDecisions`) for every operator |
| **Any repository** | `rust.rs`, `deps.rs`, `workflows.rs`, `npm.rs`, `js_workspace.rs`, `expo.rs`, `storybook.rs`, `skills.rs`, `agentsmd.rs`, `plugins.rs`, `repo.rs`, `betterer.rs`, `data.rs`, files and docs in `main.rs` | Useful, but none runs without the box, so none passes take-it-out (B1). An operator who wants AGENTS.md facts takes federation, Starlight and `syn` with them |

### 2.2 Who reads each kind

From the `records:` lists and package fragments in this repository. "S4S" is
[.seikika/](../../.seikika/README.md); "examples" covers `examples/` and `experiments/`.

| Kind | S4S | Packages | Examples and experiments | Verdict |
|---|---|---|---|---|
| `file`, `doc`, `repo` | yes | `file-size`, `pattern-count`, `shell` (`file`) | 6–9 portals | General: keep in the box |
| `workflow`, `action-ref` | yes | `github-actions` | 5 portals | General: shrink per §6 |
| `js-workspace`, `expo-app`, `storybook` | `storybook` only | `pnpm-expo`, `storybook` | `out-of-box` | General: one ecosystem, one tool |
| `betterer` | no | none | none | General fitting with no consumer yet |
| `portal`, `federated-repo`, `federated-workflow` | no | `meta-scoring` (`portal`) | federation examples | Box plumbing |
| `assessment` | yes | `meta-scoring` | none | Box plumbing (reserved) |
| `skill`, `agent-doc`, `plugin` | yes | none | `github-org-federation` (`skill`) | Reusable, unproven outside: extract on first consumer |
| `crate`, `dependency`, `package-json` | yes | none | `graphify-monorepo-ab` (`crate`) | Reusable, but existing tools cover most |
| `connector`, `standard-package`, `json-schema`, `site-page`, `example` | yes | none | `connector-scaffold` (`example`) | Seikika's own |

The crate is already close to separable. Apart from `main.rs`, the only module several others use is
`hygiene.rs` (the secret and hidden-character floor, used by 8 extractors). `github_org.rs` uses
`repo.rs`, and `connectors.rs` uses `rust.rs` and `site.rs`. `main.rs` is the coupling: one
`Workspace` struct with 32 fields, one config parser and one `Source` impl that walks every source.

## 3. Destinations in detail

### 3.1 `builtin:workspace`: the checkout and the jig bench

It keeps what [seikika-and-tools.md](./seikika-and-tools.md) §4 calls the jig bench, plus the facts the
box needs about the repository it sits in.

| Keeps | Config keys | Why the box |
|---|---|---|
| `file` and `doc` records, `counts`, `captures`, `lastChange`, `exclude` | `root`, `exclude`, `lastChange`, `files`, `docs`, `counts`, `captures` | The jig bench: quick facts before a tool exists |
| `data` kinds | `data` | Declared records: facts that live in the repository as data (D87) |
| `repo` | `repo` | CODEOWNERS parsing is ownership, which is the box's ([seikika-and-tools.md](./seikika-and-tools.md) §6) |
| `betterer` | `betterer` | A fitting for an existing tool's output, the right kind of code |

`doc` keeps `path`, `title`, `words`, `links`, `brokenLinks`, `codeSpans`, `counts`, `captures` and
`lastChange`. `brokenLinks` stays until lychee replaces it (§3.4). The three S4S conventions leave
(§3.5). `crates` should stop defaulting to `true`, so that a non-Rust repository no longer runs
`cargo metadata` unless it asks; that waits for step 4 (§7).

**Guard against regrowth:** a test in the crate asserts the exact list of record kinds its
capabilities declare. Adding one fails the test, and the test's message points at this doc. That
turns §7's "not next" into a check.

### 3.2 `builtin:federation` and `builtin:assessments`: the box's plumbing, named

These are moves, not rewrites. The modules go to their own crates with the same records and config.

| Connector | Modules | Injected by | Network |
|---|---|---|---|
| `builtin:federation` | `portals.rs`, `clones.rs`, `github_org.rs`, `org_workflows.rs`, `portal_report.rs`, plus the `repo.rs` parser as a library | `federation.children` (`seikika-model/src/federation.rs`), and by hand for `githubOrg` | Yes: `git clone` and the GitHub API |
| `builtin:assessments` | assessment reading and checking from `main.rs` | `seikika-model/src/reserved.rs` | No |

The `self` connector that `federation.rs` injects for a portal's own `repo` record stays on
`builtin:workspace` with `repo: true`. Shared parsing (`repo.rs`'s CODEOWNERS and README facts, and
`hygiene.rs`) moves into `seikika-connect` behind a `facts` module, so the workspace, federation and
any extracted tool report the same shapes from the same code.

### 3.3 Standalone tools, carried by packages

Per [seikika-and-tools.md](./seikika-and-tools.md) §4 step 3: a standalone tool with standard output,
useful without Seikika, that Seikika runs through a slot.

**Shape of each tool:**
- Its own crate and binary, with a neutral name (for example `agentsmd-lint`, `skill-lint`,
  `plugin-lint`), so it reads as a tool rather than as part of Seikika.
- Its own config file, read by the tool. Seikika passes no flags the tool's own file couldn't hold
  (B1).
- Two outputs. `--format sarif` reports what the spec forbids (invalid frontmatter, a broken link,
  an alias that doesn't point at `AGENTS.md`). `--format ndjson` reports facts as Seikika records
  (counts, sizes, which commands appear in CI). The tool owns conformance; the package owns policy
  thresholds over the facts (B2).
- Built and released by `dist` beside the connectors (D90), and installed through `tools:` like any
  other tool (D01M800DHD0Z1RTPH7CM46GZS3B).

**Shape of each package:** it declares the tool in `tools:`, adds a `builtin:runner` job with
`parse: ndjson` and one with `parse: sarif`, and exports the kinds and scorecards S4S has today. The
runner already routes refreshes by external id to the NDJSON job that produced them, so a 5-minute
freshness works as it does on the workspace connector.

| Tool | From | Package | First outside consumer to wait for |
|---|---|---|---|
| AGENTS.md linter | `agentsmd.rs` | `agent-instructions` | Any pilot repository with an `AGENTS.md` and a harness alias |
| Skill linter (counts and hygiene; the spec part is `skills-ref validate`) | `skills.rs` | `agent-skills` | `github-org-federation`'s `skill` records are the first, inside our own org |
| Plugin linter (the 1.0.0 schema through `check-jsonschema`, plus what the schema can't express) | `plugins.rs` | `agent-plugins` | A second plugin author |
| JS workspace facts (after fitting `expo doctor`, syncpack and knip for what they cover) | `npm.rs`, `js_workspace.rs`, `expo.rs`, `storybook.rs` | existing `pnpm-expo`, `storybook`, and a new `npm` | `out-of-box`'s pnpm portal already is one |

Extraction happens one tool at a time and only with a named consumer, as §7 item 6 of
seikika-and-tools.md requires. Until then the code moves into `seikika-maintainer-facts` (§3.5), so
the operator-facing connector shrinks without waiting for a consumer.

### 3.4 Replaced by existing tools

Already decided in [seikika-and-tools.md](./seikika-and-tools.md) §6 and still open. This proposal
only orders them (§4):

| Extractor | Replacement | Kept |
|---|---|---|
| `rust.rs` | clippy's JSON per lint (`too_many_lines`, `cognitive_complexity`, `unwrap_used`, `missing_docs_in_private_items`) through the SARIF slot | Test counts, if no tool reports them |
| `deps.rs` | cargo-deny and `cargo metadata` | `[workspace.dependencies]` usage, if no tool reports it |
| Links in `doc` and `site.rs`; `hygiene.rs` | lychee (links), gitleaks (secrets), both SARIF | Sidebar reach (Starlight-specific); hidden characters if gitleaks misses them |
| `workflows.rs` | zizmor and actionlint (already run) | Concurrency, timeouts and the `action-ref` inventory |

### 3.5 `seikika-maintainer-facts`: Seikika's own

A crate in this workspace with `publish = false` and no `dist` metadata, so it is never in a release
and never on an operator's reference page. Its binary, `seikika-connector-maintainer`, is a stdio
connector that S4S declares as `builtin:maintainer`, so its records keep the refresh by id and
freshness they had on the workspace connector. The crate lives outside `crates/seikika-connector-*`,
which keeps it out of `maintainer-connector` and the public connector directory. Until §3.3's tools
exist, it also holds `skill`, `agent-doc` and `plugin`, which only S4S reads.

| Record | Why it is ours |
|---|---|
| `connector` | Reads `crates/seikika-connector-*` and our public guide routes |
| `standard-package` | Reads `packages/*/seikika-package.yaml` and our site's guide routes |
| `json-schema` | Its default `schemaSources` is `crates/seikika-model/src/schema.rs` |
| `site-page` | Starlight plus `.seikika/writing-scope.json`, our writing review |
| `example` | Our `examples/` and `experiments/` write-up conventions |
| `doc-conventions` (new, keyed like `doc`) | `hasStatus`, `hasSources`, `missingDecisions`: our design-doc banner, Sources section and decision ids. S4S's `Doc` kind takes these fields from this record and the rest from `doc` |

If a second repository wants one of these, it graduates as in §3.3. Until then it isn't a product
surface, so it needs no guide, no release asset and no compatibility promise.

## 4. Migration

Each step ends in an executable exit criterion. None changes a score: S4S's ratchet
(`seikika report .seikika --skip runner,github-actions --baseline .seikika/results.json`) must pass
unchanged after each, and so must `examples/reference-portal`, the repo-portal starter and the
federation examples.

| # | Step | Exit criterion |
|---|---|---|
| 0 | **Freeze.** The record-kind list test (§3.1). | The test is in CI and lists today's 25 kinds |
| 1 | **Split inside the crate.** One `Source` per family behind a small trait; `main.rs` becomes config parsing and dispatch. `hygiene.rs` and the `repo.rs` parser move to `seikika-connect`. No behavior change. | `seikika connector test` and the ratchet pass with identical `results.json`; `main.rs` holds no extractor |
| 2 | **Name the plumbing.** Create `builtin:federation` and `builtin:assessments`; point `reserved.rs` and `federation.rs` at them. | `scripts/m5-acceptance.sh`, the `github-org-federation` and `federated-actions` examples pass; `builtin:workspace` no longer links `reqwest` |
| 3 | **Move ours out.** `seikika-maintainer-facts` takes §3.5's records; S4S runs it through the runner. | The ratchet passes; the workspace reference page lists none of §3.5's keys |
| 4 | **Replace** per §3.4, starting with `rust.rs` (clippy already runs in CI). | For each, the same rules pass and fail on their fixtures (`meta-rule`) |
| 5 | **Graduate tools** per §3.3, one at a time, each when its named consumer exists. | Per tool: take-it-out (`scripts/take-it-out.py`) matches; `pnpm --silent verify:package <slug>` passes; S4S consumes it through the package |

**Compatibility.** Steps 2, 3 and 5 remove config keys from `builtin:workspace`. A removed key is an
error at start that names the connector that reads it now (`MOVED` in the crate), so a portal that
still sets one fails loudly instead of silently losing records. The core's own declarations
(`reserved.rs`, `federation.rs`) moved with the code, so a portal that never named these keys
changes nothing but the binaries it installs. Steps 0, 1 and 4 change no configuration.

## 5. Costs and risks

| Cost | Size | Mitigation |
|---|---|---|
| More release assets and longer `dist` builds | Two connectors in step 2; one tool per graduation | Graduation waits for a consumer, so the count grows only with demand |
| More processes per portal | A portal that used one workspace connector for everything runs up to four | Only S4S uses most of them; the starter still runs one |
| Repeated file walks | Each tool walks its own globs | Walking is cheap next to the `git log` history pass, which only the workspace connector does (`lastChange`) |
| Two places for thresholds (a tool's SARIF and a package's rules) | Possible drift | The tool reports only what its spec forbids; levels and counts stay in the package (§3.3) |
| Renamed `package:` values in operator manifests | Steps 2, 3, 5 | A moved key fails at start and names the connector to declare; the core's own declarations moved with the code |

## 6. Open questions

1. **One repository or several for the graduated tools?** Proposed: this repository, separate crates
   and release assets, until a tool has an outside contributor.
2. **Should `repo` move to `builtin:federation` with its parser,** leaving the workspace connector
   purely the jig bench? Proposed: no. A repo portal's own `repo` record is the common case, and it
   needs no network.
3. **Does `betterer` stay** with no consumer? Proposed: yes, as a fitting it costs 114 lines and fits
   the box's purpose. Revisit if it is still unread after the next DX Benchmark that uses a
   Betterer repository.
4. **Is a decision needed before step 1?** Resolved: D01M94HAJTXVYWXFT058HMQYGA6 records steps 0–3,
   minted with step 2, which renames `package:` values operators write.

## 7. As built (steps 0–3)

| Step | What changed | Evidence |
|---|---|---|
| 0 | `the_record_kinds_are_frozen` asserts the narrowed list of twelve kinds; its message names this doc | `crates/seikika-connector-runner/src/legacy.rs` |
| 1 | `main.rs` is config parsing and dispatch; Cargo crates went to `cargo.rs`, doc and file records to `text.rs`. `hygiene.rs`, `repo.rs`, Markdown links, the `git log` history and config globs moved to `seikika_connect::facts` (feature `facts`) | `crates/seikika-connect/src/facts/` |
| 2 | `builtin:federation` and `builtin:assessments`, each its own crate and release asset; `reserved.rs` and `federation.rs` declare them, and the server forwards a GitHub token only to `builtin:federation`. The workspace crate no longer links `reqwest` | `crates/seikika-connector-federation/`, `crates/seikika-connector-assessments/` |
| 3 | `builtin:maintainer` (§3.5) with `doc-conventions` records, which S4S's `Doc` kind merges by path | `crates/seikika-maintainer-facts/`, `.seikika/standards/docs.yaml` |

Departures from the proposal:

- **`builtin:maintainer` is a stdio connector, not a runner job.** A runner NDJSON job would have
  dropped refresh by id for eight kinds with 5-minute freshness.
- **`skill`, `agent-doc` and `plugin` went to `builtin:maintainer`,** not to standalone tools: no
  outside consumer exists yet (§3.3), and S4S is their only reader.
- **`crates` still defaults to `true`.** Flipping it changes what an existing operator manifest
  reports, so it waits for step 4, which replaces most of the `crate` record anyway.
- **No compatibility window** (§4): a moved key fails at start with the replacement's name.

Every record the workspace connector reported for S4S before the split is reported after it by
exactly one connector, field for field, apart from the facts about the crates this change edits.

## Sources

- [crates/seikika-connector-runner/src/legacy.rs](../../crates/seikika-connector-runner/src/legacy.rs): module docs, config keys and record kinds (read for this proposal)
- [seikika-and-tools.md](./seikika-and-tools.md) §4, §6, §7: the box's promises, the extractor verdicts and "not next"
- [crates/seikika-model/src/reserved.rs](../../crates/seikika-model/src/reserved.rs) and [federation.rs](../../crates/seikika-model/src/federation.rs): where the core injects `builtin:workspace`
- [docs/reference/workspace-connector.md](../reference/workspace-connector.md): the operator-facing config surface
- [docs/reference/runner-connector.md](../reference/runner-connector.md): `parse: ndjson`, `parse: sarif` and refresh routing
- [packages.md](./packages.md) and [package-author-sdlc.md](./package-author-sdlc.md): packages that carry tools and connector artifacts
- [examples/repo-portal-starter/seikika.yaml](../../examples/repo-portal-starter/seikika.yaml): the starter's "no network, no build" promise
- Decisions: D79 (assessments), D87 (`data`), D90 and D01M800DHD0Z1RTPH7CM46GZS3B (distribution and tool pins), D01M7Y6X38AERPBT0YH1AG5TBRD (pnpm-expo facts), D01M7YNZFP68W0DR24PEA6T3FVM (Storybook facts), D01M86J769VGE6K5FJJQ76EP4AA (federation children)
