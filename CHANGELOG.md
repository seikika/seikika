# Changelog

## Unreleased

## 0.20.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Check expected subjects for imported scorecards and surface execution gaps in the repository onboarding checklist.

### Patch Changes

- When GitHub's API refuses a dataset's artifact download, the error now gives the HTTP status it reports and says whether the cause was a rate limit, the token's access, a missing artifact or an expired one. It said only `dataset adapter failed` before.
- Assessment quotes and citations in a portal nested in its repository now resolve from the root of the Git checkout everywhere. Before, a report run from inside the portal looked for them under the portal, so its `quotes-hold` check rejected quotes that `seikika assess check` accepted. Briefs and quote errors now say where the paths start.
  
  Outside Git, the report now resolves them from the portal directory, as `seikika assess check` already did, or from its parent when the portal is `.seikika`. A report from an exported tree without `.git` can therefore stop finding files outside a nested portal.
- `seikika assess check --queue` no longer runs connectors that no rubric reads, as the plain check already did. With `--with-briefs`, it still runs them, because a brief can include their facts. It first names them and prints the `--skip` option that leaves them out. Campaign queues run every connector as before.
  
  `seikika assess check --rubric` no longer reports valid assessments of other rubrics as invalid because it left out the connector behind their subjects. It can run more connectors than before. A run manifest now records the connectors a check left out as skipped.
- Entity views in the REST API and MCP now apply the same relationship visibility rules as catalog and graph reads.

## 0.19.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Allow portal owners to require file-size scores for an independent inventory of tracked paths.

### Patch Changes

- Graph queries now expand all neighbors at each depth together, reducing the time to explore highly connected entities.
- Action, refresh, command and native-field routes apply the same visibility check as entity reads.

## 0.18.0

**No portable release.** Only the Node connector shipped. The CLI and
matching connectors stayed at [0.17.0](https://github.com/seikika/seikika/releases/tag/v0.17.0).
See the [release review](.seikika/release-retrospectives/reviews/815.json).

### Minor Changes

- The task-runner package adds an optional inventory for named checks and scorecards for gradual TypeScript, ESLint and Clippy adoption.
  
  The Node connector now references its published retry options type in JavaScript.

### Patch Changes

- Starting several OpenFGA instances in one process no longer fails when two of them pick the same temporary configuration directory.

## 0.17.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Breaking change for checkout packages in 0.17. Packages now select their own measurements. Install the matching seikika-facts utility and runner.
  The new Expo, Storybook and GitHub Actions packages use Node.js 22 or later.
  Move Expo, Storybook and workflow globs into the package parameters. The new
  sources are pnpm-expo, storybook and workflow-inventory. Keep older package pins
  to retain existing source provenance. The workspace executable has retired.

## 0.16.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Package reviews now track configured guide changes. Reassess adapter portability
  and upgrade guidance against the revised criteria. Maintainers can check each
  package guide for a parameter reference and a fixture walkthrough.
- Computed fields can now follow up to six named relations in either direction.
  Backstage operators can see which components provide the APIs a component consumes.
  Upgrade the engine before adopting this Backstage package.
- The operator plugin now offers one optional `seikika` skill. Replace named command
  skills in installer selections and refresh the lockfile. CLI commands and the MCP
  bridge remain available. See the [migration guide](https://seikika.com/agents/operator-plugin/).

## 0.15.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Retrieve pinned datasets from operator-selected directories, HTTP, S3, GitHub Actions or a local adapter. Share verified bytes across reports and assessment reads.
- Require independent publisher signatures and local per-component grants with --dataset-grants. Readers recheck grants on cached and remote dataset reads.
- Opt into incremental evaluation on server refreshes. Use SEIKIKA_DERIVATION=verify to compare results and serve the full recomputation, then choose incremental to reuse unchanged work.
- Preview report inputs and opt into per-connector collection, comparison and coordinated reuse across local reports.
- Route planned input tasks through operator-selected workers with bounded replies, exact inventories, attempt checks and offline replay.

## 0.14.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Export a portal tree once and read its pinned records, native values, assessments and public child reports offline. Use the version 1 dataset format to exchange connector data with Python and SQL or carry original observation packets under an existing plan.
- Capture a private set of portal inputs once and reuse it across offline reports, assessment reviews and local component trees. Read existing store snapshots through a trusted adapter. Keep the same CLI build for capture and replay. Public v1 observation files and ordinary live reports keep their existing behavior.

### Patch Changes

- Compare published checks across federated reports, filter by source fields and trace a result
  back to its publication. Read-only federations with repeated checks open in a searchable
  directory with group comparisons, shareable filters and a link to the operator layout.
- Choose two publications in a federated report to compare matching checks, inspect one-sided coverage and follow each result to its evidence. Save or share the comparison using its URL.
- Keep shared findings from silently opening on a different edition after a reader downgrade. Limit comparison processing to the selected publications and separate report queries from presentation.
- Explore software from its inventory, follow a record to its checks and available actions,
  and review the standards themselves. Shared findings can verify a static report’s data ID.
  
  Correct the explanation of why a rule needs explicit tests for passing and failing examples.
- Read a scorecard or rule, explore its results and inspect the quality of the definition in three linked views. Keep filters when switching views and trace each failed quality check to its evidence.

## 0.13.0

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Minor Changes

- Reuse verified measurements across local and CI reports with `seikika report --observations`. Capture once or import existing results with a trusted plan, compare them with live measurements and re-evaluate current rules without rerunning tools. Existing reports keep their collection behavior.

## 0.12.2

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Patch Changes

- Check a staged portal's effective policy against the serving deployment before a rollout.
  The Cloudflare example also waits briefly for a cold snapshot before retrying an initial catalog read.
- Language classification now uses `seikika-linguist` 0.2.0. `seikika-cli` and `seikika-languages` 0.10.0 to 0.12.1 are being yanked: they bundled `seikika-linguist` 0.1.1, whose `.gitattributes` matcher was translated from git's GPLv2 `wildmatch.c`. Upgrade to this release. `.gitattributes` is now matched by `gix-attributes`, so macros defined in the root `.gitattributes` (`[attr]vendor linguist-vendored`) now apply to linguist attributes, as they do in git.
  
  Linguist's newer definitions add 20 language names, among them ARM Assembly, DAX, HLASM, Maple, PL/I and Vim9 Script. A `languages.registry` entry with one of these names no longer needs a `type`. An entry whose id matches one of them under another spelling now fails `seikika validate` with "would take Linguist's id": rename it to Linguist's name.
- PostgreSQL store startup now limits each migration lock wait to one second and each migration statement to 30 seconds. Shorter database timeouts still apply. If a lock blocks startup, retry after the competing transaction finishes.

## 0.12.1

[Install the CLI and matching connectors](https://seikika.com/start/install/).

### Patch Changes

- Follow the guide links from package listings, actions, plugins and the server image to find setup instructions. Each guide links back to the corresponding distribution or source.
- Show the Seikika repository and its component scores in the organization report. Federated reports can share repeated field origins within a child publication.
- On phones, open All sections to switch report views. The overview brings check
  outcomes higher on the page and distinguishes unassessed items from failures.

## 0.12.0

### Minor Changes

- Add a standalone evidence verifier, an OpenClauseSpec draft and a portal
  runner example. Use `seikika tools overview` for checkout inventory.
  Remove `tools find`, ecosystem suggestions and workflow previews.
  Supply normalized per-file outcomes to coverage in place of native tool reports.

### Patch Changes

- Explore relationships and campaign gaps, save report views locally, compare
  snapshots and print a brief. Keep work checks separate from meta-standards.
  
  Try the public OpenClauseSpec 0.3.0-draft.1 with the independently versioned
  seikika-core library and seikika-verify CLI. See https://seikika.com/start/openclausespec/.
  
  Pass an explicit installer to tools config with --for. In seikika-exec,
  held_before and the first argument of observation now use Option<bool>.
  A historical run with no baseline cannot establish that the action caused
  an observed effect.

## 0.11.0

### Minor Changes

- The languages and open-code-review packages add their facts to the core's `Unit` and `Language` instead of declaring kinds of their own, so a portal shows each project and each language once (D01M9G7X9HH856F7EC2M41ZZ1SE).
  
  - **languages.** `CodeUnit` is gone. Each `units` group names the ecosystem of the core's units it counts (`cargo`, `npm`, `python`, `go`, `standard-package`, `agent-plugin`, or `repository` for `.`), and tokei's `code`, `comments`, `blanks` and `lines` land on `unit:<group>/<path>` under `tokei`. A unit's file count and primary language are the core's, from Linguist. Rename your groups and read `entity.tokei.code` on the Unit. The tokei connector still emits `code-unit` records, so a portal can declare the old kind over them.
  - **open-code-review.** `ReviewLanguage` ("Reviewed language") is gone. `<name>-languages` rates the core's `Language`, with OCR's coverage under `ocr` (`entity.ocr.reviewedFiles` and the rest). The portal needs a `languages` section, even `languages: {}`, and `skipLanguages` takes Linguist slugs, such as `shell` where it took tokei's `sh`. A language tokei counts that Linguist finds in no file is no longer rated.
  - **tokei connector.** `source-file` records carry the `slug` of the Linguist language their counts belong to.
- Reports carry each kind extension's `display` under the kind's `namespaces`, so an extension's fields read in its owner's words: `ocr.reviewedFiles` is "Reviewed by Open Code Review: Reviewed files", not "Ocr reviewed files". On an entity's page, an inbound relation the page does not name reads as the other kind words it and names that kind ("Language · Reviewed file"), after the relations the page names. With both standards and meta-standards in a report, an entity's level counts only the scorecards on its own side, everywhere it is shown: the Overview, its kind's list and roster, and its page's header. A meta-standard that rates a work entity, such as a language profile's own card on Rust, no longer sets its level; the list says which scorecards it sets aside, and the entity's page marks that scorecard's chip "Meta-standard" and lists it last. A scorecard's own level names rank by their height, as their colours do, so Open Code Review's "checklisted" counts as silver rather than gold. The open-code-review package labels a reviewed file's `ocrLanguage` "Language".
- Publish named software inventory collections with shared grid columns and kind-specific cards. Use typed traits to evaluate a shared standard across concrete asset kinds. Declare bounded relationship targets and optional endpoint cardinalities, and navigate imported Backstage dependencies in either direction.
- Reports show what the code is written in. `Language` and `Unit` are listed with the work's kinds rather than in the meta-catalog, because the core now declares them `role: standard` (D01M9EKW8TNHM234TH7H35BRR3J); a scorecard on either is a standard. The overview opens with the share of each language, in Linguist's colours, and names the languages whose files no profile covers. A crate's or package's page says which languages its unit is written in, a language's page shows its place in the whole and links its standards, and the Language list sorts by share.
  
  A kind's `display` takes `sortBy`, the field cards and the grid first sort by (`-share` puts the largest first), and cards now follow the grid's sort. `@seikika/ui` adds `ShareBar` for parts of a whole, a `swatch` on `Badge`, and `sortRows`. Pages of a kind no scorecard rates leave out the scorecard count and level rings.
  
  A field that refers to an entity, such as a unit's primary language, shows the entity's name on cards, in the grid and on its page; `DataValue` takes `entityName` for this. When two kinds link an entity through relations of the same name, its page lists each kind's links separately, titled with the kind. A display label for the inbound side (`^name`) may name a `ref` field as well as a relation.
  
  The `seikika-languages` connector adds `coverage` to each language (`yes`, `missing`, or `not needed` when every file is left out) and `leftOutFiles`, the count of files left out: those an `exclude` entry matches, and generated or `.gitattributes`-vendored files that no dialect names, writes `share` as null for a language none of whose bytes count, such as data and prose, and gives a share below 0.1% to a hundredth instead of rounding it to 0. A language's page names Linguist's generated and vendored counts on their own line, apart from the files left out. Under the language card, the overview says the status and the repository level in one line and links the status card below the inventory.
- A scorecard can declare `role: meta` or `role: standard` when it rates the other side of its kind; without one it takes its kind's role, as before (D01M9G81BV4VF2JAF993WB1PPG1). `meta-language` declares `role: meta`: it rates whether the portal's profiles give each language standards, so it stays with the meta-standards now that Language is a kind of the work.

### Patch Changes

- Make portal and report headers more compact on phones and wrap the main navigation. Group the meta-standard views under a disclosure. Keep the report identity and score distributions readable in print while removing screen controls.

## 0.10.0

### Minor Changes

- Add an optional logo and brand color to portals and generated reports. The logo travels with the report for offline use, and Seikika adapts the navigation marker and header rule for contrast.
- Report which detected programming languages lack explicit standards. The language resolver
  publishes gap counts and example paths, and the meta-scoring package offers an advisory
  scorecard with opt-in ratchet enforcement.
  
  Component portals inherit Git attributes above their language root and honor empty Git
  inventories when their source directories contain only ignored files.
  
  Language ratchets require a completed scan and collect language records fresh even when
  the local report cache is enabled. External language roots work with saved baselines.
- The core resolves every file to a Language and the Units that own it (D01M9CRSW2S96VQCG91H9CDSGZN). Two reserved kinds, `Language` and `Unit`, are fed by the new `seikika-languages` core connector when the manifest has a `languages:` section, which also holds per-language profiles: tools by role and run mode, standards, review checklists, skills and dialects. `seikika resolve PATH` answers for one file, even one that doesn't exist yet, and `seikika skills preflight` starts with that answer. Classification follows GitHub Linguist through the `seikika-linguist` crate.
  
  The `languages` package now adds tokei's counts to the reserved `Language` as `tokei.*` fields instead of declaring its own `Language` kind: read `entity.tokei.code` where you read `entity.code`, and add `languages: {}` to a portal that includes the package. Entity pages show a Language's share, profile and checks, and a Unit's subject and languages.

### Patch Changes

- Select the pinned `meta-scoring` package by default in `seikika init` and `seikika init --yes`. Type `none` at the wizard’s package prompt to skip it.
- Add `service-inventory` for checked-in service declarations and `repository-catalog` for GitLab and GitHub inventory. GitHub's opt-in `repository-inventory` record uses the organization repository list.
- Limit served run details and snapshot diagnostics by role. Bound action command execution and OCI layer downloads, and protect file-backed run state.
- Update the JSON parser used by the portal and CLI to resolve the December RustSec advisories.
- Verify remote database certificates by default. Require HTTPS for remote signing keys, Vault and credentialed webhooks. The secrets client refuses redirects. Shared SCIM deployments require a provisioning token, and the Acme Helm and Score workloads use deployment-provided credentials.

## 0.9.0

### Minor Changes

- Federated reports can recognise explicitly shared federal standards, show team publications
  alongside the authoritative score, and compare like-for-like scores against a federal fleet.
  The report identifies version or definition drift before showing a comparison.
- Federate Port catalogs, delegate actions and workflows to their original installations, and serve a Port-compatible catalog. Evaluate Port’s catalog and scorecard definitions in Seikika and publish the results as Port entities.

## 0.8.0

### Minor Changes

- A kind can declare `role: meta` when it holds records about the standards, so its scorecards count as meta-standards (D01M99MSSYG6AVHB0KMES4WRTK9). The meta-scoring package marks `Finding` and `Waiver` that way, and reports mark reserved kinds. The report keeps the two sides apart: a scorecard or rule page lists only cards of its own role and links to the other side, and the overview counts rated entities for the work alone, with a separate progress line under the meta-standards. Entity pages show one small chip per scorecard instead of a single lowest-level badge, and scorecard and rule pages describe themselves with their description, rationale and rules. In the rail, Meta-standards folds and starts closed, the Catalog item opens and closes its kinds, which start open, and a kind filter appears only for long lists. The meta-catalog lists unused reserved kinds at zero. Level bars and counts on the overview and catalog pages link to the list filtered to that level (`?level=`), the filter can be edited from the cards view, and its inputs sit in one row on wide screens.

## 0.7.0

### Minor Changes

- **Breaking:** actions are now commands on the connector protocol, and executor protocol v1 is removed. A connector lists the actions it carries out in `register.capabilities.actions` and gets `preview` and `run` on its existing session, so one tool both reads a system and changes it with one set of credentials. Name it with `executor: {type: connector, connector: <name>}`; the `in-image` and `http` executor types, `executor-messages.schema.json`, `verify: true` and `seikika install`'s executor packages are gone, and `seikika validate` names the replacement. A preview may return a `plan` that the confirm token covers and the run carries back; a run is delivered once unless its action is annotated `idempotent`; a run that reports effects nobody confirmed fails; a run that carries on names a record it can refresh (`tracks`) instead of answering `status`. Verification now honours `expect.refresh` (`ids` and `selector`) at verification priority, which it previously ignored. `identity` carries only `{mode, principal}`. A `ci:` host of `type: http` speaks the same protocol over HTTP. `seikika connector test` previews each listed action and checks that a run of an unlisted action fails without acting.
- `seikika assess check` runs only the connectors its listing reads: those that create each in-scope rubric's entities and supply the fields its freshness depends on (the subject, the scope field and each criterion's evidence fields), as each kind's `identityFrom` and `sources` declare them, following computed fields through what they read. It names the connectors it leaves out on stderr. On this repository's portal the listing is byte-identical and takes 19 s instead of 148 s with warm builds; a cold run that also tested every crate took 13.5 minutes. A `--queue` or `--campaign` run, a field the manifest doesn't declare, or a computed field that reads related entities still runs every connector.
- The ratchet baseline no longer stores entities a scorecard skips and says nothing else about (`{"level": "skipped"}`), so two branches that each add an exempt or out-of-scope file no longer conflict in it. A baseline that still holds such rows is not stale, and `seikika report --update` drops them. An entity that stops being skipped is now new to the baseline, so the scorecard's `newEntitiesAtLeast` floor applies to it.
- Add the `open-code-review` standards package. It asks Open Code Review how it would review
  each language tokei counts, and whether each rule in `.opencodereview/rule.json` takes effect,
  keeps OCR's built-in checklist, says what tools enforce, has an owner and is compiled from the
  standards. The tokei connector gains a `source-file` record kind, one per counted file. A
  checklist from `seikika skills compile --format review-rule` now says that a failed criterion
  blocks the change and any other comment is a suggestion.
- Package fragments can name their own files as `${seikika:package}/…`: Seikika substitutes the package's directory, so a job runs the code the lock pins and a consumer never copies or names a script.
- The `shell`, `local-code-review` and `infrastructure` packages run their own adapters, so nothing is copied into your checkout. Set `files` for shell, `revision` for local-code-review, and `inventory`, `receipts` and `maxAge` for infrastructure. Shell's `command` and local-code-review's `evidenceCommand` are deprecated and keep working until the next major version; infrastructure's `command` is for a producer you own, and one that names `collect.py` runs the pinned adapter with its arguments.
- `seikika report --baseline` names each connector `--skip` left out that scorecard rules read, with how many rule outcomes that leaves unknown and in which scorecards (`not checked: --skip github-actions leaves 108 rule outcome(s) unknown in maintainer-ci-reliability, maintainer-ci-speed`). A gate skips them on purpose; a health review that copies the gate's flags now sees what it did not check.
- `seikika report --timings` prints how long each connector and the scoring took. `seikika report --cache` reuses a connector's last result when nothing Git can see in the checkout has changed, along with the connector, its config and `PATH`. Results are stored in `SEIKIKA_REPORT_CACHE_DIR`, else `$XDG_CACHE_HOME/seikika/report`. The cache is for local loops: on this repository a repeat report drops from 24 s to 1.9 s with the same verdict. CI should not pass `--cache`.
- `seikika skills compile RECIPE --format review-rule` renders a recipe as a code reviewer's checklist, installed as `NAME.md`. The checklist first lists the rules tools enforce, so the reviewer leaves those alone, then each rubric criterion with its passing and failing examples, then the guide sections. `--check` detects drift as it does for a skill. Point Open Code Review's `.opencodereview/rule.json` at the file to review against the same standard CI and agents use.
  
  The shell package adds a review rubric, `<name>-review`, with five criteria: failure-handling, guarded-side-effects, documented-contract, behaviour-tested and justified-suppressions. `ShellScript` records gain a `hash` of the file's contents, so an assessment under the rubric goes stale when the script changes.
- `ci-calls-tasks` counts only the commands a pull request runs in this checkout: it leaves out post-merge workflows (`pull_request: {types: [closed]}`), jobs and steps whose `if:` requires another event, steps in a working directory outside the checkout, scripts run from a second checkout, lines inside a quoted argument, and composite actions no pull-request workflow uses.
- **Breaking:** the workspace connector is split by audience (docs/design/workspace-debundling.md). Child portals and GitHub organization inventory (`portals`, `git`, `githubOrg`) move to the new `builtin:federation` connector, and assessment files (`assessments`, `assessmentManifest`) to `builtin:assessments`, which the core now declares for every portal's reserved `seikika-assessments` connector, so install `seikika-connector-assessments` beside `seikika` (the release installers, the report Action and the image do). `federation.children` declares `builtin:federation` for you, and the server forwards a GitHub token only to that package. `builtin:workspace` keeps the checkout facts and stops at start, naming the replacement, when a moved key is set. Facts only Seikika's own repository reads move to an unreleased connector, and the generic `doc` record no longer carries `hasStatus`, `hasSources` or `missingDecisions`.

### Patch Changes

- The maintainer connector's `exercised-in-ci` facts and the workspace connector's `notInCi` facts now see through `mise run TASK` in a workflow to the task's `run` body in `mise.toml`, so a check moved behind a task still counts as run by CI. `seikika_connect::facts::tasks` reads those bodies without mise installed.
- `seikika_connect_core::check::parse_batch` parses an ingest body (a JSON array, or one JSON object per line) as `POST /v1/ingest` does; the route now calls it. Cargo-fuzz targets in `fuzz/` run it, manifest validation and CEL, and ClusterFuzzLite fuzzes them on pull requests that reach them.
- The server checks a connector's bearer token in constant time. It compares SHA-256 digests of the presented token and of every token in `SEIKIKA_CONNECTOR_TOKENS`, with no early return, so the response time no longer says how much of a token matched, how long the configured token is, or which entry matched. `SEIKIKA_CONNECTOR_TOKENS` keeps its `name=token` format.
- The workspace connector's `crate` records now list `#[ignore]`d tests: `explainedIgnores` for those whose `#[ignore = "…"]` reason names a repository file that names the crate and runs its ignored tests with `--ignored` or `--include-ignored` (such as an acceptance script), and `unexplainedIgnores`, with their reason, for the rest.
- A scoped refresh of the `git-files` connector emits only the external ids it was asked for. Before, with `splitKinds: true`, refreshing one document such as `#component:alpha` also emitted every other document of that kind in the same file, and a refresh of an id with an unexpected `#` fragment emitted the file's own record instead of reporting the id not found.
- `seikika report -o standard` writes STANDARD.md from the manifest alone, without running the portal's connectors or its gate, so it takes under a second instead of a full report run. Its output is unchanged. It now refuses the gate and page flags (`--against`, `--update`, `--ci`, `--fail-on-unknown`, `--accept`, `--verdict`, `--html`) instead of acting on them.
- `review.py candidate` prints the same commit for the same staged index and parent, whoever runs it and whenever. The candidate now has a fixed identity and dates and is never signed, so rerunning it checks that the staged change is still the one reviewed.
- The `runner` connector's `ndjson` jobs now fail on a line that cannot be a connector message, a JSON line with no `type` or a `record` without `kind` or `externalId`, and name the first such line. They used to drop it without a word, so a job that printed the wrong shape read as a job with nothing to report and every rule over its records passed.
- The SCIM connector sends a delete to Seikika before forgetting the user or group. Before, it forgot the resource first, so when the push failed the identity provider's retry got 404 and the deprovision never reached the portal. It also answers SCIM PATCH with 501 Not Implemented instead of storing the PatchOp body as the resource, which pushed a group with no name and left a removed member in place. Providers must send full replacements with PUT.
- A stale ratchet baseline now lists what `--update` would change, one line per entity (`+` added, `-` gone, `~` changed, at most 20), so a failing `report --ci` names what to look at without a second run.
- `seikika validate` warns (`cel.null-compare`) when a scorecard rule, `appliesTo` or computed field compares an `entity` field with `null` without testing it with `has()`. Reading an absent field is an error in CEL, so `entity.system != null` on an entity without `system` scores unknown rather than fail, and the rule's level can still be granted. The warning suggests `has(entity.system)` instead; scoring is unchanged.

## 0.6.0

### Minor Changes

- `seikika assess refresh <entity> --by <name>` re-pins an existing assessment to the entity's current version after its verdicts were re-checked, records who checked them, and keeps every verdict as written. A new `assess-refresh` skill explains when to use it instead of editing the verdicts.
- Assessments can be checked and rubrics can change without discarding them.
  
  - **Quotes.** A verdict can quote the text it rests on (`quotes: [{path, line, text}]`), and `seikika assess check` refuses a current assessment whose quoted text isn't in the file it names. `assess refresh` refuses to re-pin one whose quotes are gone. A rubric's `requireQuotes: true` makes a quote mandatory. The reserved Assessment kind gains `unquoted` and `unverifiedQuotes`, and meta-scoring's `meta-assessment` gains `quotes-hold` at bronze.
  - **Criterion revisions.** Give every criterion of a rubric a `revision` and its verdicts record the revision they answered. Rewording keeps them, a higher revision makes only that criterion due, and a renamed criterion lists its old names in `replaces`. Adding `revision: 1` to an existing rubric makes nothing due. The reserved Assessment kind gains `dueCriteria`, and `rubricCurrent` now means no criterion is due. `seikika validate` reports `rubric.revision` for a rubric with revisions on some criteria only, and `rubric.replaces` for an old name that is still a criterion or is claimed twice.
  - **`seikika assess impact`** lists what a rubric edit does to its assessments: each criterion added, removed, renamed, revised or reworded, and how many assessments become due, against `--base <dir>` or the merge base of `--changed-since <ref>`. A new `assess-impact` skill says how to act on rewordings.
  - **Findings.** Each fail or unsure verdict is now a `finding` record of the core's assessments connector, with an id (`finding:<rubric>/<subject>#<criterion>`) that survives rewording, renaming and re-assessing, and meta-scoring catalogs it as `Finding` with a `meta-finding` scorecard (`current-question`, `shows-evidence`) that a waiver with an expiry can waive. A verdict's `since` records when its finding was raised, and `seikika assess brief` carries it into the template. **`seikika assess findings`** lists open findings with their owners and states, and with `--changed-since <ref>` exits 1 when a finding closed because its verdict was flipped in place or its assessment deleted rather than by a fresh pass. A new `assess-findings` skill says how to close one.
  - **Calibration.** An assessment's assessor is identified by `name/model@version#config` (`assessorId` on the reserved Assessment kind). A rubric's `calibration` names a directory of cases with expected verdicts and the bars an assessor must meet. **`seikika assess calibrate`** prints a brief without the expected verdicts (`--brief`), then scores each assessor's committed runs for agreement (Gwet's AC1), fail recall and stability, counting only runs on the current rubric hash. Assessments under a calibrated rubric carry `assessorQualified`, `assess check` names an unqualified assessor, and `meta-assessment` gains `qualified-assessor` at silver. A new `assess-calibrate` skill says how to answer the cases blind.
  - **Skill reviews.** Seikika for Seikika's `skill-quality` rubric asks whether a skill routes precisely, whether its steps reach their outcome, whether it forbids the shortcut its check leaves open, and whether its evals would fail an agent that ignored it. It requires quotes and comes with nine calibration cases. The workspace connector's `skill` record gains `hash`, a digest of every text file in the skill's directory. Rules keep no rubric of their own: `scorecard-quality` judges them as parts. The `assess calibrate` brief now leaves answers blank, so a skipped case is unanswered rather than a pass, and names the portal in its scoring command.
  - **A quoted verdict counts as cited.** An assessment's `uncited` no longer lists a verdict that carries `quotes`, even when its reason names no file; `quotes-hold` checks the quote itself.
  - **Reserved kinds** are held to their decisions by `reserved::contract` and a released shape written at each release, and `seikika validate` warns (`reserved.deprecated`) about reads of a deprecated reserved field.
- Connector protocol v1 gains optional features, negotiated through a `welcome` message the portal sends after `register`. Connectors can open their own commands (`open`), keep a connector-wide cursor (`connector_state`), ask for a retry (`retry`), number HTTP batches with `Seikika-Instance` and `Seikika-Batch` so each applies once and in order (`batch_sequence`), and report `progress`. A connector uses a feature only after `welcome` lists it, so v0.5.0 connectors and portals keep working unchanged. The rules now live in the new I/O-free `seikika-connect-core` crate, which `seikika-connect` depends on and which also powers the browser connector sandbox on the docs site. Credentials stay out of the protocol: a connector that rotates a token stores it itself.
- Kinds can declare a `display` block: the summary field, up to eight featured facts with labels and units, and a default grouping. `seikika validate` checks it (`xref.display`), and reports publish each kind's field types with it. A kind's catalog page has cards and a grid; the grid has a menu on each column (sort, filter, group, move, pin, hide), a filter builder whose conditions fit each column's type, and it keeps its filter and sort per list. Entity pages lead with the featured facts. The rail lists each catalog's kinds. Scorecards group by track or kind, which link to their pages. The assessment page shows what was judged, linked to its catalog page, apart from the rubric and the meta-standards that rate the record.
- Each package's kinds declare a `display` block, so reports show the facts that explain a workflow's, an action's, a scanned file's or an OpenSSF check's levels on its card, as the grid's default columns and at the top of its page. The packages now need a Seikika that reads `display`.
- `seikika describe portal` emits `track` and `campaign` records, and rubric records carry `notOneQuestion` and `refreshVerdicts` (committed assessments × criteria). The meta-scoring package adds `meta-track`, `meta-campaign` and the advisory, date-reading `health-campaign`. It adds budget rules: a scorecard's `in-track`, `concise-title` and `short-levels`; a kind's `fields-within-budget`; and a rubric's `one-question`, `short` and `within-budget`. Every limit is a package parameter.
- Reports say which kinds hold the portal's own model (`kinds[kind].model`) and whether each scorecard is a standard or a meta-standard (`scorecards[name].role`). The core works this out from the records that feed each kind, in the same way as `seikika describe portal`. `@seikika/ui` reads these marks through `modelPart`, `kindRole` and `scorecardRole`, and uses kind names only for older reports. A scorecard on a campaign or a track is now a meta-standard everywhere. The rail names each part of the model once: kinds whose tracks, campaigns, scorecards, rubrics or assessments have their own rail item are no longer listed again under Catalog. A federated report's kind pages use the same cards and grid as any other kind, with a Source column and a source picker.
- Rubric criteria take `examples:`, representative cases with the verdict each should get, and assessment briefs list them under the guidance. `meta-rubric`'s gold `discriminates` rule now asks for a passing and a failing example on every criterion instead of counting real assessments, so fixing the last failing subject no longer lowers a rubric. Examples don't change a rubric's hash, so existing assessments stay current.
- Rubrics are judged once each, and assessments are no longer reviewed. The `rubric-quality` rubric judges every rubric, itself included. It asks whether each criterion needs judgement at all (no rule, scanner or other criterion already settles it), whether two assessors would agree, whether the criteria cover the subject's known risks, whether a criterion that always passes is earned, whether the rubric judges the coarsest useful subject, and whether its assessments go stale exactly when what they read changes. The `review-rubric` scorecard rates each rubric: no open finding is bronze, a current assessment is silver, and a clean, cited one with no doubts is gold. It advises and does not gate. `assessment-quality` and `review-assessment` are removed. `reviewScope` now also selects rubrics, so a scope that reads a field only rules or scorecards have (such as `entity.scorecard`) should guard it with `has()`.
- Standards are scored as a graph: judgement is asked at the root and checks run at the leaves.
  
  - **Rules are judged as parts of their scorecard.** `rule-quality` and `review-rule` are removed. `scorecard-quality` asks the rule questions of each scorecard's rules and names the rule that fails.
  - **Rubric criteria a rule could decide are flagged.** `seikika describe portal` reports them in a rubric's `deterministicCandidates` and `determinismHints`. `meta-rubric/judgement-only` fails a rubric that has any.
  - **The root record.** `seikika describe portal` emits one `portal` record per described portal, rolled up from its children and the committed results. The package maps it to a `Portal` kind, with:
    - the deterministic `meta-portal` card;
    - the root rubric `portal-quality`;
    - the advisory `review-portal` card.
  
    Run `seikika assess brief portal:<name>` to ask whether a portal has good meta-standards.
  - **Rubric edits.** `seikika assess check` reports an assessment pinned to an older rubric as stale instead of invalid. A rubric's `assessments` and `refreshVerdicts` count every valid, unambiguous committed assessment, whichever rubric version it answered.
- A new `seikika-connector-tokei` binary (`builtin:tokei`) counts code, comment and blank lines per language with the tokei library, and the new `languages` package turns its records into `Language` entities with real statistics and optional `CodeUnit` entities that break the counts down by directory for any repository layout.
- Waivers end: `expires:` is required, `until:` pins files by SHA-256, and a lapsed waiver waives nothing, so its rule fails again with a `WARN … no longer applies` line. `describe portal` emits `waiver` records, scored by the new `meta-waiver` card, and voice facts from the rebellion journal, scored by the advisory `meta-voice` card. `assess brief portal:<name>` reports roll-up agreement, owners, gated facts and rationales left to judgement, and `health-campaign/closes-when-met` flags a met campaign left open.

### Patch Changes

- `seikika campaign --portal` names the entities still short of each campaign, with the scorecard levels they miss: the first ten in text, all of them in `-o json`.
- `seikika doctor` says how to get a missing built-in connector (`cargo build -p seikika-connector-<name>` in a Seikika checkout, otherwise a release or `SEIKIKA_CONNECTORS_DIR`) and prints the `--skip` list that lets other commands run without the missing connectors.
- A portal without Postgres no longer reports a released action run as busy, or its confirmation token as used, when it happens to start a connector or executor process at the same moment.
- `seikika run --approve` in a checkout now matches group members' user IDs exactly, as OpenFGA does, so a checkout no longer accepts a group approval that the served portal would refuse.
- The add-permission, add-scorecard, assess-entity, review-plan and seikika-authoring skills include runnable examples against the reference portal and three evaluation cases each; add-scorecard also says not to present a failed check as ready for review.
- Commands that run connectors (`seikika report`, `assess brief`, `assess check`) warn when a declared tool is missing or at another version than its pin, and a ratchet regression line names those tools, so findings from an off-pin tool are not mistaken for regressions.
- `seikika test` names the test file of each failing expectation, says why a `score()` lookup found nothing (no such entity, another kind than the scorecard scores, an unknown scorecard, or out of scope), and names the file that declares a computed field that failed to evaluate.
- `seikika tools config` without `--for` names the installer the repository already uses (from `mise.toml`, `.tool-versions` or `aqua.yaml`) and the command to run, instead of a bare usage error.
- Upgrading from 0.5 requires migrating custom Group and User fields to reserved kind bindings, matching CODEOWNERS teams through group external IDs, and giving continuing waivers an expiry. Follow the [0.6 portal upgrade guide](./docs/RELEASING.md#upgrading-a-portal-from-05-to-06). The release image and portal installers include the tokei language connector.
- A kind from a shared fragment whose connector a portal omits is now reported with the portal manifest that lacks it, and an invalid portal's error names the portal and the `seikika validate` command for it.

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
