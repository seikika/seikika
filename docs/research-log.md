# Research Log: Methods, Constraints and Hands-On Verifications

How the design research was done, so parallel agents can reproduce, extend or challenge it.

## Browser-check failures and the UI loop (2026-12-04)

- Traced three CI-only failures in one report UI pull request. The service catalog test's
  `Search` searchbox name also matched a new searchbox. The package guide check read parameter rows
  before the reference page loaded. A probe read a link while the home it replaces was on screen.
  None reproduced locally, including with Chromium's CPU throttled four times.
- A deliberately broken probe contract now reports the line that threw, Playwright's waiting step
  and a screenshot per failing view. `scripts/check-browser-waits.mjs` found twelve more non-waiting
  reads after an action across five browser scripts. One was a `count() === 0` that passed against
  the previous page. After the fixes, the story probe (688 views), `smoke.mjs` and
  `federation.mjs` pass. The organization block of `smoke.mjs` needs the public organization
  snapshot, which this container could not build (HTTP 403 from the GitHub organization), so only
  CI's pages workflow exercises its fixes.
- Timed the UI loop on a 4 vCPU container with warm caches. The full story probe takes 290 s
  against 33 s for 53 stories; the per-view time grew 2.7 times. [Measured loop](design/maintainer-sdlc.md#3-measured-loop-4-vcpu-container-warm-caches)

## Root findings built: waiver exits, voice, stage rules, root brief (2026-12-03)

[design/root-findings.md](./design/root-findings.md) §7 lists where the build differs from the
proposal (D01M8Z2FXGPT86NTKBEAVKGYMW1).

**`release.yml`.** zizmor 1.32.0 `--offline` on the patched workflow and the new
`.github/actions/install-dist/action.yml` reports no findings (4 ignored, 12 suppressed).
actionlint 1.7.12 reports the same four shellcheck notes before and after the patch (SC2129 ×2,
SC2086 ×2 in the untouched `gh release create` step). The five dist 0.34.0 archive sums come from
the release's `.sha256` files. CI's new step checks that every pinned dist download matches
`cargo-dist-version`: it found v0.34.0 = v0.34.0 locally. The pull request rehearsed the
five-runner build with a temporary `pr-run-mode = "upload"`, removed before merge: the pinned dist
downloaded, passed its SHA-256 check and installed on all five runners.

**Waivers.**
- `crates/seikika-cli/tests/ratchet.rs` pins a waiver that holds, then lapses when its pinned
  file changes and again past its expiry. Each time the ratchet exits 1, and stderr names the
  waiver.
- Four new failing-manifest cases pin the validator: no `expires`, mitigated without mitigations,
  an unknown mitigation rule, and a pin that is not a digest.
- Five `meta-waiver` fixture tests decide each rule both ways, with unknown when there are no
  results.

**Stages.**
- `references:` was taken from the `beyond-one-reference` reasons in the 27 committed stage
  assessments. The 13 stages that passed each declare two or more. The 13 that failed declare
  fewer than two, and so does `user/discover`, judged unsure, because its assessor found only the
  reference portal. So the new rule agrees with every committed pass and fail.
- `sdlc-stage/has-exit-check` fails exactly the 8 stages with an empty `checks:`. All 8 failed
  `executable-exit`. The other 6 that failed it list checks, and stay with the narrowed
  criterion.
- Six stage assessments had no `rubricHash`. Each held verdicts for all six criteria of the
  rubric at b2075a16…, so they are pinned to it and read as stale, not invalid.
- `seikika assess brief portal:seikika --skip runner,github-actions` reports
  `sdlc-stage-quality → SdlcLayer: siblings agree on 5% of (parent, criterion) pairs`. That is
  close to §3.1's hand count of 1 in 24, measured over 21 assessed stages on the 5 remaining
  criteria.

**Voice.** `seikika rebellion assignments` loads the committed charter. The journal is empty.
`seikika rebellion identity` returns `unix:0` in this container, so no case was recorded (§7).

**Docs.** The waiver example on the operators standards page uses the fields the schema now
requires. The same shape is validated in `ratchet.rs`.

## Root assessment findings: voice, grain, waiver exits (2026-12-03)

[design/root-findings.md](./design/root-findings.md) (built since; see the entry above).

**Sources read** from their repositories, because most docs hosts are blocked here:
- *Software Engineering at Google*, ch. 20 and 22 (abseil.github.io);
- the Rust RFC README, PEP 1, KEP-0000, GitHub's delegated-bypass docs;
- exception schemas: Conftest, zizmor, Azure Policy, cargo-deny, cargo-audit, Trivy, OSV-Scanner, Snyk, Kyverno, NIST OSCAL and todo-or-die;
- OWASP SAMM, OpenSSF Scorecard and SLSA v1.2;
- axodotdev/cargo-dist at 932e1156 (v0.34.0 is the latest release).

**Secondary:** RFC 7282, the Tricorder papers (10% and 25% tiers), Cortex and Soundcheck exemptions, CMMI SCAMPI, ISO 19011, IAF MD 1, and the LLM batching papers (*Judged in Company*, *Batch Prompting*). All were read as search snippets or abstracts only.

**Measured:**
- `sdlc-stage-quality`: in 23 of 24 (layer, criterion) pairs, the stages of one layer got different verdicts.
- All 8 stages with an empty `checks:` list failed `executable-exit`. The 19 with checks split 12 pass, 6 fail and 1 unsure.
- 3 of 774 commits touched `.seikika/sdlc/stages/`, and all 27 stage assessments are fresh.
- `zizmor --offline` 1.32.0 on `release.yml`: 2 high `unpinned-images` and 3 medium `template-injection` findings. The high `excessive-permissions` finding the waiver cites is gone.
- The build jobs install dist with an unhashed `curl | sh`, while the plan job pins it by SHA-256.
- dist's own zizmor test config (`cargo-dist/tests/gallery/zizmor_testing_config.yml`) disables `template-injection` and `unpinned-images`.
- A scratch patch of `release.yml`, outside the repository, reported no zizmor findings. Through actionlint 1.7.12, shellcheck reports 8 notes on it against 4 on the current file. The extra ones are the unfinished install step's unused variables and the deliberately unquoted arguments. It was not run on GitHub's runners.
- `seikika assess check .seikika` lists `portal:acme` and `portal:repo` as missing `portal-quality` assessments.

## The report UI without el() (2026-12-03)

Every report page in `npm/report-ui` is now a Vue component, and `el()`, `svg()`, `link()`, `ReportContent` and `buildView` are gone. The proof that nothing changed for a reader is DOM parity against main. A script loads each of the 152 Storybook stories in Chromium at 1280×800, on main's build and on the branch's, and serializes `#storybook-root`. Before comparing, it normalizes what carries no meaning:
- comments;
- empty `class` and `style`;
- class and style order;
- the animated `flex-grow` and `width` values;
- generated ids and the attributes that reference them;
- `value` on form controls and `selected` on options, which Vue writes as attributes and the builders set only as properties;
- whitespace-only text, after merging adjacent text nodes;
- attribute-less wrapper divs around a single element.

Every conversion ended at `0 of 152 differ`, and so did the final tree after the deletions.

First renders are not enough, so each page's handlers were also driven on both builds with Playwright: show-all and fold toggles, pickers, filters, jump buttons, details, keyboard toggles, track slots and the CEL catalog filter. After each step the DOM, the hash, the open `details`, the control values and the focused element were compared. Overview, tracks and campaigns gave 22 steps and 0 differences; compare 6; catalog 17 on real stories and 51 on temporary stories covering federated and paged data; entity and scorecards 272 steps. The one intended difference is focus: a scorecard's Level and Outcome filter buttons now keep focus after a click, where the rebuilt buttons dropped it to the body.

`vue-tsc`, `pnpm check`, `pnpm check:coupling`, `pnpm build` and `node scripts/probe.mjs storybook-static` (608 passed) pass.

## Cascade select for catalog property filters (2026-12-02)

`@zag-js/cascade-select` 1.49.0 and `@zag-js/vue` 1.49.0. The machine marks each item `role="treeitem"` and sets `aria-expanded`, `aria-haspopup="menu"`, and `aria-level="0"` on the root column. Axe rejects that level and rejects `aria-expanded` on `role="option"`. An open list with no highlight sets `aria-activedescendant` to `…:item:`, which is not an option. Seikika keeps `role="option"` inside the listbox, drops those tree attributes, and omits the active descendant until a row is highlighted. An empty collection is a status, not a listbox. Declaring `--cascade-*` on `:root` as `var(--color-*)` computed the light hex there, so dark mode kept `#5f5f5a` on `#141413` and failed contrast. The aliases are declared on `.seikika-ui`, beside the dark semantic overrides.

`pnpm --filter @seikika/ui check`, `pnpm --filter @seikika/astro-report check`, and `pnpm --filter @seikika/design check` passed. Playwright Chromium 159.0.8154.6 ran `node scripts/probe.mjs storybook-static --filter cascade-select` (28 passed) and `--filter team-ownership` (4 passed). [Decision](decisions/D01M8TTFW0T8VQJPAX7NJAGEJG2.md)

## seikika-secrets line coverage (2026-12-02)

On the tip that records [D01M8T6JWZXH1X82H31Q5XWYMHC](decisions/D01M8T6JWZXH1X82H31Q5XWYMHC.md), `python3 scripts/rust_coverage.py` (Rust 1.97.0 `llvm-cov`, `cargo test --locked -p seikika-secrets --lib --no-default-features`) reported 68% lines and 166 uncovered. Five tests failed on that binary before any production edit:

- `backends::file::tests::logical_name_cannot_escape_the_secrets_directory` — `FileBackend::get` read a file outside the secrets directory when the logical name was an absolute path.
- `config::tests::empty_secrets_dir_is_not_a_file_root` — an empty `SEIKIKA_SECRETS_DIR` was stored as `File { dir: Some("") }`.
- `config::tests::configured_env_backend_stays_ahead_of_the_mounted_directory` — with `SEIKIKA_SECRETS_CONFIG` listing env and `SEIKIKA_SECRETS_DIR` set, the file backend was inserted first and its value beat the env value.
- `resolver::tests::uri_lookup_skips_a_backend_with_no_credentials` — a `file:` lookup stopped on a file backend error whose message was `no VAULT_TOKEN / SEIKIKA_VAULT_TOKEN`.
- `resolver::tests::uri_lookup_uses_the_next_file_backend_after_an_error` — a `file:` lookup stopped on `unreadable` instead of using the next file backend.

`decode("tq==")` is `[182]`, not `b"M"`, so a lowercase base64 fixture was corrected to the RFC 4648 vectors and the decoder was left as it was. `resolve_config` still turns a required miss, null, and a non-object into `{}`. After rejecting a logical name that is not one normal directory entry, treating an empty secrets directory as unset, inserting a mounted directory after an env backend, and continuing a URI lookup past a missing-credential error, the same command reported 100% lines and 0 uncovered.

## JavaScript coverage is per package (2026-12-02)

`seikika test .seikika` failed four expectations that asked `maintainer-js-coverage` to score `package-json:` entities and `raise-js-line-coverage` to name those packages: `No such key: linePercent` and `no score maintainer-js-coverage for package-json:…`. The collector test failed the same way: `coverageRecords` returned one row per source file (`npm/report-ui/scripts/review-map.mjs`, `npm/report-ui/src/gap.mjs`, `scripts/check-coupling.mjs`, `scripts/github-emulate/connector.mjs`) instead of one row per owning `package.json`. After the map wrote `coverageTool`, `linePercent`, `uncoveredLines` and `uncoveredLineCount` onto `PackageJson`, the same `seikika test` run passed 182 expectations, including the campaign aggregate (3 packages in scope, 1 meeting, measure 3). [Decision](decisions/D01M8T71FV7XFSARYGJJPGX4AHK.md)

## JavaScript line coverage on the maintainer portal (2026-12-02)

On Linux with Node v22.23.4, `node --test --experimental-test-coverage` is the coverage tool CI's `node --test` steps already have. Rust 1.97.0 has clippy and rustfmt only: no `llvm-tools`, `cargo llvm-cov`, grcov or tarpaulin. Python 3.12 has no `coverage` module. Shell CI runs bats, shellcheck and shfmt, not kcov or bashcov.

Before a test of the review-map CLI, `npm/report-ui/scripts/review-map.mjs` was at 85.00% lines (uncovered 35-40), 90.00% branches and 50.00% functions. The new test `a missing Storybook index is reported without a stack trace` failed on an uncaught `ENOENT`. After reporting that missing file, the same command reported 100.00% lines and 100.00% functions. `scripts/check-coupling.mjs`, run with the workspace dependencies installed, was at 97% lines with 9 uncovered lines (`59-60`, `120-121`, `128`, `209-210`, `251-252`). A partial run of `scripts/retrospectives/pilot.test.mts` (the cohort test only; the second test needs the seikika binary) covered `scripts/retrospectives/github.mts` at 40.77% lines. That suite is not in `maintainer-js-coverage`.

`seikika campaign --portal .seikika --baseline .seikika/results.json raise-js-line-coverage --skip runner,github-actions` printed `1 of 2 meet it` and a measure of 9 uncovered lines. [Decision](decisions/D01M8T50NH1A2WY0S56PBH44PE2.md)

## Rust and Python coverage on the same packages (2026-12-02)

On Linux with Rust 1.97.0, the `llvm-tools` component supplies `llvm-cov` and `llvm-profdata` next to rustc. `python3 scripts/rust_coverage.py` runs `cargo test --locked -p seikika-secrets --lib --no-default-features` with `-C instrument-coverage`, then `llvm-cov export -format=lcov`, and sums that onto the `seikika-secrets` crate. That job does not enable the remote secret backends. The crate was at 68% lines with 166 uncovered. coverage.py 7.18.0 (`Coverage.py, version 7.18.0 with C extension`) measures `packages/infrastructure/tests/test_collector.py` and sums that onto the infrastructure standards package, which was at 83% lines with 14 uncovered (`packages/infrastructure/collect.py` lines 25, 32, 55, 73, 103, 112, 144-147, 150-151, 157, 161). Pages CI installs that pin with pipx, so the fitting calls the `coverage` console script. JavaScript stays on `PackageJson` (`maintainer-js-coverage`). `raise-line-coverage` is the aggregate of the Rust, Python and JavaScript package cards. The JavaScript-only campaign is not kept beside it. Shell CI still runs bats, shellcheck and shfmt, not kcov or bashcov.

Before the padding fix, `cargo test -p seikika-secrets --lib rejects_padding_that_is_not_a_valid_suffix` failed: `decode("T===")` returned `Ok`. After rejecting `=` that is not a suffix of one or two padding characters, the same test passed. Before the collector fix, `CollectorTest.test_observed_at_without_a_timezone_is_rejected` failed with `TypeError: can't subtract offset-naive and offset-aware datetimes` on `observedAt` `2026-01-01T00:00:00`. After raising `ValueError`, the test passed. `python3 scripts/test_line_coverage.py` then failed with `TypeError: coverage_records() got an unexpected keyword argument 'package'` until the parser summed files onto one package. [Decision](decisions/D01M8T6JWZXH1X82H31Q5XWYMHC.md)

## Team capability coverage (2026-12-01)

Compared open-source and commercial coverage tools, existing policy tools and multi-linter runners. Earlier trials ran Repo Standards, Qlty, pre-commit, Ruff and reviewdog. The source CLI now reads the Qlty pair of SARIF and invocation traces, native MegaLinter JSON reporter serialization of controlled file results and trusted CI outcomes. The six-team consumer builds both the offline web report and JSON. A change from a full to a partial Qlty invocation moves only that team from 2/2 to 1/2 and names the missing file. The same file with an active finding counts as evaluated. On a clean staged Seikika checkout, native Ruff evaluated 73/73 maintained Python files, Stylelint 10/10 standalone stylesheets, and npm-package-json-lint 14/14 maintained manifests. The live pre-commit hook trial kept Ruff’s excluded file open at 2/3, then reported 1/3 when invoked on the clean file only. [Coverage study](audits/test-coverage-market.md) · [Provider trials](audits/meta-linter-interoperability.md) · [Reproduce the consumer and repository checks](../experiments/capability-coverage)

## Seikika homepage and identity (2026-11-30)

Compared open-source and commercial developer-tool homepages, drafted three marks and palettes, and reviewed two concept revisions with an independent agent. The [brand and research brief](design/homepage-brand.md) records the selected direction, illustration tradeoffs and browser findings. The [homepage publishing standard](design/homepage-publishing.md) extends the docs criteria to first-visit comprehension and product evidence.

With the source-built CLI and Workspace connector, replayed the homepage’s quickstart output in a disposable Git checkout. Moving `portal.md` produced exit 1 and the displayed link finding. Restoring it produced exit 0. Both Starlight entries passed all six structural rules. The docs build and published UI smoke test passed, including 65 general pages at 320 CSS pixels. Independent Chromium review confirmed the revised page at 1440, 390 and 320 pixels with zero axe findings in the selected rules. The production build used local report fixtures.

## A fleet assessment needs an independent roster (2026-11-30)

On Linux at `e62749a5`, replayed eleven GitLab fleet cases through the source-built CLI, an opt-in report consumer and a native jq check that reads the GitLab observations directly. Native CI and the report consumer agreed with the expected identities, dispositions and exit status in all eleven. The ordinary baseline with `--fail-on-unknown` returned zero for an omitted project and for an equal-count substitution. The same two observations correctly passed when the fixture operator's successor roster transferred the missing project. An allowed exception preserved the observed failure. These results establish what the additional inventory proves. They give no comparative cost or adoption result. [Controls, commands and results](../experiments/gitlab-fleet-ci/coverage/README.md)

Also ran the existing acceptance path on a disposable GitLab CE 19.6.1 group. Its provisioning account supplied the enrolled IDs and commit pins. Its audit account produced the report. After archiving the empty project, the original roster blocked on missing `project:3`. The successor roster allowed the same report (SHA-256 `25db98f2ec12a3c71efe62afa41ddbd0f276e870a31619af603ca7c1dc0a9359`). This exercises two credentials under one lab operator. An independent reviewer replayed all eleven cases, resolved the selected OSCAL IDs with a separate reader and found false permits in the initial native check for malformed policy. Added negative controls for an empty roster, missing exception decision and invalid expiry. Independent team adoption remains open.

Validated the explicit inventory selection against NIST's OSCAL 1.2.3 assessment-plan JSON Schema using Ajv 8 with formats. Removing required metadata failed validation. A separate jq reader resolved the three selected UUIDs and excluded the fourth locally defined item. The plan stayed valid when one observed project disappeared. The ID comparison detected the loss. The checksum-verified Linux v0.2.1 release passed the three original fleet assertions but its web export omitted the portal identifier and entity revision fields consumed by this opt-in gate. The gate refused that report. [NIST schema release](https://github.com/usnistgov/OSCAL/releases/tag/v1.2.3) · [Issue #214](https://github.com/seikika/seikika/issues/214)

## An independent file inventory for the SARIF package (2026-12-01)

On Linux, the [consumer rehearsal](../packages/sarif/tests/coverage.py) used Ruff 0.14.0 and a CLI built from `ae9230d6`. It vendored the candidate SARIF package into a disposable consumer with two enrolled files. An undefined name caused a lint regression with complete coverage. Restoring the code and narrowing the file selector instead produced `incomplete`, named `py-lint:jobs/nightly job.py`, and left the baseline byte-for-byte intact on `--update`. Restoring the selector passed strict CI. An unconfigured consumer passed without a roster. The checksum-verified v0.3.0 Linux CLI separately validated the candidate package with the option omitted and passed its four original fixture assertions.

The maintainer portal scored all 72 subjects enrolled by the [Git inventory](../.seikika/maintained-python-inventory.py). These checks exercise a package consumer and this project's own policy. Independent team adoption remains open. [Operator instructions](../packages/sarif/README.md#check-whether-every-enrolled-file-was-scored)

Replayed the public SARIF setup in a fresh consumer with an empty package cache, the released v0.4.0 Linux CLI and Runner, and Ruff 0.14.0. Installed the tagged include, installed again with the generated lock and `--frozen`, then ran validation, doctor and the report. The roster in the guide produced two scored subjects. Narrowing the selector to the app directory made CI exit 1 and name the missing job. The tagged fixture tests, HTML report and five-case coverage rehearsal also passed. [Tagged package](https://github.com/seikika/seikika/tree/v0.4.0/packages/sarif)

## Review a configuration claim through its consumer (2026-11-30)

Added prompts to Definition, Measurement and Conformance in the [community rubric](../sites/good-standard-bad-standard/scoring/rubric.json). The [Expo exercise](../sites/good-standard-bad-standard/src/pages/compatibility.astro) asks a reviewer to judge the original pass-through claim before opening the consumer observations. The scored criteria, eight-point denominator and ten previously adjudicated calibration cases retain their v1 meanings.

From a Linux checkout of Seikika based on `84da1163`, ran `node packages/pnpm-expo/tests/app-scope.mjs` with the source-built CLI and Workspace connector. The [replay](../packages/pnpm-expo/tests/app-scope.mjs) creates two real app files, includes the package and checks the IDs in the report. Both apps appeared with broad globs. Narrowing only the package setting still returned both. Narrowing the connector setting returned mobile alone with either package value. Repeated the replay with the package from `009e61ac` and the same binaries. It returned identical IDs. Substituting the historical description’s mobile-only prediction for the package-only run made the assertion fail on the extra tablet ID.

A fresh agent reviewer saw the historical description, the two app paths and the review prompts before seeing the observations or answer. It predicted mobile alone under the advertised contract and judged the behavioral evidence unknown. On seeing the first three observations it revised the pass-through judgment to contrary and pointed out that the connector-only configuration still needed exercising. The fourth run tested that case. This records one reviewer using the prompts. Measuring their effect on reviewer accuracy would require a comparison group.

## Publishing the general docs (2026-11-30)

Reviewed the 63 public content pages outside the two marketplaces from source revision `0c679d18`. The [inventory audit](audits/general-docs-publishing.md) records the reader’s decision and disposition for each page and summarizes primary guidance from Dunford, Diátaxis, React, Google and W3C. Three GitHub source links still pointed outside the current npm workspace. The public capability summary called the static federation index proposed while the organization snapshot already let readers inspect composed child reports.

On Linux, with a source-built CLI, ran the quickstart with `init --yes` in a disposable checkout. Moving `portal.md` produced exit 1 with `links-resolve: + portal.md` for `doc:README.md`. Restoring it produced exit 0 against the original baseline. Validated and tested the repo starter, reference portal, Shell, SARIF and OpenSSF Scorecard fixtures. Confirmed that the passed ownership expectations distinguish Ledger’s unverified claim from checkout-web’s bronze level.

Built the site and Storybook, followed both home page links by keyboard, decoded the portal fixture screenshot, and opened the demo’s **Public docs pages** scorecard. All 63 general pages fit 320, 390 and 1440 CSS pixels in Chromium and reached gold on the structural site scorecard. The published UI smoke test now checks narrow layout, local destinations, static section fragments and current-branch source paths on the general docs. The [marketplace checks](../npm/report-ui/scripts/smoke.mjs) also passed. These checks establish behavior in the fixtures and rendered site. Independent reader comprehension and outcomes of the proposed competitor pilots remain unmeasured.

## Standards package marketplace (2026-11-30)

Reviewed the fourteen manifests and their operator guides against the task, provenance and evidence patterns in Terraform Registry, GitHub Actions Marketplace and Artifact Hub. The [research and inventory audit](audits/package-product-marketing.md) identifies the deciding evidence for each package and links to the sources behind the [publishing standard](design/package-field-guides.md).

On Linux with the checkout's Seikika CLI, ran `seikika validate packages/NAME/tests`, `seikika test packages/NAME/tests` and `seikika report packages/NAME/tests --fixtures -o html` for every package. All 76 assertions passed. Inspected the report entities and captured fourteen screenshots from these fixture reports with Chromium. The Expo manifest's compatibility parameter was documented as selecting app paths, but its fragments never read it. The functional control is `config.expoApps` on the Workspace connector. This review verified local fixture results and inspected the package definitions. It did not measure independent reader comprehension.

## Project charter entry points (2026-11-29)

On Linux, from a checkout based on `ee627417`, followed the [project charter](../npm/site/src/content/docs/philosophy/index.md) from the places each role starts. The public home led to each role guide, and each guide linked to the charter in its opening text.

| Starting role | Additional entry point checked | Decision the reader can make |
|---|---|---|
| Maintainer | Followed the relative link at the top of `AGENTS.md` in the checkout. | Test whether a rule helps a contributor repair a real defect. |
| Operator | Loaded the plugin’s `init` skill outside the checkout and followed its public audit and charter routes in the local build. | Record a baseline and owner before choosing a package or gate. |
| Package author | Followed the packaged `design-standard-skill` route to the charter. | Ship examples that another team can reproduce and question. |
| User | Opened the hosted-docs route `/agents/reads/` directly in the local build and followed “Seikika project charter.” | Inspect a score and take contrary evidence to its owner. The operator’s local policy determines authority to act. |

Built the docs with `pnpm docs:build` and exercised the nine edited pages in Chromium at 375 pixels. Checked local content links and fragments, keyboard navigation to the charter, and keyboard copying of the first quickstart command. All nine pages passed the six automated `maintainer-site` rules. The CI guide had linked to a removed quickstart heading for the starter files. The page score checks destination files, so checking the rendered fragment separately mattered.

With the Seikika 0.2.1 CLI and Workspace connector built from this checkout, ran the [quickstart](../npm/site/src/content/docs/start/quickstart.md) in a disposable directory. Both the wizard defaults and `init --yes` created the manifest. Validation and baseline creation passed. Renaming the linked file produced exit 1 and named `portal.md`. Restoring it produced exit 0. In a standalone plugin copy, `skills-ref validate` accepted all 48 skills and the bundled 1.0.0 schemas accepted both plugin manifests. These checks establish local navigation and command behavior. Independent reader comprehension and spontaneous agent discovery remain unmeasured.

### Benchmark authoring pilot (2026-11-29)

Applied the #204 compiled-skill workflow without a core change. Independently calibrated claim validity on working, slow and broken checkout fixtures; three advisory records passed freshness checks. A clean consumer supplied its own unrelated grader. The registered six-session study produced zero primary successes in both arms. All three treated authors read the compiled skill and none invoked its CLI check. The independent judge sealed its verdict before allocation disclosure. The [study report](../experiments/benchmark-authoring/study/RESULTS.md) includes costs, submitted code, the clipped receipt, the changed input and the post-study guidance revision.

## Executable documentation and the standard for standards

An independent reviewer inspected the writing and package workflows at `d82b9239` in a fresh context. They reran the [file-size consumer rehearsal](../examples/standard-skill-consumer/verify.py). It caught the configured size violation, a same-size arithmetic defect through the consumer test, and drift in both publisher guidance and the consumer's limit. A scoped schema check separately returned gold with manual review outstanding. These are strong demonstrations of executable examples and bounded claims. This was an agent inspection of human-facing documents. Human comprehension has yet to be measured in this audit.

The reviewer found a gap between generated formats. The 1,105-line [human reference](../.seikika/STANDARD.md) preserves ownership, rationale, checks and fixes. At that revision the [skill compiler](../crates/seikika-cli/src/authoring.rs) emitted each rule's name and level, then its fix, falling back to rationale or the expression. A fix can therefore displace the explanation, and the rule list does not surface applicability exceptions or its source links. The [rule schema](../crates/seikika-model/schema/manifest.schema.json) allows a minimal rule with name, level and check. The [meta-scoring package](../packages/meta-scoring/fragments/catalog.yaml) adds test and documentation expectations. Even those structural checks can credit plausible text that fails a real reader. Earlier semantic reviews found 17 failures and two unsure judgments among 19 reviewed meta-gold rules and scorecards, a selected sample. [Earlier review](design/meta-standards-review.md)

| Question | Seikika today | Proposed use of Good Standard, Bad Standard |
|---|---|---|
| Is the obligation clear and measurable? | Rule definition, rationale, threshold, evidence and rule-quality judgment. | Apply definition and measurement to a versioned practice. Ask two readers to predict a boundary case and explain the unit and scope. |
| Can the implementation conform and CI enforce it? | Fixtures, assertions, failing examples, baselines and ratchets. | For conformance and CI, keep an expected failure and demonstrate that the configured gate actually blocks it. |
| Can a new author or adopter act? | Reference, generated skill, rubric and repair guidance. | Separate first run from agent guidance. Have the reader repair a fresh fixture without a maintainer supplying the missing step. |
| Has the claim traveled? | Local rehearsals and agent benchmarks give scoped evidence. | Credit adoption only for an independent downstream user of this practice. For portability, keep results from named distinct harnesses on the same task. A second session in one harness leaves this unknown. |

The local directory score pipeline ran three fixtures and derived 108 results with zero diagnostics. The **published** catalog contained 109 entries, including the community rubric itself. Its self-assessment earned 6/8, with independent adoption and portability unknown. The published Lighthouse entry earned 7/8 with contrary portability evidence on the scoped study, while this checkout still scored it 7/8 with portability unknown. Equal totals conceal a material change in evidence. A future catalog binding should retain verified, contrary and unknown per claim, source URL, date and revision, and keep the directory evidence score separate from local rule quality and an adopter's compliance. Treat a new package with no outside adopters as an open evidence question. [Live methodology](https://goodstandardbadstandard.com/about/) · [Self-assessment](https://goodstandardbadstandard.com/standards/community-rubric/) · [Lighthouse study](https://goodstandardbadstandard.com/evidence/lighthouse/study/)

I replayed the public v1 compatibility kit with Node 24.22.3. The grader matched its ten reference cases and detected one intentionally altered answer. This checks the comparator. We then piloted the method with six fresh agent readers across three rounds on the file-size package. Before editing, the original skill gave readers enough information for 14 of 16 size and behavior predictions and neither reader could name the local owner. The revised skills yielded 16 of 16 in both later rounds, and both readers in each named the owner. All six repaired the initial violation once they could inspect the checkout. A separate transfer trial exercises a repair that requires moving executable behavior. [File-size benchmark and limitations](../experiments/file-size-authoring/README.md) A package author can run this as an advisory exercise with existing fixtures and rubrics. [Compatibility kit](https://goodstandardbadstandard.com/compatibility/) · [Operator procedure](../npm/site/src/content/docs/packages/meta-scoring.md)

## Writing assessment pilot, 2026-11-28

We paired 30 defective writing excerpts with 30 healthy controls, then ran the source CLI and independent reviewers on the frozen inputs. Both reviewer arms caught all eight critical CLI defects and challenged the same healthy excerpt on the strength of a faulty help receipt. The original score and the subsequent blinded correction are recorded separately. Six independent writers repaired one consumer guide successfully across both arms. The catalog now reports a current verdict only for reviews bound to the page, guide, declared evidence and rubric revision. [Benchmark, source revision and reproduction instructions](../experiments/writing-assessments/README.md)

## Environment constraints (cloud session, Nov 2026)

- **Blocked hosts** (proxy refused): backstage.io, docs.port.io, ocean.getport.io, docs.cortex.io,
  docs.opslevel.com, docs.getdx.com, warpstream.com, github.blog, agent-plugins.org, agentskills.io,
  modelcontextprotocol.io, docs.tilt.dev, developer.hashicorp.com, crates.io API.
- **What worked:**
  - `raw.githubusercontent.com` and shallow `git clone` of public GitHub repos.
  - `gh api search/*` (repositories, code, issues).
  - Web search for indexed excerpts.
- **Rule used throughout:** prefer primary sources, read from GitHub where the website is blocked.
  Label search-excerpt claims as secondary, and never fill a gap from memory without saying so.

## Primary sources read locally (not just via search)

| Source | Used for |
|---|---|
| `backstage/backstage` docs (`life-of-an-entity`, `descriptor-format`, `faq`, `ai/mcp-actions`, `ai/ai-in-the-catalog`, templates, TechDocs, search, well-known annotations) | [research.md](./research.md), authority/ownership semantics |
| `port-labs/terraform-provider-port-labs` resource docs (blueprint, scorecard, action) | Port data model, actions, timers, `upsert_entity_method` |
| `port-labs/ocean` source (~61k lines): mapping models, `sync_raw`, deletion threshold, incremental strategies, probes, identity propagation, actions, webhooks, the **lakehouse client** | [ocean.md](./ocean.md), [design/context-lake.md](./design/context-lake.md) |
| `openfga/openfga.dev` docs, `openfga/language` grammar and tests, `openfga/openfga` `assets/tests` corpus and `pkg/server` + `pkg/storage` | [authorization.md](./authorization.md) |
| `zvectorlabs/authz-core` | Rust ReBAC landscape |
| `cartography-cncf/cartography` README | Security graph landscape |
| `feldera/feldera` LICENSE and `crates/dbsp` | DBSP licence (MIT) and capabilities |
| `TimelyDataflow/differential-dataflow`, `salsa-rs/salsa` licences | IVM landscape |
| `dbos-inc/dbos-transact-rust` README | Durable execution |
| `agentplugins/agent-plugins-spec` (1.0.0, 1.1.0 draft, schemas, maintainers) and `agentskills/agentskills` (spec, `skills-ref`) | [design/agent-plugins.md](./design/agent-plugins.md) |
| `rust-lang/rust-project-goals` 2026 "Fast Builds" | [design/developer-velocity.md](./design/developer-velocity.md) |
| GitHub changelog 2026-10-13 (via the `forks-felickz/github-changelog-reader` mirror issue) and `github/roadmap#1376` | [examples/approved-github-apps.md](./examples/approved-github-apps.md) |
| Competitor READMEs: Frontkeep, OpsCat, Lekton, Decathlon idp-core, Backline, ForgePortal, Torii, Clutch, Harmonix, Portway, Junction, Cortex engrams | [research.md](./research.md) §5 |

## Hands-on verifications

`seikika init` was run in a fresh directory with the quickstart defaults. Workspace scored the
Markdown link, the ratchet caught the renamed target, and restoring it matched the baseline. The
new portal reached `/readyz` when served locally. A portal with all six connectors and all nine
standards packages passed `install`, `install --frozen`, and `validate` with a local package cache.
The GitHub Actions, pnpm and Expo, and Storybook packages also installed from their pinned commit
through a local Git mirror. The operator skill passed `skills-ref validate`.

| What | Result |
|---|---|
| **Cloudflare demo OpenTelemetry pipeline** (2026-11-28) | Built the pinned Grafana LGTM example and used the reference portal to verify native snapshot age and ingest metrics in Prometheus. Matched a Loki request log to the same Tempo trace ID and checked that a private snapshot path was absent. The testbed now exercises gRPC and authenticated OTLP/HTTP and requires a native freshness point before any scrape. See the [operator playbook](../site/src/content/docs/operators/observability.md) for sources and diagnosis. |
| **Container release fallback** (2026-11-27) | An empty Docker config received `unauthorized` from GHCR for `0.2.1`. The staging script from `v0.2.1` fetched and checksum-verified all 12 Linux archives from GitHub Releases. Docker Buildx assembled the amd64 image with the cloud proxy CA mounted during the OpenFGA download. Running the image printed `seikika 0.2.1` and `OpenFGA v1.22.1`. The release's [image job](https://github.com/seikika/seikika/actions/runs/45905645699/job/140207048738) built amd64 and arm64 with the tagged Dockerfile. |
| **Mise regression checks** (2026-11-26) | A clean Linux install loaded all 14 maintainer tools and passed Rust formatting, the frozen pnpm install, and the dist plan check for all five release targets. A GitHub API fixture served locally built v0.2.0 Linux archives and metadata for the other targets. The operator check installed both binaries, found the workspace connector, reproduced its report baseline, and locked all ten platform assets. A selector that matched the wrong archive and a missing Windows workspace archive both failed the corresponding checks. |
| **Internal capability docs audit** (2026-11-26) | Built the 0.2 CLI from `25a208a`. Ran the federation guide and `scripts/m5-acceptance.sh` with local Git repositories. Checked preview, status 3, refused self-approval, and a verified file on the origin after approval. Generated standalone HTML and web output with the starter fixtures. Built the published Astro integration with Node.js 24 and Astro 7.4.13, linted the Pages workflow, and staged its report in isolation. Ran the campaign from a disposable checkout, checked assessments with the repository connector settings, and verified a scoped refresh changed the `brokenLinks` field. See the [capability audit](./audits/internal-capabilities-2026-11-26.md) for evidence and limits. |
| **Public docs audit** (2026-11-26) | Compared all 31 live content routes against Backstage and six open-source baselines. Built source at `c14c9fb`. Ran the quickstart from a fresh Git repository, including baseline creation, detection of a broken link, and recovery. Verified fixture ownership and field permissions over CLI, HTTP, and MCP. Prepared a Postgres 16 and OpenFGA 1.22.1 source deployment and verified readiness, a token-authenticated identity, and a 401 without a token. The connector scaffold passed 10 conformance checks and emitted the documented sample. The local action suite passed. See the [docs audit](./audits/public-docs-2026-11-26.md) for the scorecard, sources, and remaining work. |
| **Mise maintainer setup and release install** (D01M8BJDPAP97XH4AQSQCN1C0X2, 2026-11-26) | On Linux x86-64 with mise 2026.11.14, the checkout installed all 14 tools, including Rust 1.97.0, Clippy and rustfmt from an empty rustup home. Cargo build, fmt, Clippy and workspace tests passed. The frozen pnpm install, frontend checks, docs build, OpenFGA model tests and the 42-case Python parity check passed. The GitHub backend installed the separate CLI and workspace connector from the published v0.1.1 Toolbox release. For v0.2.0, `dist plan` listed the expected archives for all five targets and `dist build` produced the Linux x86-64 archives. The starter's unchanged mise config installed those archives with their checksums via a loopback GitHub API fixture. `seikika --version` returned 0.2.0, `seikika doctor .seikika` found the workspace connector, and the starter report wrote and rechecked its baseline. Live v0.2.0 downloads depend on release publication. |
| **Seikika rename** (D01M8B8PPJ47YR81JZ3ZYHCFHCZ) | The renamed Rust workspace built and passed 328 tests. The self-portal, reference portal, and starter fixtures passed. The independent Python oracle and Rust CLI produced the same five reference files byte for byte, and OpenFGA passed 3 model tests, 16 checks, and 3 list-object cases. Workspace, surfaces, and CI-lint connector conformance passed with the renamed protocol and binaries. The TypeScript manifest builder produced the same 635 canonical lines as the reference manifest. The CLI/Python validation parity check passed all 42 cases, and both scoped npm packages packed successfully. The operator plugin passed both Agent Plugins 1.0.0 schema checks and all 43 skill validations. Historical benchmark excerpts use the current name. Their original spellings are available in Git history. |
| **Astro and Vue portal** (D01M8A5518E6GYEY9EG8Z7FPXK2, 2026-11-25) | Built the GitHub Pages artifact with 34 docs pages, the report, and 70 Storybook stories. All 280 story probes passed across two viewport sizes and two color schemes. Browser checks covered the hosted portal, offline HTML without subsidiary requests, the Pages report, Storybook, the CLI reference, and the npm catalog. A hosted refresh through the reference connectors advanced the generation and updated a scorecard rule. Packed both public npm modules and built an independent Astro consumer with a custom mount path. The [design audit](./audits/astro-vue-portal-2026-11-25.md) records both review rounds. |
| **GitHub connector integration with Emulate 0.14.0** | Four cases passed after a clean lockfile install. The built connector returned scoped repository facts and a missing ID, followed CODEOWNERS precedence after file deletions, exchanged a signed App JWT and respected its selected repository, and surfaced a 401 as a failed refresh. Coverage and remaining API gaps are listed in the [maintainer SDLC](./design/maintainer-sdlc.md#github-connector-test-proposal). |
| **DX Benchmark record correction** (D01M83RDWR52WVNER0MV5T84NSX, D01M83RDWQ5EVKY5SFHDWAD5HFH, 2026-11-23) | An agent that designed neither benchmark adjudicated connector-ab and deploy-ab from their records. **deploy-ab prompts:** recovered from the first user message of all five launches. The two Seikika launches are byte-identical, and so are the three Backstage launches. They are committed in `experiments/deploy-ab/prompts/` with sha256 sums. **deploy-ab facts:** both Seikika agents' final messages say the `seikika-acme:local` image and the `acme-portal-1` container "were already correct" and only needed restarting, though the prompt says the portal is not running and the database is empty. `probes.py` S2 sends only Seikika `x-seikika-user` and `?as=`. The rerun's unscored Backstage launch `bc-49ebdbc7` made 80 tool calls that overlapped the scored launch `bc-c748ae14` by about 10 minutes. **connector-ab facts:** `git log -- experiments/connector-ab/prompts experiments/connector-ab/scaffolds` shows that only arm A's prompts and `RUN.md` changed between rounds (3f9641b, c1f5feb). Ocean's and Backstage's `RUN.md` still read "How to run (fill this in)". Backstage's unchanged phase 1 took 29, 38 and 29 calls. The v3 phase-3 discarded scores belong to A (Seikika) and B (Ocean), not C (Backstage). **Outcome:** connector-ab v1 failed C1 and C2 and held C3, and v2 and v3 are overfitted and within noise. deploy-ab is inconclusive. **Protocol 2** is enforced by `maintainer-benchmark` rules `method-registered` and `sound-method`. `seikika test portal` gave 111 passed, 0 failed. Write-ups: [connector-ab](../experiments/connector-ab/ADJUDICATION.md), [deploy-ab](../experiments/deploy-ab/ADJUDICATION.md) |
| **deploy-ab, first run** (2026-11-23) | L2 (`probes.py`) and L4 (`--suite l4`) passed on the Acme seed with no `--fixtures` before either agent. Arms were sequential, Seikika then Backstage, model `inherit`. Seikika at `http://127.0.0.1:8080` passed S1–S3 and T1–T4 (38 tool calls, 178 s). Backstage at `http://127.0.0.1:7007`, created with `@backstage/create-app@0.9.4`, passed S1 and S3 and failed S2: the entity page is the guest shell and does not contain `payments-api` or `group:payments` (138 tool calls, 1063 s). Neither transcript nor Task result contained a token count. OpenFGA mirror commit `846caa914481d402496ef392fd238870d27fc10d`. create-app rejected Node 22.23.5; that arm used Node 24.22.3. Hypothesis deploy-usable does not hold. Details in [experiments/deploy-ab/RESULTS.md](../experiments/deploy-ab/RESULTS.md). Adjudicated as inconclusive (D01M83RDWR52WVNER0MV5T84NSX) |
| **deploy-ab, rerun** (2026-11-23) | Same probes. The portal image pushes the directory. Seikika at `http://127.0.0.1:8080` passed S1–S3 and T1–T4 (46 tool calls, 136 s, glue 0). Backstage at `http://127.0.0.1:7007` passed S1 (13 entities) and S3 and failed S2: the page title is `Scaffolded Backstage App` and the HTML does not contain `payments-api` or `group:payments` (82 tool calls, 626 s, 207-line catalog module). The catalog API has the entity. No token counts. Defeat: changing Seikika cannot make Backstage pass S2 or make the runtime return tokens. Details in [experiments/deploy-ab/RESULTS-v2.md](../experiments/deploy-ab/RESULTS-v2.md). Verdict superseded: inconclusive, not a defeat (D01M83RDWR52WVNER0MV5T84NSX) |
| **Local deploy simulation** (Q19, [design/local-simulation.md](./design/local-simulation.md), 2026-11-23) | Read from GitHub: Score spec README and `score-v1b1.json` (`score.dev/v1b1`; containers, resources, HTTP and exec probes), `score-compose` README (Postgres outputs `host`/`port`/`name`/`username`/`password`; HTTP probes validated and ignored; limits ignored), Tilt README ("Kubernetes for Prod, Tilt for Dev"), kind README (v0.33.0, kubeadm nodes, CNCF-certified), Compose `develop.md` (`develop.watch`), floci-gcp README and `docs/services/cloud-run.md` (Cloud Run Admin v2, Docker execution injecting `PORT` and `K_*`, `gcloud` unsupported because it uses the v1 API; MIT; repo created 2026-05-17), Backstage `system-model.md` and root `catalog-info.yaml` at `feeadd4d4efcbda9f1573b95e356e0f3fc0b5d17`. Fetched Cloud Run's container contract (`0.0.0.0`, `PORT`, `SIGTERM` then about 10s) and the local test doc (`docker run -e PORT`). Search excerpts, not full reads: docs.tilt.dev (`docker_compose`, `tilt get`; the host is blocked), CNCF Score sandbox date 2024-07-08, Forgejo API docs and forgejo/forgejo#9285 (the API will never be the GitHub API), Backstage golden-path deploy (stateless container, external Postgres, sample catalog marked demo), Skaffold's Cloud Run deployer (needs a GCP project). **Not run:** Tilt, `score-compose`, kind, Helm, Forgejo, floci-gcp, `npx @backstage/create-app`. OpenFGA pin `d67ba7b1d2eaf945cffab3a9129ca1a4c7ad5251`. This repo: `seikika serve` binds `SEIKIKA_LISTEN` default `127.0.0.1:8080` and does not read `PORT`; the github connector already takes `GITHUB_API_URL` |
| **OTel local testbed** (`experiments/otel-testbed`, otelcol-contrib 0.142.0, 2026-11-22) | `scripts/score.sh` against `seikika serve --fixtures` with `OTEL_EXPORTER_OTLP_ENDPOINT`: resource `service.name=seikika`, `http.server.request` spans, OTLP file metrics `seikika_snapshot_lag_seconds` + `seikika_ingest_records_total`, JSON stderr `trace_id` matching an exported span, `/metrics` catalog types. CI job `otel-testbed`. No SaaS backends. |
| The authorization doc's OpenFGA model + `.fga.yaml` test, run with the real `fga` CLI (`go install github.com/openfga/cli/cmd/fga`) | 6/6 checks, 2/2 ListObjects, 1/1 ListUsers pass; flipping one expectation fails as expected. Found that `fga model test` refuses `../` model paths, so tests sit beside `fga.mod` |
| `plugins/seikika-operator/plugin.json` and `mcp.json` against the official Agent Plugins 1.0.0 JSON schemas (`jsonschema`, Draft 2020-12) | Valid |
| All operator-plugin skills with `skills-ref validate` | Valid |
| Naive full recompute, 100 CEL rules × 100k entities (cel-rust 0.16 at `004a4b8`, 4 vCPU), [`experiments/full-recompute`](../experiments/full-recompute) | 6.3–7.1 s single-threaded, 1.75–2.0 s on 4 threads; team closure + roll-up 5–7 ms. Basis for [adversarial-critique.md](./adversarial-critique.md) §7 (H4) |
| Reference portal: `seikika.yaml` + 40 connector/executor messages against the JSON Schemas (`examples/reference-portal/tools/validate.py`, jsonschema 4.26, Draft 2020-12) | 0 errors; negative cases (an action with neither `expect` nor `unverified`, an `enum` field without `values`, an unknown source id, a `refresh` command without a scope) are all rejected |
| Reference portal: pipeline oracle and hand-written expectations (`tools/reference.py --check`, cel-python 0.5.0) | 20/20 assertions pass; outputs reproducible; a deliberately wrong expectation fails |
| Reference portal: OpenFGA model over the *derived* tuples (`fga model test --tests authz/model.fga.yaml`) | 3/3 tests, 16/16 checks, 3/3 ListObjects; a flipped expectation fails |
| GitHub REST OpenAPI description (`github/rest-api-description` at `c9c95fe`, 14 MB JSON from raw.githubusercontent.com) | Add/remove-repository-to-installation path and app support confirmed; `installation_repositories` permission and `offline_access` not yet described; installation webhooks are app-only. See [examples/approved-github-apps.md](./examples/approved-github-apps.md) §2.6 |
| TypeScript builder prototype (`experiments/typescript-builder`, TypeScript 7.0.2, tsx 4.23.15) | Rebuilds the reference `seikika.yaml` identically (598 canonical lines; a one-value change is detected); output passes the manifest schema; 8/8 deliberate mistakes are compile errors after adding `NoInfer`; tsc 0.38 s, print 0.34 s |
| Durable schema (`experiments/durable-schema`, Postgres 16.15) | DBOS-compatible subset: duplicate idempotency key rejected, step replay returns the stored output, a dead instance's workflow is recovered, a signal is consumed once |
| Reference portal form-subset check (`tools/validate.py`) | An action input using `oneOf` is rejected |
| **M0: `seikika validate`** (Rust workspace; jsonschema 0.61, cel 0.16, serde_norway 0.9 as the maintained fork of the deprecated serde_yaml) | Reference portal: 0 errors (manifest + 29 fixture messages), 10 ms release / 63 ms debug. `scripts/validate-parity.py`: 25 checks, 0 mismatches; the 15 cases `tools/validate.py` rejects are rejected with the expected codes, and 9 more are caught by Rust-only checks (CEL syntax and variables per site, duplicate names, relation targets, authority fields, connector record keys, fixture record kinds, missing files). `cargo test`: 10 tests pass, and the negative-case test fails when an expectation is wrong. `cargo clippy -D warnings` clean |
| **M1: derived-state pipeline** (`crates/seikika-derive`) | The five reference outputs are **byte-identical** to `tools/reference.py`'s (`cargo test -p seikika-derive`, and `seikika derive --out` + `cmp`); 20/20 hand-written expectations pass through `seikika test`; output is independent of arrival order; `seikika plan --local` reports field (with provenance), level, rule, tuple, option, action and MCP-tool changes. Scale (`cargo run --release -p seikika-derive --example scale`, 4 vCPU): 100k services, 1k teams, 10k users, 2M relations, 100 rules → **7.3–8.4 s** per full recompute (budget 10 s). The first version took 36 s: binding a CEL variable deep-converts maps and lists, so the pipeline now binds each entity once per stage and evaluates all its expressions in that scope, numbers entity ids for relation building, and passes `inbound` lists lazily |
| **M2: Postgres, ingest API, snapshot loop, REST reads** (`scripts/m2-acceptance.sh`, Postgres 16.15) | Fixtures pushed through `POST /v1/ingest` (+ native values through `PUT …/native/…`) give **byte-identical** outputs to M1 (`GET /v1/ops/derived`); a delete is invisible at `min_snapshot=N` and the restore visible at `N+1`; after a restart the snapshot id (`6.7923bd208160`) and outputs are unchanged; the publisher wrote all 22 derived tuples to `seikika.derived_tuples`. `crates/seikika-api/tests/api.rs` covers A5 (CEL filter), projection, pagination, native-field rules and problem responses with the in-memory store |
| **M3: authentication and authorization** | DSL → JSON converter equals `fga model transform` for the reference model and an all-operators model. The reference `.fga.yaml` passes through the Authorizer (`seikika test`: 3/3 tests, 16/16 checks, 3/3 ListObjects). Authn tests: IAP-style ES256 and OIDC RS256 JWTs verified against a JWKS; wrong audience, expiry and tampering rejected; PATs and dev headers. `scripts/m3-acceptance.sh` (Postgres 16 + OpenFGA v1.22.1 as a co-process over the tuple view): A3 (erin: levels, rules redacted with "members of group:checkout and portal admins"), A4 (bob: failing rules and fixes), A10 (erin's preview → 403 naming `can_install_apps`; bob → 200), PAT → `user:alice`, membership removal enforced after **0.63 s** (SLO 60 s), and OpenFGA's own tuple table holds **0 rows** (21 rows served through the view). In-memory OpenFGA test: revocation after 125 ms |
| **M4: agents and connectors** (`scripts/m4-acceptance.sh`, Postgres 16 + OpenFGA v1.22.1, Chromium via Playwright) | Fed only by real connectors (github and git-files in-image against `tools/mock_github.py` and a local checkout; the IdP via the SCIM connector provisioned by `tools/scim_feed.py`): the five derived outputs are **byte-identical** to the reference model. Conformance kit: github 13/13, git-files 10/10. A1 (`seikika owner` → MCP: verified via CODEOWNERS), A2 (ledger unverified, with the CODEOWNERS evidence and fix), A3 (erin: levels, details locked with who can see them), A4 (bob: failing rule and fix), A5 (CEL filter → ledger, legacy-tool, platform-infra), **A11 in a browser**: Refresh → snapshot 24 → 27 in 872 ms, `branch-protected` pass → fail after the mock GitHub change. SCIM membership removal enforced in 0.56 s. The first A11 run failed because the page unmounted its Refresh control while reloading; fixed by keeping data on screen during reloads |
| **Maintainer loop timings** (4 vCPU container, warm caches, after M4) | Rebuild after editing `seikika-derive` 2.1 s, `seikika-api` 1.4 s; `cargo test` 3.6 s (30 tests); `cargo clippy --all-targets -D warnings` 4.7 s; `seikika test examples/reference-portal` 0.2 s; `scripts/m4-acceptance.sh` 7.9 s; `scripts/validate-parity.py` 25 checks, 0 mismatches. Recorded in [design/maintainer-sdlc.md](./design/maintainer-sdlc.md) §3 |
| **Seikika for Seikika** (`portal/`, `scripts/self-portal.sh`, D65) | `report --static` 1.2 s; full `report` (cargo test + clippy for 15 crates) 1 min 59 s; live `serve` with both connectors, MCP `query` over the stdio bridge, and `refresh crate:seikika-store` in 7.2 s (only that crate's test and clippy jobs rerun). `seikika test portal`: 16/16 expectations over curated fixtures. Workspace metrics cross-checked against `grep` for test counts per crate (all 14 match). First-run results in [design/seikika-for-seikika.md](./design/seikika-for-seikika.md) §5. Rule false positives found and fixed: numbered `## 5. Sources` headings; quoted "SDLC". A time-estimate rule was dropped (market facts look like estimates). Authoring-agent loop on `maintainer-docs`: 5 failing docs fixed; after rebuilding the connector (child process killed, supervisor restarted it) and `refresh`, 4 rose to silver and 1 failed on a forward link to the not-yet-written design doc |
| **Seikika for Seikika: fresh-agent run** (general-purpose agent, only CLI/MCP to the portal, goal "raise `user-mcp`") | `user-mcp` 4 silver + 7 bronze (snapshot 18) → 11 gold (snapshot 27), confirmed independently with a stricter `documented` rule. Changes: 15 MCP input descriptions; `crates/seikika-api/tests/mcp.rs` with 5 contract tests (every tool over `tools/call`, `refresh_entity` against a simulated remote connector), passing 5 consecutive runs. After review: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (workspace) and parity all pass. 56 tool calls; refresh about 0.6 s per entity. Friction → findings F9–F14 in [design/seikika-for-seikika.md](./design/seikika-for-seikika.md) §7 |
| **Core gaps closed (D66)** | Rule evidence, `scorecard_report`/`seikika scorecard`/`/v1/scorecards`, `scores` in query filters, `seikika report` (md/json/html) with a ratchet baseline, dropped-relation diagnostics, refresh change lists, `SEIKIKA_MCP_TRACE` + runner `tally`, `get` fields/outbound, structured `scorecard_status` filter, help on every CLI argument. MCP contract tests 7/7 (new: scorecard_report, query-by-scores, get fields/outbound, refresh changes); `seikika test portal` 22/22; reference outputs byte-identical; parity 25/25. `report --skip runner` 1.3 s; full report (tests, clippy, MCP trace) about 2 min, observing all 12 tools. Ratchet checked by mutating a fixture copy: 2 regressions and 1 improvement reported, exit 1. **The ratchet caught a real regression** in this change (runner `execute` complexity 16 > 15); fixed by splitting it, baseline untouched. HTML report 38 KB, no console errors, no horizontal scroll at 390 px (Playwright, light and dark) |
| **Betterer and alternatives** (D67) | Read from source: `phenomnomnominal/betterer` (HEAD 2025-08-09; npm: 5.4.0 on 2022-08-09, 6.0.0-alpha.1 on 2024-12-01; GitHub search: 639 stars, about 295 `.betterer.results` files in public code). Baselines in ESLint (bulk suppressions), PHPStan, basedpyright, golangci-lint (`new-from-*`) and OpenSSF Scorecard (19 default checks; 1.3M repos weekly) read from their repositories; detekt, RuboCop and SonarQube unverified (docs not reachable or not matched). `.betterer.results` parser in the workspace connector, tested on a file from Betterer's own test snapshots. Details: [design/ratchets.md](./design/ratchets.md) |
| **Report GitHub Action** (D69) | `actions/report/action.yml` validates against SchemaStore's `github-action.json`, and `.github/workflows/ci.yml` against `github-workflow.json` (0 errors, after restoring the `on` key PyYAML reads as `true`). actionlint could not be installed in this session (blocked), so the workflow is not linted beyond the schema. `run.sh` run locally against a pilot repository made from the starter, through every result: `missing-baseline` (exit 1), `update` creating `results.json`, `pass`, `regressed` (deleting CODEOWNERS: 3 rules now fail), `stale` (adding a LICENSE: improvement not recorded), `check` passing the same stale state, an unknown mode and a missing portal (`error`, exit 2), with a relative `seikika-dir` and a `working-directory`. A first classifier matched "no regressions" as a regression; fixed by matching the verdict phrase. The build-from-source path and the uploaded artifacts are exercised only in CI (`report-action` job), not yet observed on GitHub. Starter portal: `seikika test` 5/5; on this repository it reports no CODEOWNERS and no LICENSE (licence Q1). `seikika validate` accepted a CEL call to an undeclared function (`flatten`) that failed only at derive time: more evidence for Q10 |
| **CI observed on GitHub for the first time** (runs 7–10, `ubuntu-latest`) | `ui`, `typescript-builder` and `reference-portal` pass. **`rust` failed at M2 acceptance in every run:** the image has no `/usr/lib/postgresql/16/bin/initdb`, so M2–M4 acceptance and every later step (the reference-portal comparison, Seikika for Seikika) never ran in CI. Fix: CI installs PostgreSQL 16 from the PGDG apt repository, and the scripts fail early with a hint. **`scale-budget` fails:** 2 threads, best of 3 full recomputes 24.4 s against the 10 s budget (7.3–8.4 s on the 4-vCPU dev container). Not changed: whether the budget is per hardware class, on a larger runner or at a smaller CI scale is a decision (v1-spec §10.4) |
| **CI after the PostgreSQL fix** (run 12, `807ff7a`) | M2 acceptance passes in CI for the first time; the new `report-action` job passes end to end (builds seikika from source, creates a pilot baseline, then passes the ratchet). M3 acceptance then failed at its revocation poll: a response without `scorecards` raised a KeyError; the poll now treats it as "not yet" and prints the body (`e420a0b`). `ci.yml` history on main: 11 of 12 runs failed (only run 1, M0, passed) |
| **GitHub Actions tools and standards** (D70) | zizmor 1.32.0 (pip) and actionlint 1.7.12 (`go install`) run on this repo: zizmor 30 findings (27 in `ci.yml`: 13 high `unpinned-uses`, 6 medium `artipacked`, 4 low, 4 informational; 3 in `actions/report/action.yml`), identical through the runner connector; actionlint 0 errors on `ci.yml`, and passing `action.yml` directly gives false errors (it lints workflows only). GitHub workflow dependency lockfiles (`.github/workflows/actions.lock`, `gh actions-lock`) found in `github/docs` (feature flag fpt/ghec, not GHES; zizmor support experimental). `seikika test portal` 31/31; ratchet `--ci` matches with both tools, and without them reports 7 unknown rules and refuses `--ci`/`--update`. Not verified: the `github-actions` connector against the real API (no direct API access here; statistics checked on run data read through GitHub's MCP tools and against the mock). A first install attempt (actionlint into a temporary GOPATH, combined with other commands) was blocked by the session's permission classifier; a plain pinned `go install` then worked |
| **Scorecards for scorecards** (D71) | `seikika describe scorecards` over this portal, the starter and the reference portal: 83 records (68 rules, 15 scorecards). First meta run: rules 32 gold, 1 silver, 9 bronze, 26 none (untested 26, never both outcomes on fixtures 18, no evidence 17, non-trivial without evidence 13); scorecards 3 gold, 9 silver, 2 bronze, 1 none (11 with an untested rule). CEL analysis: `validate` now rejects `join`/`flatten` (`cel.function`); probing showed member functions (`startsWith`) only resolve when called on a value, so the declared-function probe tries both forms. Introducing `newEntitiesAtLeast` without a bootstrap rule reported 27 meta entities as regressions; a scorecard new to the baseline now baselines first. The ratchet caught this change twice (`compare` 90 lines and complexity 16; the CEL walker complexity 17); both split, baseline unchanged. `--update` twice is stable and `--ci` matches. Disk filled during the build (Go module cache from the linter installs, research clones); cleared |
| **Agent assessments** (D79, D80) | `seikika describe portal` over three portals: 20 kinds, 190 fields, 9 connectors, 4 rubrics. Nine real assessments by this session's agent (six of rules, a scorecard and a crate; three reviews of those against `assessment-quality`), validated by `seikika assess check`. End-to-end CLI test pushes an assessment into a running server; MCP contract test for `assessment_brief`; `skills-ref validate` on `assess-entity` | `meta-rubric` found a criterion every assessment passed; `meta-assessment` put 6 of 9 assessments below silver for uncited reasons; reviews found an assessment that passed a criterion its own suggestion contradicted. All reviews are self-reviews, so `reproducible` is unsure |
| **Package registries** (Q15) | Renovate presets, gh-aw (`aw.yml`, imports, at-scale guide), APM (README read directly), Claude Code marketplaces, ESLint flat config, OPA/Conftest, CUE, KCL, Pkl, OpenTofu 1.10, Red Hat Developer Hub dynamic plugins, Go sumdb, Bazel Central Registry, npm/crates.io trusted publishing, GitHub immutable releases and attestations, OpenSSF Scorecard and OSPS Baseline | Config ecosystems split between git (Renovate deprecated npm presets; gh-aw, APM, marketplaces) and OCI (CUE, KCL, OPA, OpenTofu, RHDH). microsoft.github.io and github.github.com failed DNS from this session, so APM's schema and gh-aw's dependency page were read through search excerpts only. S4S: 5 of 143 rules contain repo-specific literals |
| **Binary distribution and the SDLC catalog** (D87, Q16) | dist (README, attestations, changelog), aqua (cosign and SLSA), mise (backends, aqua, mise.lock), npm platform packages (secondary), WASI 0.2 and Extism's component-model position, zizmor and actionlint install docs. `portal/sdlc/` declares 4 layers and 26 stages, read by the new `data` source; 4 stages assessed against `sdlc-stage-quality` | dist's latest release found is 0.30 (Sep 2025). The catalog's first run: maintainer/release, package-author/package and package-author/distribute missing; both build-connector stages partial. CI rebuilds OpenFGA, actionlint and fga from source and has no Rust cache (assessment of maintainer/build) |
| **D90 implementation** (releases, executable connectors, tools, packages) | `dist plan` (0.34.0, checksum-verified download): 6 apps × 5 targets; release.yml actions pinned by SHA (zizmor high 21 → 4, the rest from dist's template); image.yml clean under actionlint and zizmor (not run: no tag cut). `crates/seikika-cli/tests/install.rs` against a local release server: pin, install, doctor, tampered archive refused. A git package by hand: `SEIKIKA_GIT_URL=file://…` clone at `v0.1.0`, content hash pinned, `with: {failRateBronze: 15}` reaches the rule's CEL, tampering refused by `validate` and `install --frozen`. `packages/github-actions` extracted from S4S: ratchet identical; 9 package expectations pass | Rule names that embed a threshold (`fail-rate-under-20`) read wrong once parameterised; rename when the package is next versioned. CI tools now download by SHA-256 instead of `go install` |
| **CI runs 13–14 and the conformance kit on the new connectors** | Run 13/14: M3 acceptance passes in CI for the first time (the polling fix); `report-action` passes; M4 acceptance then failed at the github conformance kit (5 passed, 6 failed). Cause: the `github` connector advertised `workflow-runs` even when `actions` wasn't configured. Running the kit against the Seikika-for-Seikika connectors, which it had never covered, found more: the runner ignored resync `kinds` (wrong-kind records), and the runner and workspace refreshes over-returned and never reported unknown ids as `not_found`. Fixed (capabilities follow configuration; a `Sink` narrows runner output to what the command asked for; workspace refreshes one action ref and reports unknown prefixes); github 13/13, workspace 14/14, surfaces 13/13, ci-lint 11/11; CI now runs the kit on the three S4S connectors |
| **CLI skills** (D94) | One `SKILL.md` per leaf command under `plugins/seikika-operator/skills/<slug>/`, named with the invocation (`seikika assess brief`, `seikika connector test`, `seikika describe portal`). `cli-skill` bronze is a `SKILL.md` path in the command's `documentedIn`. Fixtures: `validate` passes, `push` fails and the evidence names `seikika push`. `maintainer-skill` scores the new files silver. `skills-ref` 0.1.1 (`python3 -m skills_ref.cli validate`) accepts every skill in the plugin, including the four that were already there. `seikika test portal` 98/98. Ratchet `--update` then `--ci` matches; no regressions. Not a harness load | A command help string is not loaded until the agent already knows the command |
| **YAML formatting** (D97) | Yamark 0.6.1 (Rust, MIT, `posit-dev/yamark` tag `v0.6.1`) with `compact = true`. `yamark format --check` on this repo's 36 tracked `.yaml`/`.yml` files: 8 ms once they are at the fixed point. The first format pass is not idempotent (8 files); the second pass is, and `--check` accepts it. Parsed `portal/seikika.yaml` is unchanged under PyYAML. `seikika validate` and `seikika derive` on the reference portal match `expected/` byte for byte; `seikika test` is 20/20 there (OpenFGA was not installed, so the `.fga.yaml` model test did not run), 5/5 on the starter, 9/9 on the github-actions package, and 98/98 on `portal`. `seikika assess check` stayed fresh. `tools/reference.py --check` and `tools/validate.py` pass after dropping PyYAML's YAML 1.1 timestamp resolver (`yaml.safe_load("reviewed: 2026-09-02")` is a `datetime.date`; serde_norway and Yamark keep a string). `scripts/validate-parity.py` is 25/25 when `validate.py` can import its loader; `python -I` does not put the script directory on `sys.path`, so the loader is loaded by file path. actionlint is clean on the workflows Yamark touches. `dist plan` rejects a reformatted `release.yml`, so that file stays dist's bytes (D98). Published timings (Yamark's site, secondary; the host 404'd and the numbers are in the tag's website sources): 4 MB YAML 79 ms vs yamlfmt 184 ms vs dprint 1.0 s vs Prettier 18.7 s. `crates/seikika-model/schema/*.json` was not rewritten | Yamark unquotes a timestamp because YAML 1.2 core schema has no timestamp type. Leaving the quotes would fail `--check` |
| **Re-assessment** (cursor-grok, against claude-code) | `seikika assess check portal --skip runner,github-actions`, then a brief and a new judgement for every stale subject. Git history of `portal/assessments/` is three commits (4568538, 7306984, fd90def); no file's verdicts were edited twice. Subject-hash drift: `crate:seikika-expr` `8c6869a49ad1` → `ba7cc118973e`; `sdlc-stage:maintainer/release` `6d7a093280de` → `49fc442fd1af`; `sdlc-stage:operator/build-connector` `dc88286bf099` → `2a5ee852aa40`. Fresh, and the same verdicts: the four `rule-quality` files, `scorecard:seikika/maintainer-ci-reliability`, and `sdlc-stage:package-author/distribute` (that stage still says Q15 is open). `maintainer/build` stayed fresh (`f09419482056`) but its `reuses-artifacts` reason cited a CI file that now downloads OpenFGA, actionlint and fga (`scripts/ci-tools.sh`) and caches cargo; the verdict stays fail because `report-action` and `scale-budget` still compile Seikika | Verdict changes, each tied to a source: `build-connector` `decoupled-from-core` fail → pass (`connectors.rs` resolves `github:` packages, D90). `crate:seikika-expr` `one-responsibility` and `small-contract` pass → fail; the crate docs in `lib.rs` were already M0-only in the previous file, and `eval.rs` returns `cel::Value`. `replaceable-defaults` stays fail, `tests-match-risk` stays unsure. Release stays fail on the same three criteria; the workflows now exist (`release.yml`, `image.yml`) but no tag has been cut and `actions/report` still builds from source. Second-assessor reviews of the unchanged `has-tests` and `maintainer-ci-reliability` assessments: `reproducible` unsure → pass. The crate review was rewritten for hash `77d1bcf778ea` and `reproducible` stays unsure, because the same session wrote the assessment. `meta-rubric` on `assessment-quality` stays silver; `discriminates` now also names `complete`, because that criterion passes on all three reviews |
| **Agent skill standards** (D72) | `workspace` emits one `skill` record per `SKILL.md` (spec frontmatter checks, trigger words on word boundaries, body size as characters/4, eval cases in `evals/evals.json`, hidden Unicode, high-precision secret shapes). `maintainer-skill` on the four operator skills: all bronze (no fenced example; `add-scorecard` also names no limit; none have eval cases). `add-permission`'s description now says *when*. Fixtures: focused at gold, partial at bronze, unsafe at none. New rules and the new scorecard are meta gold. `seikika test portal` 43/43. Workspace conformance 15/15 (skill resync: 4 records). Ratchet `--update` then `--ci` matches; no regressions. Not run: SkillSpector, SkillEvaluator, or a paired with/without-skill trial |
| **Connector standards** (D73) | `workspace` emits one `connector` record per `crates/seikika-connector-*/Cargo.toml` (description, crate docs, `run_stdio`/`run_remote`, `snapshot_complete`, `not_found`, documented kinds, `#[test]` count, CI lines that name the binary, secret shapes outside `#[cfg(test)]`). `maintainer-connector`: github, runner and workspace at gold; git-files and scim at bronze (no unit test). Push-only scim is exempt from snapshot and `not_found`. Fixtures: focused at gold, partial at bronze, unsafe at none. New rules and the scorecard are meta gold. `seikika test portal` 46/46. Workspace conformance 16/16 (connector resync: 5 records). Ratchet `--update` then `--ci` matches; no regressions. Not run: Airbyte acceptance tests, a Singer sync, or Ocean `sail` |
| **Dependency standards** (D74) | `workspace` emits one `dependency` record per direct normal Cargo dependency (requirement, users, `Cargo.lock` versions and sources, `[workspace.dependencies]` membership). Dev-dependencies are excluded. `maintainer-dependency`: 16 gold, `regex` and `walkdir` silver (shared, not inherited), `sha2` (`0.10.9` and `0.11.1`) and `syn` (`2.0.119` and `3.0.10`) bronze. No git source and no wildcard. Fixtures: focused gold, partial bronze, unsafe none. New rules and the scorecard are meta gold. `seikika test portal` 49/49. Workspace conformance 17/17 (dependency resync: 20 records). Ratchet `--update` then `--ci` matches; no regressions. Not run: `cargo deny`, RustSec, OpenSSF Scorecard |
| **AGENTS.md standards** (D75) | `workspace` emits one `agent-doc` record per `AGENTS.md`, `CLAUDE.md` and `GEMINI.md` (canonical filename, relative links, command lines, line count, a `decisions.md` mention, hidden characters, high-precision secret shapes). `maintainer-agent-doc`: `AGENTS.md` and `CLAUDE.md` both gold (134 lines with `cargo test` and a decision-log link; the alias is five lines that point at `AGENTS.md`). The new design doc lands at silver. Fixtures: focused gold, partial bronze, unsafe none. New rules and the scorecard are meta gold. `seikika test portal` 52/52. Workspace conformance 18/18 (agent-doc resync: 2 records). Ratchet `--update` then `--ci` matches; no regressions. Not run: an LLM reading of the prose |
| **npm manifest standards** (D76) | `workspace` emits one `package-json` record per `package.json` outside `node_modules` (name, private or version, ranges, sibling lockfile, check scripts, whether CI runs `npm install`, secret shapes). `maintainer-package`: `ui/package.json` and `experiments/typescript-builder/package.json` both silver (private, `package-lock.json`, a `build` or `check` script; no description, no `engines.node`, and both CI jobs run `npm install`). Fixtures: focused gold, partial bronze, unsafe none. New rules and the scorecard are meta gold. `seikika test portal` 55/55. Workspace conformance 19/19 (package-json resync: 2 records). Ratchet `--update` then `--ci` matches; no regressions. Not run: `npm audit`, `npm ci` itself |
| **JSON Schema standards** (D77) | `workspace` emits one `json-schema` record per `crates/seikika-model/schema/*.json` (`$schema`, `$id`, title, description, remote `$ref`s, whether `schema.rs` or the reference validator names the file). `maintainer-schema`: manifest, connector-messages and executor-messages all gold. Open payload objects are not required to set `additionalProperties`. Fixtures: focused gold, partial bronze, unsafe none. New rules and the scorecard are meta gold. `seikika test portal` 58/58. Workspace conformance 20/20 (json-schema resync: 3 records). Ratchet `--update` then `--ci` matches; no regressions. The compiler was not changed |
| **Example standards** (D78) | `workspace` emits one `example` record per README under `examples/` and `experiments/` and per file in `docs/examples` (heading, relative links, command lines, a design or decision citation). `maintainer-example`: 9 gold. `examples/reference-portal/executors/github-apps/README.md` is bronze: links resolve and it cites D40, and it names no command that checks the executor. `expected/` was not regenerated. Fixtures: focused gold, partial bronze, unsafe none. New rules and the scorecard are meta gold. `seikika test portal` 61/61. Workspace conformance 21/21 (example resync: 10 records). Ratchet `--update` then `--ci` matches; no regressions |
| **Plugin, alias, citation, supply-chain and repository standards** (D81–D86) | `workspace` emits one `plugin` record per `plugins/*/plugin.json` (1.0.0 schema, name, description, skill paths, `mcp.json`, a one-token stdio command, header secrets, `..` paths) and one `repo` record per checkout (Dependabot gaps, a `github/codeql-action` workflow, whether that action is pinned, a `SECURITY.md`, CODEOWNERS for `.github/workflows/ci.yml`). `agent-doc` also matches `.cursorrules`, Copilot instructions, and `.cursor/rules` and `.claude/rules`, and reports backtick check commands that do not appear in a workflow. `doc` reports cited decision ids that are not rows of `docs/decisions.md`. A second derive pass scores `maintainer-repo` from `cards`: the level is the lowest constituent in `policy.repoRollup`, with unknown rules and `/demo/` fixture ids excluded. `maintainer-plugin`: `plugins/seikika-operator` gold. `maintainer-agent-doc`: `AGENTS.md` and `CLAUDE.md` both gold. `maintainer-docs`: 61 silver, 8 skipped; the four new design docs are silver. `maintainer-supply-chain` and `maintainer-repo`: `repo:seikika/seikika` none (no Dependabot file, no code-scanning workflow, no `SECURITY.md`; the repository level follows that none). Those two files were not added in order to pass. New kinds, fields, rules and the three scorecards are meta gold. `seikika test portal` 89/89. Workspace conformance 24/24 (plugin resync: 1, repo resync: 1, doc resync: 69). Reference portal `expected/` was not regenerated. Ratchet `--update` then `--ci` matches; no regressions. Not run: loading the package in a second harness, code-scanning alert counts, `npm audit` |
| **Public docs site** (D91) | A Starlight site in `site/` (`base` `/seikika`, project Pages). `astro build` (Astro 7.4, Starlight 0.43) emits 7 pages. Root-relative markdown links are not rewritten with `base`, so each one includes `/seikika`; the built HTML has no link that starts at the domain root. `workspace` emits one `site-page` record per content page (title, description length, draft, sidebar reach from `astro.config`, resolving links including root-relative slugs, secret shapes). `maintainer-site`: all 7 pages gold. `package-json:site/package.json` gold (`npm ci` in `.github/workflows/pages.yml`). That workflow is `maintainer-ci-security` gold and `maintainer-ci-reliability` none (no run history). `actions/checkout` and `actions/setup-node` are pinned to commits in `ci.yml` as well, so `pinned-everywhere` passes. Fixtures: focused gold, draft bronze, unsafe none. New rules, the scorecard, the kind and its fields are meta gold. `maintainer-docs`: 63 silver, 8 skipped. `seikika test portal` 92/92. Workspace conformance 25/25 (site-page resync: 7, package-json resync: 3, doc resync: 71). Reference portal `expected/` was not regenerated. Ratchet `--update` then `--ci` matches; no regressions. zizmor 1.32.0 reports no findings on `pages.yml` (3 suppressed). Not run: a browser pass of the published Pages URL, which is not live until the repository's Pages source is GitHub Actions |
| **Portal report on the docs site** (D92) | `site/public/report/index.html` is `seikika report portal --skip runner,github-actions -o html` (286913 bytes). A second run matches byte for byte. The Starlight page `site/src/content/docs/demo/report.md` links to `/seikika/report/`, which resolves because the file is under `site/public`, and the page is `maintainer-site` gold. CI `cmp`s the committed file with a fresh run. The test runner and the GitHub API stay skipped, as in the fast ratchet |
| **Report slots** (D93) | `<seikika-report>` renders scorecards in a shadow tree. Slots `header`, `nav`, and `footer` project light-DOM children; the host markup is not concatenated into the report. `-o html` inlines the element and the JSON (`site/public/report/index.html`, 323113 bytes). `-o web --out DIR` also writes `seikika-report.js` (10551 bytes) and `report.json` (312132 bytes). A second run matches byte for byte. A `</script>` inside the JSON is escaped. This site's host is `site/src/pages/report-hosted.astro`. `maintainer-site`: all 8 pages gold, including the demo page that links to the host. `seikika test portal` 92/92. Ratchet matches `portal/results.json`; no regressions. Headless Chrome loaded the host (slots filled, the page title kept) and the one-file page (slots empty, the page title set to the portal), switched a scorecard tab, and filtered the entity list to empty and back. Not run: the published Pages URL |
| **Hosted report UX** (D01M7XY1QYKW2D0HMSG50R0XTQH) | Reviewed OpsLevel Maturity Report, Cortex Bird's eye / All Scorecards, Port scorecards, OpenSSF Scorecard viewer, and dashboard design patterns. No existing UX skill covered this; added `report-ux`. Report JSON gains `catalog` (kind → ids). Element opens on Overview (fleet stats, kind grid, scorecards ordered by none/bronze), Catalog browse, and Scorecards with level/outcome filters and every rule outcome. Regenerated `site/public/report/` (js ~29 KB, json ~385 KB). Ratchet `--update` then `--ci` matches with zizmor 1.32.0 and actionlint 1.7.12. Unit tests 7/7. Headless Chrome screenshots of `#overview`, `#catalog/Crate`, `#scorecard/maintainer-crate`. Not run: live Pages URL |
| **Campaigns and tracks** (D01M7Y11G0YZT23W26Z9D3XW68Y) | Compared Spotify Soundcheck (tracks vs campaigns, milestones, target %), Cortex Initiatives (level or rule goals on a scorecard), OpsLevel Campaigns (DRAFT→ENDED; separate from continuous rubric), and Port Initiatives (dashboard mode). Design: manifest `tracks` + `campaigns` with `includes` (`atLeast` / `rules`); progress = meeting/inScope over intersection of non-skipped entities; surfaces on derive, report, CLI `campaign`, API `/v1/campaigns`, MCP `campaign_report`, minimal UI `/cgn`. S4S ships `portal/campaigns.yaml` (`skill-silver`, `cli-skill-coverage`). Vendor marketing hosts partially blocked; GitHub/docs mirrors used |
| **Design audit of the hosted report** (D01M85MK7FCRXH2TRMRKXTNA5GT, 2026-11-24) | `design-audit/scripts/capture.cjs` run with Playwright 1.49.1 (Chromium) and axe-core 4.10.2 over 8 routes × 2 viewports (1280×800, 390×844) × 2 colour schemes, against `seikika report portal --skip runner,github-actions -o web` served on loopback, with zizmor 1.32.0, actionlint 1.7.12 and ruff 0.14.0 on `PATH`. Four fresh local subagents audited blind, one per capture (before, then after each of three fix cycles); none saw source, diffs or another's scores. Usability 13 → 29 → 27 → 31 of 40, joy 4 → 11 → 11 → 12 of 16, tasks 2 → 4 → 5 → 5 of 5; serious axe-core nodes 986 → 0 and still 0 after cycles 2 and 3. The third and fourth audits ran on `main` after a rebase (1,566 entities, 48 scorecards, the Compare tab). `skills-ref validate` (agentskills main) passes `design-audit`, `report-ux` and `report`; `maintainer-skill` scores `design-audit` gold. Record: [seikika-report-2026-11-24.md](./audits/seikika-report-2026-11-24.md) |
| **Second design loop on the hosted report** (D01M868BY0KJNEYE9WBFZYEYFYH, 2026-11-24) | `design-audit/scripts/capture.cjs` (Playwright 1.49.1, axe-core 4.10.2) over 14 routes × 1280×800 and 390×844 × light and dark, plus a full-page shot cut into 800 px tiles, against `seikika report portal --skip runner,github-actions -o web` with zizmor 1.32.0, actionlint 1.7.12 and ruff 0.14.0 on `PATH`. Six reader tasks were fixed before the first capture. Each round was scored by a fresh local agent that saw only its capture, `metrics.json`, the live page and the rubric. Baseline: 1 of 6 tasks, usability 23, joy 10. Round 1: 6 of 6, 31 and 11. Rounds 2, 4, 5 and 6 each kept the loop going (U8, U1, U10 fell; U10 did not recover); rounds 7 to 36 met the bar with no fall only in rounds 18 and 28, and the usability total sat at 34.2 (standard deviation 1.6) over rounds 15 to 36, with falls and rises equally likely (14% of comparisons each); the loop ended on that plateau at round 36 with 6 of 6 tasks, usability 34 and joy 13, and its process was audited in [design-loop-efficiency-2026-11-24.md](./audits/design-loop-efficiency-2026-11-24.md). Serious axe nodes were 0 on every route in every round once the capture settled entry fades inside shadow roots (round 3). From round 6 the capture records `mobileOverflow` (scrollWidth − clientWidth at 390 px) per route; the entity page was 150 px over before its fix and every route is 0 after. Record: [seikika-report-2026-11-24-2.md](./audits/seikika-report-2026-11-24-2.md). |
| **Ratchet verdicts** (D96) | `crates/seikika-cli/tests/ratchet.rs` drives `seikika report --fixtures --baseline --verdict` through every verdict: `missing-baseline` (exit 1 under `--ci`), `--update` creating the file, `pass`, `regressed` (evidence grew 1 → 2 and a rule started failing, listed as data), `--update` refusing to write a regression, a new entity below the floor, `stale` (exit 0 alone, 1 under `--ci`), and a portal that doesn't load (`error`, exit 2, verdict still written). `actions/report/run.sh`, run locally on a pilot made from the starter, gives `regressed`, exit 1 and one `::error` annotation after adding an individual to CODEOWNERS. The failing path in the composite action (its last step) is exercised only in CI's `report-action` job. zizmor 1.32.0 suggests `uses: $/…` (GitHub's self-repository syntax, from GitHub's changelog of 2026-07-30 as cited in zizmor's docs; secondary) over `uses: ./…`, but actionlint 1.7.12 rejects `$/…` as a missing ref. So CI keeps `./…` and doesn't add a fourth use: the action's passing `ci` path is the Seikika-for-Seikika step |
| **Decision files** (D01M7XKEXQH4HG5371629M50E2G) | Compared ObjectId (BSON spec, 24 hex, seconds, 5-byte random plus a counter), xid (the same 12 bytes as 20 base32hex), KSUID (27 base62, no counter), UUIDv7 (RFC 9562 §5.7, 36 characters), TypeID (prefix plus UUIDv7) and ULID (ulid/spec, 26 Crockford characters, milliseconds, 80 random bits). ULID wins: string order is time order, two agents mint without a shared counter, and the alphabet is not the hex this repo already uses for hashes. `scripts/decision-id.py --self-test` matches oklog/ulid `TestAlizainCompatibility`: ms `1469918176385` and zero entropy encode as `01ARYZ6S410000000000000000`. Backfill: `git log --reverse -p` on the old table, 98 rows, 30 introducing commits, at most 32 in one second, zero inversions against D1–D98. The day heading on D1–D14 says 2026-11-18; the introducing commit is 2026-11-19T17:09:39Z, and the id uses the commit. Legacy citations were not rewritten. `cargo test -p seikika-connector-workspace` covers a legacy id and a lowercase ULID resolving, and `D999` missing | A question number can still collide. Questions stayed one file |
| **Scale profile** (`crates/seikika-derive/examples/scale`, 4 vCPU container, 2026-11-20) | **No regression since M1; the pipeline was never near the prototype's 3 s.** The spec's "measured ~3 s" was `experiments/derived-state-scale`, a prototype that skips mapping, provenance, relations by name, computed fields, tuples and options. M1 recorded 7.3–8.4 s for the real pipeline. Same machine, alternating: M1 (`c7ca831`) best 7.97 / 8.15 s, HEAD 8.24 / 8.57 s (+3–5%, within noise across runs); the prototype 3.9 s. CI's 2 vCPU gives 13.6 s. Tools: perf 6.8 (`linux-tools`; this VM has no hardware counters, so `cpu-clock` sampling, `-F 499 --call-graph fp`, built with `-C force-frame-pointers=yes` and `debug = line-tables-only`, after lowering `perf_event_paranoid` to 1), `rustfilt` to demangle, the pipeline's own `SEIKIKA_TIMINGS` stage laps, and jemalloc and mimalloc via `LD_PRELOAD`. samply 0.13.1 installs and needs the same `perf_event_paranoid`; Valgrind 3.22 (Callgrind, DHAT) is installed for exact instruction and allocation counts at smaller scale. **Hot spots:** (1) **allocation:** 38% of samples in glibc malloc/free; preloading jemalloc takes the best run from 8.2–8.8 s to 6.7 s, mimalloc to 6.95 s. (2) **serial glue between parallel stages, about 3.5–4 s at 4 threads** (1-thread vs 4-thread laps): relations 1.24 s on both (2M edges as owned `String` triples, a `rel.clone()` per edge into `HashMap<u32, BTreeMap<String, Vec<u32>>>`), merge 0.45–0.5 s, authority 0.2–0.3 s, about 0.6 s of map (cloning ids and 2M edge strings into the fragment maps) and about 0.75 s of computed (turning 2M inbound numbers back into `String` ids). (3) **repeated conversions:** each entity's fields are deep-cloned to JSON and converted to CEL twice (computed, then scoring), and each record goes CEL → JSON in the map stage; cel 0.16 deep-converts on variable binding (`TryFrom<&dyn Val>`, `clone_as_boxed`). (4) **per-rule work in scoring** (35% of samples): two `String` allocations per rule outcome (20M at this scale), a SipHash of each rule's CEL source to find its compiled program, `BTreeMap<String,_>` lookups (`memcmp` 7.8% overall). Scoring itself is on par with the prototype (12.2 s on 1 thread vs its 11.8 s total). Dropping `Derived` costs 8% of samples, outside the timed region |
| **Docs site by persona** (D63, D87, D91) | The public sidebar now leads with the four SDLC layers. New pages: `operators/` (build a portal), `authors/` (publish a standard), `users/` (use a portal), `maintainers/` (build Seikika). `astro build` emits 14 routes: 12 content pages, `report-hosted`, and the 404. `maintainer-site`: the four new pages are gold, and the edited pages stay gold. Against `seikika serve examples/reference-portal --fixtures`: `seikika owner repository:ledger --as alice` returns the unverified `group:payments` claim (CODEOWNERS names `@acme/platform`); `seikika score repository:checkout-web --as bob` reports `ownership` bronze with `branch-protected` failing; `seikika explain` on that rule returns the fix; `seikika scorecard ownership --level none` without a user is 401. Ratchet before `--update`: four new gold entities, no regressions, baseline stale | The package registry (Q15) and a tagged Seikika release are still open, and the persona pages say so |
| **mimalloc as the global allocator** (scale fix 1) | `seikika` and the scale example use `mimalloc` 0.1.52 (`#[global_allocator]`; safe code, so the workspace's `unsafe_code = "forbid"` holds). Best of 3 on this 4 vCPU container: **6.32 s and 7.05 s** on 4 threads (glibc 8.2–8.6 s), **10.15 s** on 2 threads pinned with `taskset` (glibc 13.6 s). jemalloc was 6.70 s via `LD_PRELOAD` but doesn't build for the `x86_64-pc-windows-msvc` release target; mimalloc does. M2 and M3 acceptance pass with it. `maintainer-dependency` scores it gold |
| **Serial glue removed** (scale fix 2, `seikika-derive`) | Relation edges are grouped by source and carry relation names borrowed from the manifest, so an edge allocates only its target (was three `String`s plus one per lookup); inbound lists live in a `Vec` indexed by entity number; the merge runs in parallel and moves values out of fragments instead of cloning them; inbound numbers turn back into ids in parallel. Outputs are byte-identical: `seikika derive` on the reference portal, the starter and the package tests portal, and `seikika report portal --fixtures -o json`, before and after; `cargo test` passes; the ratchet matches. Stage laps at 4 threads: map 1.65 → 1.04–1.07 s, merge 0.43–0.45 → 0.14–0.16 s, relations 1.24 → 0.41–0.45 s, computed 1.20 → 0.68–0.74 s. **Best of 3: 4.79–4.90 s on 4 threads, 7.99 s on 2** (with mimalloc; 8.2–8.6 s and 13.6 s at the start) |
| **Scale gate** (`scripts/scale-gate.py`) | Callgrind 3.22 with `--separate-threads=yes`, rayon on 2 threads, 10k services, one recompute: about 75–80 s per run. **Serial path** (inclusive cost of `FullRecompute::recompute` on the main thread) 751.8M and 752.7M instructions; **parallel** (rayon's workers) 10,858.5M and 10,861.4M: repeat runs within 0.11%. Cachegrind's whole-process total repeated within 0.0025% (13,093.3M to 13,093.7M), but it barely sees the regression just fixed: the pre-fix build (`a643b07`) totals 13,289.0M (+1.5%), while its serial path is 1,219.0M (**+62%**) and its parallel work 10,734.5M (−1.1%, because the merge moved into it). The gate flags that build and passes the current one. Wall-clock time moves to a weekly workflow (`scale-slo.yml`). It runs on `vars.SCALE_RUNNER` or `ubuntu-latest`, and judges the 10 s budget only with 4 vCPU or more. **On GitHub's `ubuntu-latest`** (run for `d602b4b`): serial 751,770,292 (−0.01% from this container's baseline), parallel 10,778,382,352 (−0.74%), so a baseline recorded locally holds in CI. The first fully green CI run after these changes was `646ed66`: `rust`, `acceptance` (M2–M4, with M3 steps 9 and 10), `scale-gate` and the rest |
| **OpenFGA wrong denials** (the A11 and A3 flake) | **Root cause: the tuple view labelled the wildcard `user:*` as `user_type = 'user'`.** OpenFGA 1.22.1 labels a wildcard `userset` (`pkg/tuple/tuple.go` `GetUserTypeFromUser`, called by its Postgres write path in `pkg/storage/sqlcommon/sqlcommon.go`). `ReadUserTuple` and `ReadUsersetTuples` filter on `user_type`; `ReadStartingWithUser` doesn't (`pkg/storage/postgres/postgres.go`). The reference model's `can_view` is `viewer from portal`, and `viewer: [user:*]`, so every view check rests on that one row. Whether a check denies depends on which read path OpenFGA takes, and it learns over the run which path to favour. A/B on one server, 200 direct checks per (user, consistency) arm: current view 10, 65, 105 and 153 of 200 denied; wildcard-fixed view **0 of 800**; current view again 198–200 of 200. That also explains the earlier controls: OpenFGA's Write API and its memory store set or need no `user_type`, so they never failed, while a table copy of the view kept the bad value. The suspected check cache was ruled out by the source: every check and iterator cache defaults to off in 1.22.1 (`pkg/server/config/config.go`), and Seikika enables none. **Fix:** `user_type` is `userset` for `#` usersets, `*` and `type:*`. M3 now asserts it for every row (step 9), and M3 and M4 passed three runs each. The recommendation to replace the view with Write-API sync is withdrawn: the view's design holds, and only one of its columns was wrong. **Leaked co-processes:** `serve` handled only Ctrl-C, so SIGTERM (scripts, CI, containers) left OpenFGA running. It now shuts down on SIGTERM too, dropping the child, which `kill_on_drop` kills. M3 step 10 checks it, and fails on the old code. SIGKILL still leaks the child: the usual Linux fix, `PR_SET_PDEATHSIG` in `pre_exec`, needs `unsafe`, which the workspace forbids |
| **Missing data, waivers, and the report gate** (D01M7Y5VWKW5TDS0VQWZFPRQ27N, D01M7Y5VWNAWB8K1DNMY31KQPQ0) | `tests-pass` and `clippy-clean` are `dataFrom: runner`. Run-history rules are `dataFrom: github-actions` and no longer use `has(entity.runs)`, so a skipped connector is `unknown` ("no data from connector …") rather than a failure. An all-unknown level is not granted. `--ci` refuses an unknown only when its `dataFrom` connector was not skipped; `ci-lint` is not skipped, so a missing zizmor still fails. Overview leads with `repoRollup`. `.github/zizmor.yml` is deleted. `no-high-findings`, `no-medium-findings` and `zizmor-clean` on `workflow:.github/workflows/release.yml` are waived and keep their evidence. CI no longer `cmp`s `site/public/report/`. `assess check` exits 1 on a stale recorded assessment. Pin fix text includes `git ls-remote` | The live levels are whatever `seikika report portal --skip runner,github-actions` records in this change. Code scanning has still not been observed on GitHub |
| **Repository ratchet** (the three cards that held `maintainer-repo` at none) | `actions/setup-python` pinned to `a26af69` (the `v5` tag, package 5.0.0). Every `actions/checkout` in `ci.yml` sets `persist-credentials: false`. zizmor 1.32.0 on `.github/workflows` and `actions`: `codeql.yml`, `release.yml`, `image.yml`, `pages.yml` and `scale-slo.yml` clean; `ci.yml` left with low `self-repository` (three `./actions/report` uses; actionlint 1.7.12 rejects `$/…`) and `adhoc-packages`, plus informational template injection; `actions/report/action.yml` one informational template injection. `release.yml` was not edited (D98). `.github/zizmor.yml` ignores `excessive-permissions`, `template-injection` and `unpinned-images` on that file only: workflow-level `contents: write`, `github.ref_name` in the plan step, and a container expression that is null for these targets. Supply chain, which D85 left empty on purpose: `.github/dependabot.yml` (cargo at `/`, `experiments/build-cost`, `experiments/derived-state-scale`; npm at `ui`, `site`, `experiments/typescript-builder`; github-actions), `.github/workflows/codeql.yml` (`github/codeql-action` init and analyze at `1bd86f2`, v4.39.4, `build-mode: none`, languages rust, javascript-typescript, python), `SECURITY.md`, and `.github/CODEOWNERS` (`.github/` owned by `@loganvolkers`). actionlint 1.7.12 clean on `ci.yml` and `codeql.yml` | Code scanning has not been observed on GitHub. `build-mode: none` can miss alerts that a build would see. Dependabot has not opened a pull request yet |
| **Out-of-box R2** (`experiments/out-of-box`, 2026-11-21) | The starter plus `packages/github-actions` (and `packages/pnpm-expo` for the pnpm workspaces), untuned, on four forks: OpenFGA (Go, 66 entities, 0.4 s), Codex (Rust/TS, 86, 11.9 s), gh-aw (Go, 518 workflow files, 965 entities, 11.8 s), PostHog (Python/TS, 271, 36.4 s); zizmor 1.32.0 and actionlint 1.7.12; run history skipped. **The first run failed on all four:** the `ci-lint` runner called `cargo metadata` in every repository, then zizmor rejected the `actions` input on the three without that directory. After those fixes, the first triage found false findings in five places: missing run data scored as failure (2,334 pairs, the largest class; PR #24 scores it `unknown`), actionlint not knowing new GitHub names (242 on gh-aw: `concurrency.queue`, `copilot-requests`; Codex's org runner labels), a corepack hash pin read as unpinned (Codex), a plain `pnpm install` in CI read as unfrozen, though pnpm's docs say it fails on a stale lockfile, a toolchain rule that required mise where there was none (PostHog's `.nvmrc`), and doc links: GitHub's root-relative `/x`, docs-site routes behind a base path, extensionless pages, and links inside code. gh-aw went from 788 broken links to 4 real ones, PostHog from 19 to 2. Verified as **true** on inspection: gh-aw's CODEOWNERS starts with `- @dsyme …`, which GitHub reads as the pattern `-`, so there is no catch-all; gh-aw's `DEVGUIDE.md` links `skills/…` where the files are under `.github/skills/`; PostHog's frontend CI runs `install --no-frozen-lockfile`; OpenFGA uses an action at `@main` on an `issue_comment` trigger with a write token. **After the fixes and #24's change:** 940 failing (entity, rule) pairs, 939 true (the exception: actionlint rejects Codex's object-form `runs-on`). Of the true ones, 660 (70%) are worth fixing: 420 findings, and 240 missing job timeouts in gh-aw's generated `.lock.yml` files, which one change in its compiler would fix. The other 279 are true but not worth it: 240 low-severity zizmor notes (mostly `self-repository`, whose fix actionlint 1.7.12 rejects), 37 missing `concurrency` groups on short PR workflows, and 2 deliberately partial CODEOWNERS. R2's bars (at least 80% true, at least half worth fixing) are met, with three caveats: an agent did the triage, sampling the evidence, not the maintainers; gh-aw's generated files dominate the counts; and it holds only once #24 merges. Seikika for Seikika's own baseline is unchanged by every fix |
| **Agent A/B (R3)** (`experiments/out-of-box/ab`, 2026-11-21) | The same general-purpose agent and model, a cap of 40 tool calls, no network. Arm A had the scorecards' rules and fix texts written out as a checklist (naming zizmor and actionlint, both installed); arm B had `seikika report` with evidence and the ratchet. Each worked on its own copy of OpenFGA and of Codex; every copy was then scored by `seikika report` without the six run-history rules. OpenFGA: A fixed 36 of 42 failures (86%), B 35 (83%). Codex: A 67 of 67 (100%), B 55 (82%). Tokens and tool calls: A 114k and 15, 127k and 24; B 120k and 11, 150k and 26. **R3's bar (Seikika at least 15 points ahead) is not met on this sample**; the checklist did as well or better. B introduced no new failure and added no ignores. A introduced one: moving `cla.yml`'s write permissions into its job exposed a write token on a risky trigger, which a ratchet would have flagged. A also reached Codex's 100% partly through a new `.github/zizmor.yml` that ignores 31 findings (low `self-repository` and informational `superfluous-actions`, with reasons). No arm deleted a workflow or job. Reading: most of these rules wrap zizmor and actionlint, which the checklist named, so the checklist arm got the same evidence by running the linters. Seikika's own facts were 3 of the 109 failures. Limits: two repositories, one run per arm, and the scorer is the tool arm B used |
| **Root causes** (D01M7ZZYZ1SXSTHDZQK8A1CZMMN, 2026-11-21) | On this repository, a probe doc that fails `names-sdlc-layer` now reports the whole chain: `maintainer-repo` failing → `maintainer-docs` fell silver → none → the new doc → its evidence → the record. Before, the cause showed only as `· changed … new (none)`. A planted ruff finding reports its evidence and `reproduce: ruff check … scripts/take-it-out.py`. `crates/seikika-cli/tests/ratchet.rs` tests both, through `--verdict` (`detail`, nested `causes`). On its first run the feature diagnosed its own design doc: the docs rule's evidence text contained a bare "SDLC", so any doc quoting it failed the rule. The evidence now quotes it |
| **Tool installation** (D01M800DHD0Z1RTPH7CM46GZS3B, 2026-11-21) | Read from sources: mise 2026.11.12 (`mise.lock`, aqua and github backends verifying checksums, attestations, Cosign, SLSA, minisign; `pipx:` aliases the pypi backend; mise-action's `sha256` input), aqua (2,392 registry packages; recipes for actionlint, zizmor and ruff with checksums or attestations), proto 0.64.0 (checksums), asdf (none in core), DotSlash. `seikika tools install portal --via uv` installed ruff 0.14.0 from the pin into a scratch tool directory; `tools config --for mise|aqua|pypi` printed correct configs for the three tools. **Not verified:** `--via mise`. The session's permission policy refused downloading and running mise. actionlint 1.7.12's published checksum for linux_amd64 matches `scripts/ci-tools.sh`. |
| **Finding tools** (D01M801A9QNVCSBBJATYV721TCS, 2026-11-21) | `seikika tools find` on this repository, and read-only on the PostHog, Codex and gh-aw forks. 7, 13, 7 and 8 tools found; 10, 15, 13 and 16 scripts. Release build: 0.12 s on PostHog, 1.06 s on gh-aw (25 MB of workflow YAML; debug build 12.7 s). Noise in the first runs: comments, Python scripts' code, and gh-aw's Markdown workflows. All three were cut, and the outputs compared identical before and after the `RegexSet` rewrite. golangci-lint 2.5.0's SARIF checked by hand: it needs `--show-stats=false`, or a summary follows the JSON on stdout, and `--issues-exit-code=0` to exit 0. The catalog's ruff command on PostHog's `posthog/api` gave valid SARIF 2.1.0 with 0 results, and left the fork unchanged. **Not checked:** eslint, hadolint, gitleaks, trivy, tflint and biome's SARIF commands. Their catalog entries say so. |
| **yamark 0.6.1 is not idempotent** (2026-11-21) | Found while formatting `crates/seikika-cli/src/tool-catalog.yaml`. A flow sequence too wide for one line, inside a mapping in a list item (`- name: x` then `configs: [a, b, …]`), becomes a block sequence indented four spaces on the first `yamark format`, and two on the second, with the defaults and no `yamark.toml`. `--check` after one pass fails. Workaround: run `yamark format` until `--check` passes. Not yet reported upstream. |
| **Box A/B preparation** (`experiments/box-ab`, 2026-11-22) | On the PostHog fork at `153f1b8d`. **semgrep 1.163.0 stalls on a closed network:** the startup version check waits about 190 s per run. It took 315 s for PostHog's 26 local rules where 129 s was the work, and one run sat 9 minutes despite `SEMGREP_ENABLE_VERSION_CHECK=0`. `--disable-version-check` removes it, but semgrep refuses the flag twice and prints its usage. The semgrep kit now passes it. **Truth at the pins:** two light local rules give 209 findings in 63 files, all suppressed (17 s); ruff 0.14.11 finds 0 and 0.15.0 finds 28 UP042 in 19 files; actionlint 1.7.12 finds 3 (no shellcheck); zizmor 1.32.0 offline over `.github/` finds 335 in 87 files; hogli's WF001 finds 0, run through a shim for its two imports. `check-idor-model-coverage.py` needs Django and PostHog's backend, so it was dropped from the plan. **Planted changes:** the dry run caught three that moved the wrong tool: a semgrep probe in a file the rule excludes, a template expression that also tripped actionlint, and a reusable-workflow call that zizmor's `self-repository` flags. All were fixed, and each of the nine now moves exactly its tool. The harness first read semgrep's usage message as zero findings; it now fails on any tool error. |
| **Box A/B run** (`experiments/box-ab`, 2026-11-22) | Twelve fresh general-purpose agents, six phases per arm, on the PostHog fork. **Result:** correctness equal and perfect in both arms; glue added 341 (A) vs 306 (B); tokens 610k vs 679k; tool calls 108 vs 134. The box fails the R6 bar on tokens. **Found while running:** orphaned `semgrep-core` processes from timed-out runs held the CPU and stalled later semgrep runs for 9 to 15 minutes, until the harness killed process groups. zizmor 1.32.0's own JSON names the path `verbatim_path`. Two includes of one tool concatenated `versionArgs`, making `seikika doctor` run `semgrep --version --version`. zizmor drops ignored findings from its SARIF output. The harness's scripted semgrep "fix" renamed `.objects` to `._default_manager`, which dodges the rule (arm A noticed). The arms' copies were deleted before their diffs were exported. |
| **Results-spec prior art** (2026-11-22) | Read from clones: SARIF 2.1.0's schema (`result.kind`: pass, fail, review, open, notApplicable, informational; `baselineState`: new, unchanged, updated, absent), reviewdog's rdjson proto, Code Climate's issue SPEC (last changed 2020), OpenSSF Scorecard (probe outcomes True, False, NotAvailable, Error, NotSupported; a conformance mode that writes Gemara Evaluation Logs), Gemara v0.17.0-dev (CUE; results Not Run, Passed, Failed, Needs Review, Not Applicable, Unknown; confidence levels; evidence with sources), in-toto attestation v1 (Statement, test-result and VSA predicates), Backstage Tech Insights (an in-process TypeScript API: `FactSchema`, `TechInsightFact`, json-rules-engine checks), and microsoft/apm (OpenAPM v0.1: numbered requirements, conformance classes, a generated conformance statement with an honesty contract). npm resolved `@backstage/create-app` 0.9.4 and the Tech Insights backend 3.1.0. **Not run:** `npx @backstage/create-app`, which the session's permission policy refused (it downloads and runs code), so the Backstage arm's feasibility is unmeasured. |
| **Meta-standards review** (D01M831P5QWJQ4A2FT85N5MXJQF, 2026-11-23) | `portal/results.json`: `meta-rule` 173 of 210 rules at gold. `seikika assess check portal`: 4 of 205 rules and 1 of 43 scorecards reviewed. Of 19 meta-gold rules and scorecards ever reviewed, 0 passed. A fresh agent reviewed a random sample (seed 20261123: 12 meta-gold rules, one per scorecard, and `meta-rule`, `meta-scorecard`, `review-crate` and `sdlc-stage`), adversarially: each `hard-to-game` pass needed a failed gaming attempt first. All 16 failed, 33 of 64 criteria (253k tokens, 96 tool calls, 1,208 s). Checked here in code or data: blank `guidance` passes (`model.rs`); `fixtureLevels` counts `none` and `skipped` (`meta.rs`); `nothing-missing` reads only `status`; one of three assessment reviews was self-review (`cursor-grok` on `crate-design/crate:seikika-expr`); `tested` pairs cards loosely, though no current rule is affected (a Python re-implementation of both pairings gives 171 of 193 tested either way). A candidate rule, "the fix names a place" (a regex for paths, backticks or commands), would fail 98 of 193 rules, many of them correctly pointing at "the evidence", so it was not added. Literature from search results and abstracts (labelled in the doc's Sources) |
| **Yamark 0.6.1 changes a flow mapping with an apostrophe** (2026-11-23) | In `{type: string, description: The benchmark's name.}`, which is valid YAML and was accepted by `seikika validate`, the first `yamark format` turned the value into `{type: "string, description: The benchmark's name.}"}`, a different document. A block mapping with the same text formats correctly (into a flow mapping with the description quoted). Until it is fixed upstream, quote any text with an apostrophe in a flow mapping, or write it as a block, and rerun `seikika validate` after formatting |
| **Connector A/B run** (`experiments/connector-ab`, 2026-11-23) | Three arms × four agent phases on Forge (mock Jira). **C3 held** (exact truth+shape and read on all arms). **C1 failed:** calls phases 1+3 Seikika 65, Ocean 63, Backstage **46**. **C2 failed:** reuse 15 / 15 / 16. Glue after phase 4: Ocean **342**, Backstage 483, Seikika 550. Phase 1 tax on Seikika (53 calls, edition2024, portal invent). Friction fixed: rust-toolchain in scaffold; FORGE.md components bare-array note. Deviations: Ocean shim, Backstage strip-types, no token metadata. Catalog `complete`. This v1 result stands. The reruns that followed are overfitted and within noise (D01M83RDWR52WVNER0MV5T84NSX) |
| **Connector learning-tax fixes** (D01M83FFM2K6XS4EAVHVP92TBDZ, after connector-ab C1/C2 fail) | `examples/connector-scaffold`: `cargo build`; `seikika connector test` 10/10 PASS; `seikika connector drive --kinds example-item --config '{"seed":"alpha"}'` prints one record NDJSON, exit 0. `skills-ref validate` on `author-connector` and `connector-drive`. `Source::version()` required; first-party connectors override with crate `CARGO_PKG_VERSION`. |
| **Connector A/B pre-registration** (`experiments/connector-ab`, D01M833YAH8MT4VY2W4K1PYAEHB, 2026-11-23) | Designed before any arm ran. Question: cloud/SaaS connector authoring across the package-author lifecycle in Seikika vs Port Ocean vs Backstage. SaaS under test is Forge, a local Jira Cloud-shaped mock (Bearer auth, paginated projects/issues, then components), with two tenants. Open-source pins: `port-labs/ocean@f9f3948e`, `backstage/backstage@feeadd4d`. Hypotheses C1–C3 and the bar are in the README. Catalog: `portal/benchmarks/connector-ab.yaml` (status designed). Forge smoke-tested: project list, search and components endpoints return fixture data under the tenant tokens |
| **DX Benchmarks: prior art** (D01M82X2K0DYWTCA23MQJ4CKR0Z, 2026-11-23) | Searched and read for [design/dx-benchmarks.md](./design/dx-benchmarks.md) §5. Anthropic's "Demystifying evals for AI agents" (2026-01-09) was read in full: grade outcomes, not paths; capability against regression evals; pass@k against pass^k; read transcripts; isolate trials; start with 20–50 tasks from real failures. From search results and abstracts: METR's RCT (16 developers, 246 tasks, 19% slower, believed 20% faster); ABC (NeurIPS 2025; flaws in 7 of 10 benchmarks); BetterBench (46 criteria; most don't report significance); OpenAI dropping SWE-bench Verified (2026-02-23; at least 59.4% flawed tests in an audited subset), then retracting Pro; Terminal-Bench 2.0 and Harbor (89 verified tasks); HAL and "AI Agents That Matter" (cost-controlled evaluation); Next.js Evals (AGENTS.md 100% against skills 79%, corroborated by the Next.js 16.2 post); Convex's leaderboard (guidelines worth about 20%, Convex's figure); Netlify's AX; DevEx (ACM Queue 2023). TechEmpower's rules were read only through forks and round posts (secondary). We found no developer platform publishing pre-registered agent A/Bs of its own lifecycle against alternatives; that is a search result, not proof of absence |
| **Security A/B: a home-built scorecard against OpenSSF Scorecard** (`experiments/security-ab`, 2026-11-22) | Fresh agents on OpenFGA (R1) and Codex (R2), with no network, against Scorecard 5.7.0 `--local`. Builds: A1 on R1, 161k tokens, 11 checks; A3 on R2, 163k tokens, 16 checks. A2 reused A1's on R2 for 162k tokens, as much as a build: it ran unchanged, but its secrets score (4.4) came from 20 Rust test fixtures, and it took 12 fixes (+161/−34 lines). In the areas both checked, Scorecard was wrong on 4 of 13 verdicts and the builds on none (one partly right). Each wrong verdict comes from a definition that stops at the presence of a tool or pattern: an agent prompt fed from issues, a Dependabot config whose entries update nothing, a write scope warned about but not deducted. The builds found 6 and 7 confirmed problems beyond Scorecard, among them a prompt injection, a nested workflow that never runs, and servers without `ReadHeaderTimeout`. They missed Fuzzing and unpinned `pip install`. Their areas converged (Jaccard 0.76), their scores didn't (up to 4.4 points apart per area). H1 and H5 fail; H2, H3 and H4 hold |
| **Scorecard's Vulnerabilities check fails open** (2026-11-22) | On CI, with network access, Vulnerabilities scored below 10: OSV listed 23 advisories against `Cargo.lock`, among them RUSTSEC-2026-0543, -0555 and -0459. The ratchet failed against a baseline made here. Here `api.osv.dev` is refused by the egress proxy, and Scorecard 5.7.0 scored 10 ("0 existing vulnerabilities detected"), exited 0 and printed nothing on stderr. That is an error read as zero findings, the failure the box A/B harness guards against. The score also moves whenever an advisory is published. Seikika for Seikika now runs the other ten `--local` checks (`--checks`), and the vulnerabilities themselves are open (openssf-template.md O5) |
| **OpenSSF Scorecard in the box** (D01M82E93XAPNE0WFXEPJZ59WG4, 2026-11-22) | Scorecard v5.7.0 from its release, SHA-256 `3b08ec0a…` matching `scorecard_checksums.txt`; `main` needs Go 1.27, and Go 1.24 is installed here. `--local .` on the working tree took 200 s and scored Binary-Artifacts 0, because it counted 3,462 untracked `__pycache__` and `node_modules` files. On an export of the tracked files it took 20 s and aggregated 7.2: ten 10s apart from License 9, Pinned-Dependencies 4, Security-Policy 4, Fuzzing 0 and Token-Permissions 0. `--format sarif` refuses without `ENABLE_SARIF`, and with it needs a policy file. `--format probe` gives 162 findings (94 False, 66 True). The runner's new `scorecard` fitting and `tracked` option, through `seikika connector records`, gave the same 11 checks in 25 s. |
| **The box: SARIF slot, take-it-out and the box's friction** (2026-11-21) | Built and checked on this repository and the A/B's fork copies. **SARIF slot:** `parse: sarif` reads results, the tool's own `…severity` property, inline `suppressions` and `artifacts`. Moving the `github-actions` kit's zizmor job from its JSON fitting to `--format sarif` left this repository's ratchet results identical. The `semgrep` kit through SARIF found 104 suppressed findings in 33 PostHog files, the same as its fitting. The 22-against-19 difference recorded earlier was two different trees (a synthetic commit had removed three matches); on one tree SARIF and JSON both give 22. **Take-it-out:** every lint record carries `command` and `via`. `scripts/take-it-out.py` reruns each command alone and counts findings independently: 15 records on this repository, 33 from the semgrep kit on PostHog, no mismatches. **Compact baselines:** Codex's file-size baseline went from 174 KB (5,186 lines) to 30 KB (1,163); a new clean file leaves `--ci` matching; the four gate cases still pass. **`--against HEAD~1`** on the rerun's PostHog copy named the two files the last commit regressed, in 18 s. `seikika campaign --portal`, `seikika connector records`, `seikika vendor`, and `-o standard` (this repository now commits `portal/STANDARD.md`, checked in CI) were each run here. Running gitleaks over this repository was refused by the session's permission policy, so a secrets scanner is not yet in the box |
| **Box and tools: take-it-out and slots** (`docs/design/seikika-and-tools.md`, 2026-11-21) | Three checks for the box's promises. (1) actionlint 1.7.12 reads `.github/actionlint.yaml` with `self-hosted-runner.labels` and `paths.<glob>.ignore`: a workflow with a custom runner label exits 0 with the config and fails without it, so the `github-actions` package's `-ignore` flags can move into the tool's own file. (2) `zizmor 1.32.0 --offline --format sarif` emits SARIF 2.1.0 (7 results on this repo's `ci.yml`). (3) semgrep 1.163.0 `--sarif`, without `--disable-nosem`, reports `nosemgrep` findings with `suppressions: [{kind: inSource}]` (22 results on PostHog's `posthog/management/commands`, against 19 in the JSON run with `--disable-nosem`; the difference is not yet explained). So a standard SARIF slot gets suppressions without the comment heuristic in `parse: semgrep` |
| **Standards lifecycle A/B, rerun B′ (R3)** (`experiments/standards-ab/rerun`, 2026-11-21) | Arm B's prompts and harness, unchanged apart from paths and a read list that left out `experiments/` and the research log (which hold the truth), on fresh copies at the same commits, with the Seikika built after D01M7Z2ZZ97VZQNTDT4QQHM3HQD. The first phase 1 launch hit an account usage limit and was discarded. **Exact in every phase** (28/28, 191/191, 37/37, 229/229, 15/15, 18 of 18 gate cases, 5 of 5 answers). Tokens, calls and time per phase: write 226k, 51, 568 s; change 103k, 23, 239 s; reuse 92k, 11, 98 s; read 89k, 11, 102 s. **Total 510k against the scripts' 445k: the bar is missed and R3 fails** (D01M7ZD07SE4ADHZP2QKA3XG67E). Both writers included a package and wrote 25 to 30 lines of manifest; the reuse phase changed 13 lines and reused the package unchanged. New friction includes a bug this round introduced: the campaign `percent` rounded 6,331 of 6,359 to 100 |
| **Standards packages and ratchet fixes (R3 rerun, D01M7Z2ZZ97VZQNTDT4QQHM3HQD)** (2026-11-21) | Checked by hand on the A/B's fork copies against the same ground truth (`experiments/standards-ab/harness`). `packages/file-size` on Codex (`codex-rs/**/*.rs`, tests excluded, limit 800): 191 of 191 files with exact line counts, in 1.9 s; all four scripted gate cases right; limit 700 with `--update --accept module-size`: 229 of 229, the campaign restarted. `packages/pattern-count` on PostHog at `153f1b8d` (S1's pattern and exemptions): 28 of 28 files and 80 of 80 matches, in 3.2 s. The A/B's Seikika arm took about 36 s per run, almost all of it one `git log` per file for `lastChange`; that is now one history walk, and packages turn it off. `packages/semgrep` with semgrep 1.163.0 (PostHog's CI pin) and `.semgrep/rules/no-direct-persons-db-orm.yaml`: 104 findings in 33 files, all suppressed and none active, matching PostHog's green semgrep job; 3 min 23 s, which is semgrep's own run time. semgrep's JSON has no flag for suppressed findings with `--disable-nosem`: without it the same directory gave 0 results, with it 19, so the parser marks a finding suppressed by the `nosemgrep` comment on its line or the line above. The S4S ratchet caught this change's own longer functions (`ratchet`, `Pipeline::score`) and a huge `main`; they were split before committing |
| **Standards lifecycle A/B (R3, round 2)** (`experiments/standards-ab`, 2026-11-21) | Fresh general-purpose agents on the same model, 40 tool calls per phase, no network. Arm A: bespoke scripts; arm B: Seikika. Standards from the forks' `AGENTS.md`: S1 PostHog's person-table ORM rule (a regex with exemptions), S2 Codex's 800-line Rust modules, S3 the same reused on OpenFGA's Go. Phases: write, a scripted gate (18 cases), change (add two models, exempt a file, 800 to 700 lines), reuse, read (five questions). Scored by an independent count (`harness/truth.py`). **Both arms exact in every phase and gate case. Seikika: 582k tokens, 125 calls, 2,455 s; bespoke: 445k, 57, 590 s**, and Seikika cost more in every phase. Reuse was copy-and-edit in both arms. Arm B's 18 friction items: no numeric ratchet, `jq` over internal JSON, no campaign JSON or freeze, no way to accept an intended change, no parameterised package, missing connector reference and starter, two bugs, 40 s PostHog runs. Both arms missed that PostHog already enforces S1 with semgrep (`--error`), with `nosemgrep` on 65 of 80 occurrences. The S3 truth was corrected from 11 to 15 files (it had copied Codex's `tests/` exclusion) before either arm was scored on it. Limits: one run per phase and arm; textual standards only |
| **Ratchet replay (R4)** (`experiments/out-of-box/replay.sh`, 2026-11-21) | Each fork's last first-parent commits, oldest first, through `seikika report --baseline` against the previous commit's results, as CI would have run them; the baseline is then rebuilt, since upstream merged every commit. OpenFGA 39 commits, Codex 39, gh-aw 39, PostHog 24: **141 commits, 133 pass, 3 regressed, 5 stale**. The regressions, checked against each commit's evidence: gh-aw `b5694a414` added `actions/github-script@v9` unpinned (zizmor high `unpinned-uses`, `pinned-to-sha`, `pinned-everywhere`), a real supply-chain regression; `f4404c3d5` made actionlint report `property "pre_activation" is not defined` in a generated workflow, probably a real reference to a job outside `needs`, not confirmed; `be710efe7` failed gold `zizmor-clean` on low `self-repository` notes only, noise. Stale (an improvement the baseline must record under `--ci`): OpenFGA `c0f5c1388` ("add concurrency-group to PR-related CI steps", 4 workflows) and 4 gh-aw commits, 3.5% of commits. Codex and PostHog: no flags in 63 commits. Results are in `experiments/out-of-box/replay-*.tsv` |
| Measured coupling of Ocean integrations to Port's API | 41 of 52 integrations never use `port_client`; 39 of 231 framework modules do |
| Full-pipeline recompute at 100k entities / 2M relations / 10k users / 100 CEL rules (merge, rules, cross-entity aggregates, closures, roll-ups, tuples, permission view), [`experiments/derived-state-scale`](../experiments/derived-state-scale) | Rust + cel-rust: 2.97 s on 4 threads (11.8 s on 1); ~98% of it is CEL. Postgres 16 materialised views: 2.61 s (+18.5 s to materialise ListObjects for all users). Identical outputs. Single-entity update 0.33–1.55 ms. Basis for [technology-critique.md](./technology-critique.md) §7.1 |
| Unmodified OpenFGA v1.22.1 (Postgres datastore) reading derived tuples through a read-only `tuple` view, same experiment (`openfga/run.sh`) | 2,000/2,000 checks agree with the SQL permission view; ListObjects 667 = 667; Check p50 2.4 ms, p95 3.6 ms over HTTP; an ownership change is visible after a 2.6 s refresh. Writes, `ReadChanges`, conditions not tested |
| Build cost of dbsp 0.384, wasmtime 50.0.3, tantivy 0.27, async-graphql 7.2.1 vs axum/sqlx/rmcp/cel, [`experiments/build-cost`](../experiments/build-cost) | **rustc 1.97.0 ICE compiling dbsp** at opt-level 2 (Feldera pins 1.99.0). On 1.99.0: clean dev build 496 s vs 96 s, release 363 s vs 64 s, 494 vs 167 crates, release binary 52.9 vs 10.1 MB; edit rebuilds 1.2–1.3 s vs 0.45–0.5 s |
| OpenFGA v1.22.1 as a Go c-archive (`-buildmode=c-archive`, Go 1.26.11), `experiments/build-cost/fga-carchive` | 45 s cold build, 2.0 s warm, 78 MB archive |
| **Consumer install vs other binary CLIs** (D90, 2026-11-23) | The install page, quickstart and README led with `git clone` of this repo plus `scripts/install-release.sh`. That script only downloads release archives. Sample, read from each project's README or install doc before scoring: cargo-dist v0.34.0 (release body: `curl …/cargo-dist-installer.sh \| sh`), uv, ruff, pixi, mise (curl of a hosted installer), cargo-binstall (curl of a raw script, then brew), ripgrep, fd, bat, just, gh, helm, shellcheck, actionlint, trivy, cosign, zizmor (package manager and/or release archives; cosign's `git clone` is under Developer Installation; actionlint's download script is a later section and does not clone). None of the user-install sections lead with a clone. v0.1.1 already publishes `seikika-cli-installer.sh`, `seikika-connector-workspace-installer.sh`, `seikika-connector-runner-installer.sh` and the PowerShell twins; the release notes print the curl lines. Unauthenticated `HEAD` of the shell installer is 302. Ran all three with `CARGO_DIST_FORCE_INSTALL_DIR` and `INSTALLER_NO_MODIFY_PATH=1`: each checked its SHA-256, installed `seikika`, `seikika-connector-workspace` and `seikika-connector-runner`, `seikika --version` printed `0.1.1`, and `seikika doctor` on the starter is `ok` with both binaries on `PATH` and `MISSING` with only `seikika`. crates.io sparse index `to/ol/seikika-cli` is 404, so cargo-binstall is not a working channel yet. Homebrew, npm and aqua stay deferred. PowerShell installers were not executed here. |
| **Gate repair A/B (R4)** (`experiments/gate-repair-ab`, protocol 2, 2026-11-23) | Fresh local subagents repaired a planted OpenFGA pull request (loganvolkers/openfga@7d89a566) that failed the gate. Arm A was Seikika's `report --baseline`, arm B reviewdog 0.21.0 `-filter-mode=added`, over the same zizmor 1.32.0 and actionlint 1.7.12. All runs were correct, with byte-identical diffs. **Round 1** (3 runs per arm): Seikika lost, with median calls 7 vs 4 and read 29,767 vs 11,160 characters. Its first gate run was about 15.5k characters of report before a verdict on stderr, with old and new evidence mixed. **Change:** D01M841J2SN4V3AVZZ5D91YAR51. **Round 2:** inconclusive, because reviewdog's read doubled with nothing changed. **Round 3** (previous Seikika, changed Seikika and reviewdog, 5 runs each, run together): median gate read fell from 18,751 to 3,876 characters, with *W* 3,189. Calls 7 → 5 and read 28,614 → 24,517 were inconclusive. **Change:** D01M84CCDH1ZWF9726SVDDM1JDX (one line per new finding, SHA hints), plus a reviewdog pass line (P4). **Round 4** (the same three arms, 5 runs each; 42 runs in all, all correct): Seikika did not beat reviewdog. Median calls were 7 vs 3 (*W* 1, fails), read 10,297 vs 10,374 and gate read 2,527 vs 3,337 (both inconclusive). Gate read fell from 3,952 for the previous Seikika. **Change:** D01M84EPMMR9740K4N25G7A6FAY (the gate quotes the lines its new findings name; the SHA hint carries the pin's version comment), plus source quoting in reviewdog's gate (P4) and imputing missing `read_file` results (every arm). **Round 5** (the same three arms, 5 runs each; 57 runs in all, all correct): Seikika did not beat reviewdog and no longer lost to it. Median calls were 3 vs 4, read 10,859 vs 13,960 and gate read 3,102 vs 5,918, each inside *W*. Round 4's unchanged Seikika tied reviewdog too, and every run in every arm printed the workflows before editing. Every round independently adjudicated. **Found while running:** the runtime's transcript keeps a command's stdout only. Results are missing from it for five `read_file` calls in rounds 3 and 4, two in round 5, and one terminal command in round 5, so the read measure is undercounted where they are not imputed. |
| **Pin repair A/B (R4)** (`experiments/pin-repair-ab`, protocol 2, 2026-11-23) | Fresh local subagents repaired a planted OpenFGA pull request (loganvolkers/openfga@7d89a566) adding a weekly workflow with seven actions as tags at ten sites, each pinned by SHA elsewhere in the fork. Arm A was Seikika's `report --baseline`, whose hints name each existing pin; arm B reviewdog 0.21.0 `-filter-mode=added`, over the same zizmor 1.32.0 and actionlint 1.7.12. Five runs per arm per round, all 20 correct; no run picked a wrong pin. **Found while building it:** the hint for `actions/cache@v5` named `actions/cache/restore`; fixed before any run (D01M84X4JDHXS98K89KN4AB0RCD). zizmor 1.32.0's `--fix=all` leaves unpinned `uses:` alone offline. **Round 1:** no win; calls 3 vs 4, read 6,054 vs 11,605, gate read 5,794 vs 7,850, all inside *W*. The runtime recorded no result for three of arm B's terminal commands. **Round 2**, registered with a measure that replays a run's commands to rebuild dropped results (validated: every recorded result it reached matched, 9 of 9): Seikika beat reviewdog on read, median 5,794 vs 18,300 with *W* 11,433; calls 2 vs 5 and gate read 5,794 vs 8,299 inconclusive. The win is narrow: read held by 1,073 characters over *W*, would have been inconclusive without the replay, and no hypothesis holds without reviewdog-3. All seven dropped results over both rounds were arm B's, each from a command that exited non-zero. Independently adjudicated (`ADJUDICATION.md`). |
| **Seikika vs Backstage, beyond DX** (`experiments/backstage-compare`, deterministic, 2026-11-23) | Scripts, no agent, on one 4-vCPU VM and one Postgres 16: Seikika's release build with OpenFGA 1.22.1 authorizing every read (each decision once per snapshot, then cached), against `@backstage/create-app` 0.9.4 (Backstage 1.57) built as its Dockerfile does and run with its production config and `allow-all` policy. Generated catalogs of 1k and 10k components, oha 1.10.0 at 16 connections for 10 s per read, 5 runs per arm per size, arms alternating. **Round 3** (Seikika `581be50`, harness `e66526c`): at 10k, get 56.5k vs 4.2k req/s, owner-filtered list 3,790 vs 474 req/s (p95 6.6 vs 59 ms), ready 0.9 vs 3.3 s, catalog readable 2.2 vs 26.6 s, RSS idle 89 vs 452 MB, loaded 166 vs 806 MB, recovery after `kill -9` 1.1 vs 2.3 s. Install 121 vs 710 MB; 605 vs 2,791 third-party packages; osv-scanner 2.2.4: 5 known (0 high) vs 34 (16 high). Probes: both refuse anonymous, forged and anonymous-MCP reads; neither read client can delete. **Found while running:** Backstage's list filter `spec.owner=group:default/g3` matched nothing (the stored value is `group:g3`), so rounds 1 and 2 measured empty lists; round 3 adds a gate that pages every owner on both arms and compares a digest of owner/component pairs before timing. Backstage refuses to delegate a token whose `accessRestrictions` name permissions to the plugins its MCP server calls (`Access to target plugin 'catalog' is restricted and cannot be delegated`); a plugin-scoped token is delegated but can delete (204), so an MCP-capable token cannot be read-only. OpenFGA reads `config.yaml` from its working directory for `migrate` and `run`, and its `OPENFGA_*` environment overrides the file. osv-scanner does not follow a symlinked binary. Verdict by the comparative scorecards: ahead on seven of eight factors, behind on capabilities. Independently adjudicated (`ADJUDICATION.md`): the round 3 adjudicator read the datastore password and the OpenFGA key from OpenFGA's memory as a same-user process on this VM, which has no Yama, so credential isolation is scored a fail (security 2 ahead, 6 at parity). After round 3, a canary in-image connector under `seikika serve` (debug build, reference portal, OpenFGA 1.22.1, this VM: Landlock in `/sys/kernel/security/lsm`, no Yama) opened OpenFGA's `/proc/<pid>/mem` and `environ` before the Landlock change and was denied both after it; the server's were denied both times (non-dumpable). Not run on the image (no Docker on the VM), so not scored |
| **Graphify A/B** (`experiments/graphify-ab`, protocol 2, 2026-11-23) | graphifyy 0.9.118 installed with `uv tool`; its source read at `Graphify-Labs/graphify` `013a646`. Graphs built over Seikika `a8f7e03` (10,927 nodes, 16,057 edges, 954 communities; 17 document subagents, 413 calls, 4.27M characters read) and loganvolkers/openfga `7d89a566` (6,429 nodes, 30,811 edges, 214 communities; 3 subagents). `graphify install --platform cursor` writes an always-applied rule making a `graphify` query mandatory before Read, Grep, Glob or Bash; tree-sitter's SQL grammar is not installed. A dry run found `graphify` missing from subagent shells' `PATH` (fixed by a `/usr/local/bin` symlink in both arms). Round 1: 20 fresh local subagents, every prompt checked byte-for-byte against `prompts/rendered/r1/`, none read outside its workspace, all answered. Two fresh agents graded blind; gold sha256s matched the pre-registration. K1–K6 inconclusive, K7 holds: coverage saturated (0.955 on OpenFGA and 1.000 on Seikika in every run). Outcome: not adopted (D01M84ZW6K2V9CV2SD644DE5M0S). Write-up: [ADJUDICATION.md](../experiments/graphify-ab/ADJUDICATION.md) |
| **Graphify vs Seikika vs nothing on a monorepo** (`experiments/graphify-monorepo-ab`, protocol 2, 2026-11-23) | Codex via the fork `loganvolkers/codex` at `859dbe27` (120 crates, 948,570 lines), exported with `git archive`. Graphify 0.9.118 code-only build with its Cargo pass, no LLM: 59 s, 63,888 nodes, 181,569 edges (597 `depends_on`). Seikika repo portal over the Cargo workspace, served per run from the debug build at `9bac4f3`. Two dry runs saturated the score (arm A 0.994 after one hardening), so it became a guard before round 1 (L21); the second dry run found a Q3 gold item the gold had missed (19 to 20). Round 1: 15 fresh local subagents, all answered, none read outside its workspace (an adjudicator transcript scan for relative escapes found none). One fresh agent graded blind; the gold sha256 matched. M1–M9, M12 and M13 inconclusive, M10 and M11 hold; D01M84ZW6K2V9CV2SD644DE5M0S stands. Re-checked by hand: `graphify query "which crates depend on codex-tools"` returns no package node, while `graphify explain codex-tools --all` lists the 7 direct dependents; `explain read_thread` is ambiguous across 6 nodes; `path handle_output_item_done spawn_pty_process` finds no directed path. Fix: `seikika graph --relation dependsOn --direction in --depth 3` returns all 29 dependents of `codex-tools` in one call on a frozen arm C workspace; three CLI unit tests; `skills-ref validate` on `graph`. Write-up: [ADJUDICATION.md](../experiments/graphify-monorepo-ab/ADJUDICATION.md) |
| **Graphify red team** (`docs/graphify-red-team.md`, 2026-11-24) | A fresh background subagent with none of the designer's context, given only artifact paths and told to steelman Graphify, reviewed both Graphify benchmarks, the survey and the decision. Re-checked by the designer: exact two-sided Mann-Whitney by full permutation over both `r1.tsv` files (Seikika calls and read p = 0.0079 each; OpenFGA wall time 0.016; Codex p ≥ 0.22); a 20,000-trial simulation of the *W* rule at five runs per arm (detects 0.4%, 4%, 23%, 58% at 0, 1, 2, 3 SD; the rank test 3.5%, 20.5%, 68%, 95%); `graphifyCommands` across 35 Graphify runs (`affected` 0); 973 Markdown changes in 141 of the 200 commits before `a8f7e03`; the same post-hoc test across the four protocol-2 benchmarks (10 of 39 comparisons separate, in both directions). DX's newsletter confirms CAFE(S) "provides a definition of context quality, not a measurement system"; ACM Queue returned HTTP 403 to scripted access. The six independent studies' pages returned HTTP 200; their figures are the red team's reading. Triaged in `docs/graphify-red-team-response.md`; D01M85G2YXV2VRTZWQJ33MHXCKN, D01M85G2ZXXPQRXWKQF7TWV2RTP, L23, Q21 |
| **Self-service coordination review** (D01M86BY3YQX3SA1W99QXF1QA1H, [self-service-review.md](./self-service-review.md), 2026-11-24) | An agent that designed and built none of it reviewed `cursor/federated-actions-f7e8` at `117c608`, adversarially, with malicious child manifests, a GitHub API double and concurrent REST calls. It reproduced two critical findings: a child chose the API and token the parent dispatched with, and a `local` child ran in the server's process with its environment. It reported 9 high, 10 medium and 3 low findings, including an approval race (2 approvals, 2 executions) and a lost cancel. After the fixes, the reviewer's race script, rerun against the served example org, gave 0 of 8 double executions and 0 of 8 lost cancels. The same races now run in `scripts/m5-acceptance.sh` step 7 (4 each). Adding them found that two previews in one second shared a confirm token, so a server refused the second as `token-used`; each token now carries a nonce. Two mutations (accepting a child's `api`, dropping `env_clear`) each fail a new unit test. `scripts/m5-acceptance.sh` passes all seven steps with no network or Postgres; it is now in CI | Q12 (a separate Unix user for executors) is still open. Deferred findings are listed with reasons in the review |
| **actions-ab round 0 and its friction fixes** (`experiments/actions-ab`, 2026-11-24) | One fresh subagent ran the Seikika arm's dry run at `cf61bb0` on three pinned forks (dependabot-proxy, graphify, valtio, with local bare origins). C1 passed: `DEPRECATED.md` was on all three origins' `main`. It wrote 824 lines to maintain after striking 780 lines of run records, 425 of them a CLI over the REST API; 106 tool calls; 886 s (`results/r0/`). The four gaps behind those lines were closed and tested before round 1: a `change` with `land: push` (unit tests against a bare origin, one with a `pre-receive` hook that refuses and one with a `post-receive` hook that resets `main`, both ending `failed`); a change verified by its base without a postcondition; `seikika run --url` with `--approve`, `--runs` and `--wait`; served runs written through and reloaded (a unit test restarts a store and fails only runs whose executor it cut off). `scripts/m5-acceptance.sh` step 8 runs them end to end: a `land: push` change in a repo portal waits (exit 3) and pushes nothing; through the served org, bob's `--approve` lands `SECURITY.md` on gamma's origin `main`, the child verifies it `by: base`, and the run is listed again after the server is killed and restarted. `skills-ref validate` (agentskills) passes on the `run` and `serve` skills |
| **Federation by git URL, from round 1's friction** (`examples/federated-actions`, 2026-11-24) | Round 1's first Seikika run spent about 30 of its 53 tool calls on glue: a workspace connector and `Portal` kind, a script to keep each child's checkout current, a generated signing key, the auth mode. D01M86J769VGE6K5FJJQ76EP4AA made each a default. `seikika validate` passes on `examples/federated-actions/git-org` and `minimal-repo/.seikika`. `scripts/m5-acceptance.sh` step 9 runs them end to end over local bare repositories: 16 actions from four children listed by git URL with no connector, kind or key declared; a request to a child that hasn't pinned the kept key exits 2 with the line to pin; after the pin is pushed, `add-code-of-conduct` previews its diff, waits for bob (exit 3; ann and carol exit 2), lands `CODE_OF_CONDUCT.md` with `Seikika-Run` and `Requested-By` trailers, and `--verify` names bob; a `pre-receive` hook that refuses fails the next run (exit 1) with the hook's message. The kept key file is mode 600. `skills-ref validate` (agentskills) passes on the `run`, `serve` and `seikika-authoring` skills |
| **actions-ab round 1, adjudicated** (`experiments/actions-ab/results/r1`, 2026-11-24) | Twelve fresh subagents, three per arm, at `0ada74c`; four fresh adjudicators ran every handoff's probes as written (`prompts/adjudicator.md`). All twelve runs held C1 and P1–P10. Medians, after the adjudicators struck runtime data: lines to maintain Seikika 350 (304–745), GitHub Actions 855, Backstage 1749, vanilla 603; tool calls 53 (51–91), 34, 56, 16. `harness/tally.py`: H2 holds against GitHub Actions and Backstage; against vanilla H2 (W 441) and H3 (W 40) are inconclusive, so the bar fails. The Seikika adjudicator found the landed-change fetch ignored its error, so a failed fetch read back the run's own push; a unit test now renames the origin after a landed push and `landed` fails with `cannot fetch`. `seikika run` reads `SEIKIKA_URL` and `SEIKIKA_AS` after seikika-3 wrapped both in a script. `scripts/m5-acceptance.sh` passes. Write-up: [README.md](../experiments/actions-ab/results/r1/README.md) |
| **Action cases in `seikika test`, from round 3's friction** (`examples/federated-actions/minimal-repo`, 2026-11-24) | `seikika test .seikika` in a fresh clone of the minimal repo ran its four cases in 0.4 s and passed: bob's approval landed `CODE_OF_CONDUCT.md` with the exact content; an invalid contact ended `invalid`; ann's and carol's approvals were refused and the run stayed `awaiting_approval`; a `rejectPush` hook failed the run with its message. The real origin's `main` was the same commit before and after, and no scratch directory was left in `/tmp`. Editing each expectation (the content, the state, the refused list, the error text) failed that case with the difference. `scripts/m5-acceptance.sh` step 9 runs the same cases and checks the origin is unchanged. A change whose base already has its content now succeeds without a commit; a unit test checks that a base that moved or cannot be fetched fails it. `skills-ref validate` (agentskills) passes on the `test` and `run` skills |
| **Test `defaults` and the cut-value hint, from round 4's friction** (`examples/federated-actions/minimal-repo`, 2026-11-24) | The minimal repo's test file, rewritten with `defaults:` so each case states only what it varies, passed 4/4 in a fresh git copy. Adding `reason: Replaced by x, which is better.` to the default `inputs` (unquoted, inside `{…}`) failed the three cases that inherit it, each with `"which is better." looks like the rest of a value cut at a comma: quote values that contain commas inside {…}` beside `reason is not an input`. A unit test covers merge, replacement, `null` removal and a misspelt key in `defaults`. `agentskills validate` passes on the `test` and `add-action` skills |
| **Standard action files, from round 5's friction** (`examples/federated-actions/minimal-repo`, 2026-11-24) | The minimal repo now keeps its action, `federation` and `tests` in an included `actions/add-code-of-conduct.yaml`, and a new case checks a precondition over `entity.name` with `contact: '{portal}@acme.dev'`: 5/5 pass in a fresh git copy; with the precondition removed that case fails (`state is succeeded, not blocked`). `scripts/m5-acceptance.sh` first failed at step 9 (`portal minimal-repo declares no federation.runner`): the workspace connector read a child's `federation` from its own file only. Read from the merged manifest, the script passes, the key pinned in the included file. The `add-action` skill's four YAML blocks, written out as files over an empty bare origin, validated, passed 5/5, were served, requested (exit 3), approved by bob (`succeeded`), verified and landed `CODE_OF_CONDUCT.md` on `main`. `agentskills validate` passes on `add-action` and `test` |
| **`seikika test` on the working tree, and the `add-action` skill** (`plugins/seikika-operator/skills/add-action`, 2026-11-24) | The minimal repo's four action cases passed in a repository with no commit yet and an untracked file; afterwards it still had no commit and `git status` was unchanged (unit test `the_scratch_base_is_the_working_tree_even_before_the_first_commit`). The skill's two manifests, extracted from its fenced blocks into two fresh repositories and an org portal listing them by path: `validate` 0 errors; `serve --detach` printed the key, pinned with one `sed`; `seikika run --as ann` listed both children's actions; a request on `portal:beta` exited 3, bob's `--approve --wait` exited 0 `succeeded` (verified by the child portal), and beta's main had `CODE_OF_CONDUCT.md` with the `Seikika-Run`, `Requested-By` and `Approved-By` trailers. `agentskills validate` passed for `add-action`, `test` and `run`; the skill ratchet scored `add-action` silver; M5 acceptance passed |
| **actions-ab round 8, held-out task, adjudicated** (`experiments/actions-ab/results/r8`, 2026-11-24) | Twelve fresh subagents, three per arm, at `8519cd5` on `add-notice`, which no Seikika doc covers, with an org-level release group (R9). Each run got exactly its committed prompt and read no other workspace (`<run>.prompt.json`, `<run>.isolation.json`). Four fresh adjudicators ran C1 and P1–P11 from each handoff: all twelve fully pass, with no fixes. Medians after strikes: lines Seikika 241 (186–242), GitHub Actions 1330, Backstage 1882, vanilla 952; calls 36 (23–42), 52, 81, 20. `harness/tally.py`: H2 holds against every rival, H3 holds against Backstage and is inconclusive against the other two, so the bar passes. An independent fit audit ([FIT-AUDIT-r8.md](../experiments/actions-ab/results/FIT-AUDIT-r8.md)) found P4 and P5 hold with corrections: R9 was anticipated, so Seikika's P9 and calls are labelled. Its corrections are made (`38e9549`, D01M87579Y5AZWR1Z29S802VP2K). Write-up: [README.md](../experiments/actions-ab/results/r8/README.md) |
| **Forges on a real GitLab** ([forges.md](./design/forges.md) §6, D01M87AXG095Q0Z0DGGTKYYAM7Y, 2026-11-24) | GitLab CE 19.6.1 (`gitlab/gitlab-ce:19.6.1-ce.0`) and GitLab Runner (shell executor) in Docker from `scripts/gitlab/harness.sh`; `scripts/gitlab-acceptance.sh` steps 0–8 passed in 52–54 s warm on a 4-vCPU VM: repo portals read by URL from GitLab projects, merge requests opened, merged and observed (including squash merges), a `ci` child run in its own pipeline through the shipped `.gitlab-ci.yml` with its `spec:inputs` and the run record as an artifact, hostile inputs and protected `main` refused, a plain-git child beside them, and approvals by a GitLab group read by `seikika-connector-gitlab`, which passed the conformance kit against the real API; removing a member in GitLab removed their approval at the next run. Real runs found eight defects a test double had not; each is fixed and covered by a step (forges.md §6). GitHub Enterprise Server is covered by unit tests of the forge seams only |
| **actions-gitlab round 1, adjudicated** (`experiments/actions-gitlab/results/r1`, 2026-11-24) | Six fresh subagents, three per arm (Seikika vs GitLab CE 19.6.1 with its runner), at `8c8ea2c` on `set-codeowners` across three imported projects and an org project in a GitLab-only group, prompts committed before launch. Each run got exactly its committed prompt and touched no other group or workspace (`<run>.prompt.json`, `<run>.isolation.json`). Two fresh adjudicators, each with runs from both arms, ran C1 and P1–P11 from each handoff against the live GitLab: all six fully pass, with no fixes, no strikes and no Premium credit. Medians: lines Seikika 247 (154–271) vs GitLab 1,076 (900–1,542), *W* 642; calls 38 (35–54) vs 78 (76–82), *W* 19; GitLab settings changed 1–3 vs 14–19. `harness/tally.py`: H1, H2 and H3 hold, so the bar passes. Labelled: Seikika's `forges[].identity` was built from this task's dry run. A Seikika run found that a loopback `seikika serve` trusted the header on an `identity: true` portal; fixed after the round (`52982d1`). Write-up: [README.md](../experiments/actions-gitlab/results/r1/README.md) |
| **CI hosts apart from forges** ([forges.md](./design/forges.md) §4.7, D01M87T16JRH53YV6VVWM8PH169, 2026-11-24) | The hybrid org's GHES forge names `ci: buildkite`, an `http` CI host: `seikika validate examples/federated-actions/hybrid-org` reports 0 errors, and a unit test resolves its GHES children to the Buildkite bridge and its GitHub.com and GitLab children to their forges' own CI. A federation test sends a child's CI through a fake `http` host speaking the executor protocol (`run`, `status`, `cancel`) and reads the run record from its result. Seven manifest cases cover an undeclared host, a duplicate or `none` name, a bad project template, a host of the wrong type and `ci` beside `forge`; `scripts/validate-parity.py` reports 42 checks, 0 mismatches. `scripts/m5-acceptance.sh` and `scripts/gitlab-acceptance.sh` (GitLab CE 19.6.1) pass unchanged, so forges without `ci` still build in their own CI |
| **The report split into modules, proved equivalent** (`report-ui/src`, D01M87PSM9YQGGW3YQ5X4XCJP63, 2026-11-24) | The 5,632-line `seikika-report.js` became 26 ES modules bundled by esbuild 0.28.2 into the same embedded file (0.1 s). Equivalence was checked, not assumed: a Playwright script rendered every route of the S4S report with the old and the new file spliced into `index.html` and compared the shadow DOM, and found them identical; a deliberate change to one view's output made it report a difference, so the check can fail. `npm run check` fails CI when the committed bundle differs from `src/`. |
| **Stories and probes over three portals** (`report-ui`, 2026-11-24) | Storybook 10.6.8 builds 53 stories over five fixtures (Seikika for Seikika, OpenFGA, OpenFGA without comparison records, the repo starter, the starter with no data) in 1.5 s. `npm run probe` renders each at 1280×800 and 390×844 in light and dark (212 checks, 33 s on 4 workers) with axe-core 4.14.1. Its first run failed 46 of 212: `label-content-name-mismatch` (WCAG 2.5.3, 36 checks on all three portals, which loop 2's 36 blind audits and axe 4.10 had not flagged), `role-img-alt` on an empty bar (8, only in the no-data state) and sideways scroll on the OpenFGA campaign page (85 px) and the starter's scorecard page (29 px), seen on neither in S4S. After the fixes: 212 of 212 pass. A later run under heavy load timed out rendering one story in three views although it renders in under 250 ms alone, so the probe now retries a render timeout once and reports it. |
| **Design-audit capture from Storybook** (`capture.cjs --storybook`, 2026-11-24) | Capturing 22 stories from a served Storybook build wrote 110 screenshots and `metrics.json` in 88 s on a loaded machine, with no route list to maintain. |
| **github-actions 0.3.0 on a second portal** (2026-11-24) | On the OpenFGA portal the package's scorecards were named `maintainer-ci-security` and so on, S4S's naming. 0.3.0 takes `prefix` (default empty) and `owner`; S4S passes `prefix: maintainer-`, so its scorecard names and ratchet baseline are unchanged (`seikika test portal` 132/132, the package's tests 11/11 under the new default names). |
| **The workspace walk skips what git ignores** (`seikika-connect::files::walk`, 2026-11-24) | With the OpenFGA clone in the git-ignored `examples/openfga-portal/checkout/`, a local `seikika report portal` scored OpenFGA's `.github/instructions/*.md` and `CLAUDE.md` as Seikika's agent docs and the repository level fell to none, while CI's fresh clone stayed at bronze. The walk now lists `git ls-files --cached --others --exclude-standard` and falls back to the disk outside a work tree; regenerated, the S4S fixture lost the four clone agent docs and five clone examples, and the repository level read bronze as in CI. Unit test `walk_skips_what_git_ignores` covers both paths |
| **OpenFGA v1.23.0 vs SpiceDB v1.57.1** (`experiments/openfga-spicedb-compare`, 2026-11-24) | Five alternating timed rounds per product on one VM (memory datastore, gRPC, 16 workers, a 33,200-relationship corpus; 1,774 s in all, each run gated on load average below 1.0). Both servers gave the same decisions and lists in every round, and both matched an independent Python evaluation of the model. Medians: check p95 20.07 ms vs 2.05 ms, 1,473 vs 15,662 checks/s, list p95 3.24 vs 9.07 ms, loaded RSS 101.5 vs 306.4 MB. govulncheck found 0 called vulnerabilities in OpenFGA and 7 in SpiceDB; `slsa-verifier` passes on OpenFGA's `openfga.intoto.jsonl` while `gh attestation verify` returns 404 for both. Pre-registered tally: OpenFGA ahead on footprint, supply chain, modelling and ecosystem, at parity on operability, behind on performance. The report's rule (behind on a factor if behind on any rule) gives ahead on 2 factors, behind on 4; all 30 per-rule standings match the harness's. The records loaded with no `compare.missing`; `seikika validate` does not run that check, `seikika report` does. The portal had said "23k relationships"; the corpus is 33,200 and the text now says 33k. |
| **Pinned tools for the design-review stage** (2026-11-24) | An independent assessment of `maintainer/design-review` failed `reuses-artifacts` twice: first because capture installed unpinned Playwright and axe-core, then because `report-ui/scripts/fixtures.sh` needed scorecard and staticcheck installed by hand (`seikika tools install portal --dry-run` printed `SKIP scorecard 5.7.0`; staticcheck's only declared route compiles it with Go). Capture now runs on `report-ui`'s lockfile (`NODE_PATH=report-ui/node_modules`); `scripts/ci-tools.sh` installs staticcheck 2026.2.2 from its release tarball (SHA-256 `14c081e0…`, `staticcheck -version` prints `2026.2.2 (0.8.2)`), and `fixtures.sh` installs actionlint, scorecard and staticcheck from there and zizmor and ruff with `seikika tools install portal` before `seikika doctor`. The same assessment measured `check` 0.2 s, `build-storybook` 1.6 s and the probe 33.9 s (212 of 212). |
| **The report in TypeScript, bundled by Vite** (`report-ui`, D01M880QMWD7Z7FTGKJT99AHWBX, 2026-11-25) | The 26 modules and the stories became TypeScript 7.0.2 under `strict`, with `ReportData` (`src/types.ts`) as the type of the JSON `seikika report` writes, and Vite 8.3.5 (the version `ui/` pins) replaced esbuild as the bundler, in library mode with IIFE output. The first `tsc` run reported about 250 errors with `noImplicitAny` off; besides missing types and nullable DOM lookups they included two calls through `oninput()` that only worked because the handler ignored its event, now `dispatchEvent(new Event("input"))`. With `noImplicitAny` on, 552 remain (389 unannotated parameters), so it stays off for now. Equivalence: the shadow DOM of all 53 stories was snapshotted under the esbuild bundle and the Vite bundle and was identical, except a "days left" count that crossed midnight between the runs; the probe passed 212 of 212; filters, folds and jump links were clicked in a page built with the old bundle and one with the new, with identical DOM afterwards. Vite rewrites string quoting, so one Rust test that matched `<slot name="header">` in the bundle now accepts either quoting. Measured: `tsc` 0.25 s, the bundle check 0.2 s, `npm run check` 0.5 s (0.15 s before), `build-storybook` 1.3 s. The bundle is 287 KB (esbuild's was 310 KB). |
| **Cargo.lock advisories against a pinned RustSec snapshot** (D01M885GT32STM506V32XKPP37G, 2026-11-25) | osv-scanner 2.7.1 (release binary, SHA-256 `fb7dab19a8bd9bbe5c3189f09d4b7ee1820c9553a23bac202648a56efd2f6ee8`) with `--offline`, reading `rustsec/advisory-db`'s `osv` branch at `944cab374a9b34d9607c8b64b5185a1e481125cb` zipped as `osv-scalibr/crates.io/all.zip` under `OSV_SCANNER_LOCAL_DB_CACHE_DIRECTORY`. It found RUSTSEC-2026-0543 (chrono) and RUSTSEC-2026-0555 (chrono-tz) in `Cargo.lock`, the same two that osv.dev's live crates.io export found. Both come only through cel 0.16's default `chrono` feature. With `osv-scanner.toml` ignoring both, the SARIF has no results. cargo-audit 0.23.0, against advisory-db `main` at `10db6998`, found no vulnerabilities and the same two `unmaintained` warnings. The scanner reads the offline database from `osv-scalibr/<ecosystem>/all.zip`, not `osv-scanner/` |

## How to re-run the verifications

```bash
# Agent Plugins schemas (clone the spec repo to a scratch dir first)
python3 -c "import json,jsonschema; jsonschema.validate(json.load(open('plugins/seikika-operator/plugin.json')), json.load(open('<spec>/schemas/1.0.0/plugin.schema.json')))"
# Skills
skills-ref validate plugins/seikika-operator/skills/<skill>
# OpenFGA example: put the model from authorization.md §4.2 in authz/core.fga, an fga.mod beside it,
# and the §4.6 test file in authz/scorecards.fga.yaml, then:
fga model test --tests authz/scorecards.fga.yaml
```

## README review (2026-11-26)

The [README gap analysis](audits/readmes-2026-11-26.md) records seven primary sources and the inventory. With the Rust 1.97 toolchain on Linux, `cargo test --workspace --locked --offline` passed. Each of the 17 `cargo package --list --locked --offline --allow-dirty -p <crate>` runs included `README.md`.

The 0.2.0 source CLI reported its version, validated the reference portal, and passed its 20 fixture expectations and OpenFGA tests. Both documented Git package pins installed and wrote a lock in disposable checkouts. Their manifests validated, their reports contained the expected scorecards, and the package suites passed all six expectations. The Astro and Storybook build and the hosted UI type check passed under Node 24 and pnpm 11.25.0.

The repository quickstart recorded a baseline, exited 1 after moving its linked file, and exited 0 after restoring it. The full-recompute smoke check (`cargo run --release -- 100 2`) evaluated 200 expressions per run and printed the group-closure summary. The Seikika standards ratchet matched the regenerated baseline with the same connector skips as CI.

## Connector directory review (2026-11-26)

- Reviewed the operator path from directory to GitHub setup in Airbyte, Fivetran, Port, Backstage, and Grafana. Scored discovery, availability, setup, data coverage, and verification against the same rubric. [Connector directory research](audits/connector-directory.md)
- Built the Seikika 0.2 CLI and all six first-party connector binaries with `cargo build --locked` and the corresponding `-p seikika-cli` and `-p seikika-connector-<name>` selections. Ran the manifest snippets and shell steps from the new guides in disposable directories with a minimal manifest. Workspace, Git files, and Runner returned the sample records as written. GitHub returned repository and code owners records against the reference portal's mock GitHub API. GitLab returned a group with its member and a project against a local GitLab API double. The GitHub and GitLab checks used test tokens.
- Ran `scripts/m4-acceptance.sh` with Postgres 16, OpenFGA, and Chromium. GitHub and Git files passed 13 and 10 protocol checks. SCIM provisioned the reference portal's users and groups, and the portal removed a user's group-based access after the provider sent a membership change. In an additional loopback run, configured separate provisioning and ingest tokens, checked that the portal received a mapped user, and verified that a write without the provisioning token returned HTTP 401.
- Built the documentation with `pnpm docs:build`. Checked the homepage and sidebar links, all six guides, Pagefind search, and copying the GitHub manifest example in Chromium at 390 and 1366 pixels. Reviewed the guides for prerequisites, expected records, recovery steps, and release availability using the [documentation style guide](../site/src/content/docs/maintainers/writing.md).
- Ran `cargo test --locked -p seikika-connector-workspace` and `seikika connector test --name workspace --portal portal -- target/debug/seikika-connector-workspace`. The collector tests cover a public guide, a missing guide, a hidden guide, a draft, and a route override. The portal fixtures check both outcomes of the bronze `public-guide` rule.
- Built the generated directory in a disposable checkout. Adding a public guide produced a card, while draft, hidden, and supplemental pages stayed outside the directory. Removing GitHub's guide made the CI ratchet fail on `public-guide`. The Pages smoke test compares the generated directory with the sidebar.

## SDK documentation (2026-11-26)

- The [SDK audit](audits/sdk-documentation-2026-11-26.md) records the comparison of six published packages and the before and after Seikika results. The npm metrics came from the registry downloads API. Rust project stars came from the GitHub API. The crates.io API returned 403 for the connector crate, and the public docs.rs crate reference returned 200.
- `cargo test --locked -p seikika-connect` on Rust 1.97.0 passed seven unit tests and three doctests. The two helper examples execute their assertions. The stdio connector example compiles as `no_run`. Building that exact snippet as a binary and using the scaffold manifest with `seikika connector test` passed all 10 protocol checks.
- `pnpm check` on Node 24 and pnpm 11.25.0 passed. Both npm archives contain the README and the source or declarations with the new comments. Vue declaration emit preserved the prop descriptions. An Astro 7.4.13 build from the two unpacked archives rendered the README's Checkout example, `/report`, a custom route using `page.astro`, and a page using `default-layout.astro` with a custom title and slot content.
- The original SDK findings scored bronze on all three entities in a fixture replay. The live `maintainer-sdk-docs` scorecard scored all three gold. `seikika connector test --name surfaces --portal portal -- target/debug/seikika-connector-runner` passed all 18 protocol checks, including SDK record resync.
- `seikika test portal` passed all 139 assertions. The CI ratchet rejected three deliberately removed SDK documentation entries and passed after their restoration. The Starlight site build generated the new guide and the updated references in the author guides.

## Standards package directory review (2026-11-26)

- Compared Backstage, GitHub Marketplace, Artifact Hub, OpenTofu Registry, and Gatekeeper on the path from package discovery to a verifiable result. [Package directory research](audits/package-directory.md)
- Ran `seikika validate` and `seikika test` for all nine package test portals. Copied each guide's YAML include into a disposable repo portal, fetched the pinned source with `seikika install`, verified the lock with `seikika install --frozen`, and checked the expected scorecards with `seikika report -o json`. The runs used Seikika 0.2, local sample repositories, the package's tool versions, Semgrep 1.163.0, and Prometheus `promtool` 3.5.0. The GitHub Actions example scored workflows and action dependencies with live run history skipped. The SRE example checked the readiness adapter with sample evidence and skipped the optional live health adapter.
- Built the docs and ran the Pages smoke test. It compares directory cards and sidebar links with the package manifest paths. The maintainer portal has passing and failing fixtures for the new public-guide rule.

## Pull request assessment pilot (2026-11-27)

- Ran the planner against pinned report, onboarding, acceptance, and SDK changes with the pilot policy attached to a disposable copy of each base. Each selected its expected check. Ran planning, evidence collection, and delegation end to end with the real onboarding and acceptance probes and a fixture adapter. An exact repeat reused the admission record. [Pilot design](design/pr-assessments.md)
- Replayed all seven historical cases. The current CLI rejected duplicate criterion verdicts and reported a bound assessment stale after a rubric edit. The historical assessment without a rubric hash retained its subject-only behavior. [Historical replay](../experiments/assessment-replay/README.md)
- Passed 280 Storybook views. A temporary build that restored the two historical defects failed all eight targeted views. Passed 332 Rust tests, seven Python pilot tests, 142 self-portal expectations, and the strict report ratchet. Adapter execution and usage validation used fixtures.

## Assessment improvement campaign (2026-11-28)

- Repeated the maintainer assessment loop on Seikika itself. The checkpoint went from 7 to 96 of 374 Meets assessments passing, and the integration with main verified 92 of 375 after the self-portal move. The case study reconstructs effort, review freshness, and rule and evidence fixes from the retained outputs. [Retrospective](audits/assessment-improvement-2026-11-28.md)
- Designed a repeatable comparison against an unaided agent and a composed standards workflow. It uses independent verification across repair, handoff, and upstream change. [Benchmark design](audits/assessment-improvement-benchmark.md)

## Cloudflare Containers example (2026-11-26)

- Wrangler 4.168.0 built the example image and bundled the Worker with `wrangler deploy --dry-run`. The routing check exercised concurrent startup, request forwarding, and the public `/metrics` denial. Wrangler's local container driver could not connect to its Docker egress proxy in this environment.
- Ran the image directly with PostgreSQL 16 and OpenFGA 1.22.1. The non-root process read the portal, published `/readyz`, served the UI, and listed the fixture child's action for an authenticated operator.
- Served a parent portal over six local Git checkouts with PostgreSQL `sslmode=verify-full`. PostgreSQL reported TLS for Seikika and OpenFGA. The operator saw all six actions, the reader received HTTP 403 when previewing, and anonymous discovery received HTTP 401. The Git commit returned by a child action, its run record, the operator token, and the signing identity were checked across a restart with a fresh local state directory.
- Built the release and staged the seven-fork portal with the GitHub Actions deployment helper. Wrangler 4.168.0 bundled the Worker and built the image in a dry run. The local federation check discovered one action from each fork with no unreadable children. All seven fork branches passed their Seikika report workflows on GitHub.
- Ran the Workers Builds command from the example directory with the Cloudflare build environment variables. The pinned Rustup installer passed its checksum and bootstrapped Cargo in an empty directory. The release build staged the seven-fork portal, and locked Wrangler built the staging Worker and image in a dry run. Wrangler accepted the Preview Container configuration and its matching Durable Object binding. The repository ratchet passed. The hosted build and Preview still need a Cloudflare account connection and runtime secrets.
- Reproduced the missing Preview configuration error with Wrangler 4.168.0 and a fixture deploy-config redirect. The Preview command passed the configuration check, bundled the Worker, and reached a local API fixture when given the staged TOML path explicitly.
- Reproduced a cold Preview homepage request that waited 26 seconds before returning HTTP 503. A Worker routing fixture verified that concurrent requests share startup, the homepage can load once the HTTP server answers, and `/readyz` still reports pending federation. The Kubernetes fork's HTTPS partial clone checked out its configured portal branch with full commit history. The workspace connector's branch-following test passed.
- Validated staged Access configuration against the seven-fork portal. The fixture preserved production token authentication, enabled signed Access assertions for the Preview, and granted the configured login read access. The staging step rejected a partial Access configuration.
- Verified that the Preview staging step seeds the selected admin or viewer relation in the seven-fork portal and rejects a configuration with both roles set.

## Reference documentation (2026-11-26)

- Compared Guide and Reference navigation, generated contract sources, release selection, and presentation using primary sources from Diátaxis, Google, Kubernetes, Stripe, GitHub, AWS, docs.rs, TypeDoc, MCP, and Starlight. [Reference documentation audit](audits/reference-docs-2026-11-26.md)
- Built the CLI with Cargo and regenerated and verified the CLI and MCP fingerprint. The browser smoke test matched the built-in MCP tool links to `seikika describe` and verified an enum argument and its CLI deep link. The CLI tests and all 142 maintainer portal assertions passed.
- `pnpm docs:build` built the Starlight site and Storybook. The Chromium smoke test verified both top-level sidebar groups, all six Reference destinations, the existing HTTP and CLI deep links, mobile keyboard navigation, and the Reference home and MCP table widths at 390 pixels. Seikika's `maintainer-site` scorecard reached gold on all four new pages.

## Consumer GitHub Actions

- Compared the published action metadata and recipes from Terraform, SonarQube, Trivy, golangci-lint, Docker, CodeQL, and GitHub Pages. Checked the Betterer CLI as a baseline enforcement alternative. [Comparison and gap analysis](audits/consumer-github-actions.md)
- Downloaded and verified the published Seikika 0.2.1 Linux binaries through setup. Used them from a disposable checkout to validate and test the starter, build without a baseline, verify missing and failing ratchet verdicts, and build both HTML and web output. Compared the baseline byte for byte after scoring and building.
- Seikika's ratchet found the CI workflow's last four missing job timeouts fixed and scored all three new actions gold for CI security. All 142 maintainer portal assertions passed.

## Consumer action regression checks

- Added a license to a fixture checkout after recording its baseline. Strict mode returned a stale verdict and exit 1. Regression-only mode returned the same verdict and exit 0. It then rejected a CODEOWNERS regression. The baseline stayed byte-identical.
- Setup rejected a valid archive whose supplied checksum differed. The test failed against a scratch copy with the checksum check removed.
- The scheduled, manual, and stable-release workflows exercise the published installer on Linux x64 and ARM64. The pinned release has the CLI and both connector archives with checksums for each target.

## GitHub organization score federation

- Ran the organization portal on Linux with the source CLI and Workspace connector, using the existing GitHub login and with `DATABASE_URL` and `GITHUB_APP_ID` unset. Matched all 13 repository identities and default-branch commits against GitHub inventory and `git ls-remote`. Compared the rule outcomes for all seven forks with their Seikika 0.2.1 ratchet baselines. The public variant contained 11 repositories.
- The three demonstration repositories stayed in the scorecard when the reader encountered an oversized README and an unused 32 MiB blob, malformed YAML and JSON, and forged silver results and a replacement rule. The parent scored each below bronze. Workspace connector tests covered pagination, empty repositories, truncated trees, symbolic links, and public inventory filtering. The organization portal passed all five standards assertions.
- Built the docs and Storybook with `pnpm docs:build` and passed the Chromium smoke test on the organization and repository report routes. Served the authenticated static report on loopback and opened its scorecard with all 13 entries and no external requests. The public site rendered the literal HTML marker as text, displayed healthy siblings beside a simulated unavailable repository, and refused to build from a snapshot containing private repositories. [Reproduction commands](../examples/github-org-federation/README.md)
- Compared the federated workflow paths with GitHub's Contents API at each of the 13 commits. All 96 paths matched and had a zizmor score. Thirty reached gold and the audit returned 788 findings. The organization portal's ten assertions cover hygiene, workflow severity, and unavailable audits. All seven forks passed their repository ratchet before publishing their child snapshots.
- The federation browser test builds two child portals with identical definition and entity IDs, plus one child with a malformed snapshot. It verifies source isolation, scoped read access, action form choices, and a static preview with no write requests. [Reproduction commands](../examples/github-org-federation/README.md)
- Compared the live loopback API with the offline report built from the same GitHub organization. The catalog, entity fields, scorecards and results, tracks, campaigns, child snapshots, and action list matched for 13 repositories, 96 workflows, and seven child publications. Both reads used the existing GitHub credential without a GitHub App or Postgres. The separate public docs report included 11 repositories and 92 workflows.
- Replayed the release checks on the seven pinned fork checkouts and confirmed
  command-level failures with modified release inputs. All seven checks reached
  ready on the pinned inputs, and each child rule and scorecard reached gold on
  fixtures and independent review. The parent replay loaded the seven child
  reports and reached gold in review for all eight parent rules and both parent
  scorecards. [Pinned checkouts and commands](../examples/github-org-federation/README.md#verify-a-child-implementation)

## Shell script standard

- Used the pinned ShellCheck, shfmt, and Bats binaries to exercise the adapter
  and run five isolated Bats regression cases. The package portal passed three
  fixture assertions and the maintainer portal passed 145.
- A temporary consumer portal using Seikika 0.2.1 accepted a clean script. After
  injecting SC2155 and an indentation defect, its strict ratchet exited 1 and
  named both failed rules. [Shell standard](../packages/shell/README.md)

## Embedded UI build inputs

- Exported the tracked source files to a fresh directory, generated both embedded bundles with the frozen pnpm lockfile, and built the CLI with Node and pnpm absent from Cargo's `PATH`. The federation browser test passed on that binary for the served and offline reports.
- Compared the packaged assets byte for byte with the local build output. The API crate contains the hosted UI and its asset manifest, and the CLI crate contains the offline report template and script. [Embedded asset build decision](decisions/D01M8EXN6P8HX02R74DA9X6MS0C.md)

## Functional correctness scorecards

- Applied the [testing guide](./design/correctness-testing.md) to the
  derivation and plan contract, scorecard ratchet, and action lifecycle.
  The live portal found all three sets of test evidence and assigned
  silver for CI discovery. Initial agent assessments scored bronze on
  all three because of gaps in the assertions.
- Added checks for the complete reference artifact set and an empty plan
  after reordered input, for advisory failures and explicitly skipped
  evidence in the ratchet, and for an unchanged Git ref after a rejected
  federated push. The Rust workspace passed with OpenFGA required and
  M5 acceptance passed with info-level logging. The self-portal passed
  151 fixture assertions. The Python model reproduced its fixtures and
  the OpenFGA model passed 16 checks and three list-object assertions.
- Reassessed the changed contracts and reran the live report. All three
  advisory scores moved from bronze to silver. Both new scorecards and all
  four of their rules reached gold on the portal's meta-standards.

## 2026-11-28 · Federated inventory and source parity

- Reviewed primary documentation for Google Cloud Asset Inventory, Wiz Security Graph, Backstage, AWS Config, Azure Resource Graph, GitHub repository identity, and W3C PROV. Recorded the source model, tradeoffs, and gap assessment in [Federated inventory and report publications](design/federation-inventory.md).
- An independent verifier generated the real Seikika for Seikika report and reconciled it with the seeded organization example. The captured source had 7 tracks, 2,612 catalog items, 9 campaigns, 45 level scorecards, 744 assessments, 6 rubrics, and 9 comparison factors. It checked each imported ID and its source, relationship endpoints, evidence, and score rows. The canonical repository retained the parent and child scores and fields.
- The verifier repeated the checks through the offline report and the loopback guest view. Chromium covered 390 px and 1280 px without page errors or horizontal overflow. Local replay from the prepared snapshot took 1.3–2.1 seconds. Rebuilding the source snapshot with pinned checks took about 33 seconds. The loop used fixtures for organization inventory. [Replay command](../examples/github-org-federation/README.md#replay-federation-locally)
- The regenerated source included three additional indexed documents from this change, for 2,615 catalog items. The parity check matched all of them and preserved the other section counts. [Design audit](audits/federated-inventory-2026-11-28.md)

## Service catalog (2026-11-28)

- Compared the identity, ownership, deployment, and linking contracts in Backstage, Port, OpsLevel, and Cortex with the observability playbook. Checked the documented Cloudflare and Grafana response shapes against the demo's actual endpoints. [Design, trade-offs, and primary sources](design/service-catalog.md)
- Ran the service catalog kit against Grafana LGTM 0.41.2 in Docker and the loopback Cloudflare and GitHub emulators. Both connectors passed all ten stdio conformance checks. The signed-out page matched the active 80/20 version split, a GitHub repository, and isolated Prometheus values for the configured service. It distinguished zero from missing data, and a failed Cloudflare read produced no replacement snapshot. Chromium exercised search, the entity deep link, and dashboard and runbook links.

## 2026-11-28 · Assessment improvement loops

The merged campaign advanced from 92 to 284 of 375 verified assessment-evidence passes. The last 91 all needed an independent reviewer. The separate findings-closure campaign recorded 68 of 331. Twenty cohorts contained 400 slots and 279 distinct assessment IDs, including repeated controls and returning cases. Batch 6 removed seven passes after contributor attribution exposed self-reviews. Use reviewer throughput, the ground truth of each assessment, and product repairs as separate measures. [Campaign PR](https://github.com/seikika/seikika/pull/186) · [Batch 6](audits/evidence/assessment-improvement-2026-11-28/batch-06/README.md) · [Batch 20](audits/evidence/assessment-improvement-2026-11-28/batch-20/README.md)

| Published workflow | Design implication |
| --- | --- |
| Port documents a path from a scorecard regression to a scoped agent task and proposed PR. Cortex and OpsLevel attach owners, timelines, and progress to campaigns. | Use transition evidence to dispatch narrowly scoped fixes. Track ownership and waiting time for review work. [Port](https://docs.port.io/guides/all/self-heal-scorecards-with-ai/) · [Cortex](https://www.cortex.io/solutions/initiatives) · [OpsLevel](https://docs.opslevel.com/docs/lifecycle-of-a-campaign) |
| Soundcheck previews a check against entities without storing the result. SonarQube can gate new code against a chosen reference branch or analysis. | Compare rule and rubric changes on frozen inputs and report the affected subject IDs. [Soundcheck](https://backstage.spotify.com/discover/blog/new-soundcheck-features-v1-30-0) · [SonarQube](https://docs.sonarsource.com/sonarqube-server/user-guide/about-new-code) |
| LangSmith supports assigned reviewers, expiring reservations, and independent rubric feedback. GitHub can require sign-off from someone other than the author of the latest reviewable push. | Bind assignments to current subject and rubric versions, check contributor overlap on return, and use a blinded sample to calibrate difficult criteria. [LangSmith](https://docs.langchain.com/langsmith/annotation-queues) · [GitHub](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets) |
| CodeRabbit retains review feedback as guidance. Promptfoo runs executable assertions and rubric-based grades. | Convert recurring review corrections into versioned guidance and executable positive and negative examples. [CodeRabbit](https://kb.coderabbit.ai/articles/1240714200-troubleshoot-learnings-do-not-appear-in-the-learnings-dashboard-after-coderabbit-says-it-stored-them) · [Promptfoo](https://www.promptfoo.dev/docs/configuration/expected-outputs/) |
| Autoresearch records kept, discarded, and failed attempts under a fixed budget. AlphaEvolve tests candidate programs with executable evaluators. GEPA turns traces into candidate variants. | Record a hypothesis before each framework change, replay against frozen evidence, and retain failures alongside improvements. [Autoresearch](https://github.com/karpathy/autoresearch/blob/master/program.md) · [AlphaEvolve](https://deepmind.google/blog/alphaevolve-a-gemini-powered-coding-agent-for-designing-advanced-algorithms/) · [GEPA](https://arxiv.org/abs/2507.19457) |

These observations come from public documentation and papers. The campaign established local functionality and one measured collection improvement. Provider tokens, operator read time, and comparative productivity were unmeasured. The SWE-bench Verified audit found narrow tests and prior exposure to answers. METR identified selection and concurrent-task timing problems in a follow-up developer study. Keep an independently controlled holdout, permit equivalent fixes, and record queue wait separately from repair and verification. [SWE-bench audit](https://openai.com/index/why-we-no-longer-evaluate-swe-bench-verified/) · [METR follow-up](https://metr.org/blog/2026-02-24-uplift-update/) · [Seikika benchmark design](audits/assessment-improvement-benchmark.md)

The handoff intake preflight caught two valid returns dropped by exact tree equality. The next design used Git to protect the assessment and both parties' evidence, then matched all 15 fixture outcomes across all three adapters. A real Seikika fixture replay exposed the omitted-limit representation and verified the repaired flow with the native assessment check. The scripted Seikika arm used more time and output bytes. The scored run will measure full operator and reviewer effort. [Preflight results](../experiments/assessment-improvement-ab/RESULTS.md)

The longitudinal preflight applied one executable standard to a thin baseline script and Seikika over sequential checkpoints. A missing field initially dropped a subject in the Seikika mapping. Dropping a whole observation produced a false pass in both gates. Preserving unknown rows and reconciling observations against the expected inventory brought both gates to 12 of 12 correct decisions and matching per-subject reports. The sequence reproduced conformance after repair, detected later backsliding, and reused the standard in a second fixture portal without any agent calls. A scored comparison adds a prompt-led arm and measures cumulative provider tokens, active time, and independent verification across real repository changes. [Longitudinal design](audits/assessment-improvement-benchmark.md#longitudinal-standards-comparison) · [Replay results](../experiments/assessment-improvement-ab/RESULTS.md#longitudinal-gate-replay)

## 2026-11-28 · Assessment workflow skills

- Validated the operator plugin and MCP manifests against the vendored Agent Plugins 1.0.0 schemas. All 44 skills passed the Agent Skills reference validator at commit `83021e2be457`. The updated skills cover contributor attribution and campaign summaries in run manifests. [Assessment replay evidence](audits/evidence/assessment-improvement-2026-11-28/batch-07/README.md)

- Repeated the Agent Plugins 1.0.0 manifest and MCP schema checks and the Agent Skills reference checks after updating the reviewer handoff procedure. All 44 operator skills passed. [Handoff replay](audits/evidence/assessment-improvement-2026-11-28/batch-11/README.md)

- Repeated both manifest schema checks and the reference validation of all 44 operator skills after adding the campaign Meets gate. [Gate replay](audits/evidence/assessment-improvement-2026-11-28/batch-12/README.md)

- Repeated both manifest schema checks and all 44 operator skill checks after adding the gate result to queue output and run manifests. Tested both portable stdio executable forms in the workspace connector. [Gate output replay](audits/evidence/assessment-improvement-2026-11-28/batch-13/README.md)

- Repeated both manifest schema checks and all 44 operator skill checks after adding recorded assessment authorship to queue rows. [Authorship replay](audits/evidence/assessment-improvement-2026-11-28/batch-14/README.md)

- Repeated both manifest schema checks and all 44 operator skill checks after exposing the original entity on assessment review queue rows. [Independent handoff replay](audits/evidence/assessment-improvement-2026-11-28/batch-15/README.md)

- Repeated both manifest schema checks and all 44 operator skill checks after adding original briefs to assessment repair queues. Verified the CLI catalog and replayed a passing original assessment with its moved file path. [Original brief replay](audits/evidence/assessment-improvement-2026-11-28/batch-16/README.md)

- Validated the updated `assess-check` skill with the Agent Skills reference validator and replayed the documented command on four evidence requests. The output included each original brief and retained the handoff controls. [Evidence request replay](audits/evidence/assessment-improvement-2026-11-28/batch-20/README.md)

### First stdio connector from a released install (2026-11-28)

Ran the public author walkthrough from empty directories on Linux x86-64 with Bash, Git, curl and
the [v0.2.1 CLI binary](https://github.com/seikika/seikika/releases/tag/v0.2.1). Each run fetched
SDK source at `b7c955db7f360bb629b1d5a7b8ed1c33260a8907`. The reader needed one language runtime
and used local fixture data. The source host below was built at that same revision.

| Walkthrough variant | v0.2.1 connector test | Source host connector test | Served entity on both hosts |
| --- | --- | --- | --- |
| Python 3.10.22 | 10 passed | 11 passed | `example-item:alpha` |
| TypeScript on Node 22.18.0 | 10 passed | 11 passed | `example-item:alpha` |
| Go 1.21.13 | 10 passed | 11 passed | `example-item:alpha` |
| Raw stdio, Perl and JSON::PP | 10 passed | 11 passed | `example-item:alpha` |

For each tab, ran the setup and reader from the page, `connector drive` with the declared kind,
a deliberate unknown kind (nonzero exit), and the original drive again. Then ran `validate portal`,
`connector test --name example --portal portal`, and `serve` on loopback. The entity GET returned
the title `Example alpha` for every variant. Also built the Rust scaffold from its own directory.
With the corrected `--portal portal`, v0.2.1 reported 10 passed and its catalog drive printed
`example:alpha`. These runs used the Linux release and source SDKs. They did not qualify a registry
install, another operating system, or a customer upstream.

Built the Starlight site with `pnpm --filter seikika-site build` (83 pages). In Chromium at a
375-pixel viewport, used the keyboard to select all four language tabs and copy a code example.
Checked horizontal overflow and internal content links and fragments on the guide, protocol,
Rust, SDK, contracts, reference overview and install pages. Both new pages scored gold on
`maintainer-site`. The release check used the project's GitHub Releases metadata and binary.

Validated the six wire transcript frames against both the v0.2.1 and pinned source JSON Schemas.
TypeScript 5.9.3 also checked the consumer with strict NodeNext settings. The separate Grafana
loopback suite passed 27 shared command cases per SDK and the report, served entity, and refresh
checks on each host. At the time of the exercise the npm and PyPI connector package lookups
returned 404 and the Go module proxy listed no tagged version.

## Good Standard, Bad Standard catalog (2026-11-28)

The nested Astro consumer builds 105 standard entries from one collection. Comparing names with
[CodeRabbit's published inventory](https://docs.coderabbit.ai/tools/list) accounted for all 60
listed integrations. Seikika derived one adoption scorecard per entry with zero diagnostics.
Four fixtures exercise missing evidence and the documented, runnable and packaged levels.

The build checks the generated skill index against the SHA-256 digest of every published skill and
checks each standard's Markdown alternate. The Lighthouse recipe was run against a local page in
Chromium using Lighthouse 13.6.0. A performance score of 87 against a budget of 90 produced a
three-point shortfall and failed the ratchet. A missing category failed the input adapter.

## Evidence for the Good Standard, Bad Standard rubric (2026-11-28)

The [published methodology](../sites/good-standard-bad-standard/src/pages/about.astro) traces the
directory's criteria to W3C specification and implementation guidance, ISO/IEC drafting and
review, IETF maturity requirements, the Java Community Process, CNCF conformance submissions,
OpenStand and the Agent Skills format. The equal weights and agent checks are editorial choices.

An independent design review challenged counting installation popularity as adoption of a specific
practice and treating a portable output format as proof that a skill works across agent harnesses.
An implementation review removed unsupported claims, required dates on individual findings and
clarified downstream independence. The final checks compare all card, detail, Markdown and JSON
scores, and cover the distinction between contrary evidence and an inconclusive trial. A separately
recorded [Lighthouse trial](../sites/good-standard-bad-standard/public/evidence/lighthouse/README.md)
produced no completed harness runs. Its deterministic fixture remains available for replay.

### Good Standard, Bad Standard evidence calibration (2026-11-28)

Two independent Codex reviewers scored ten fictional evidence packets before seeing the answer key.
They agreed on all ten and corrected the draft judgment about an incomplete quickstart.
The [review record](../sites/good-standard-bad-standard/public/compatibility/v1/review.json) preserves the original key and their reasons.

Native replays found the deliberately invalid context in actionlint 1.7.12 and undefined name in Ruff 0.14.0.
Lighthouse 13.6.0 returned mobile performance medians of 100 and 56 on the clean and delayed checkout fixtures
(three captures each, budget 90). The [replay guides](../sites/good-standard-bad-standard/src/evidence)
identify each input, expected result and raw artifact. A fresh download from the Cloudflare preview reproduced
the calibration self-test and the archived catalog recount.

### Shared connector simulation fixtures (2026-11-28)

Compared the customer inventory rehearsal with the SDK, supervisor and PostgreSQL runners on
main at `43b322dd`. All four start a local Seikika host. The SDK and service-catalog acceptance
runners also start the same Grafana base image with the same dashboard. The inventory rehearsal
now installs the checkout's SDK in a temporary operator directory. The [simulation guide](../extensions/connectors/operations.md#reuse-an-existing-simulator)
lists the shared helpers and the scenarios that own their own upstream contracts.

- Ran `python3 extensions/connectors/tests/customer_pilot.py --seikika PATH` with the released
  Linux x86-64 v0.2.1 executable (10 conformance checks) and the checkout build (11).
  Both retained three entities through two failed scheduled scans, then added and removed the expected IDs.
- Ran `extensions/connectors/tests/with-grafana.sh` against the real digest-pinned image.
  Python, TypeScript/Node and Go passed 27 wire cases per SDK and 11 host checks per reader.
  Ran `scripts/service-catalog-acceptance.sh` with OpenFGA and Chromium. The shared container
  served Grafana and Prometheus; the Cloudflare and GitHub emulators, catalog API and browser
  assertions passed. Used Go 1.21.13 with VCS stamping disabled for this sandboxed worktree.
- Ran `python3 extensions/connectors/tests/postgres.py` with PostgreSQL 16. All three SDK
  processes refreshed a dashboard. A fresh server recovered it from the database, then the
  suite verified inventories of 1,201 and 1,131 records across paginated reads.
- Ran `python3 extensions/connectors/tests/lifecycle.py`. Failed reports and incomplete
  exports, invalid sessions and supervisor recovery passed. This kernel exercised the
  refusal path for required confinement. A separate cleanup probe confirmed that a failed
  scenario preserves its original exception and stops a child that ignores SIGTERM.

## Writing-time feedback and the #193 replay

From a Linux source checkout based on `54a934cd`, using the local Seikika 0.2.1 build with the skills compiler, ran `python3 experiments/writing-skills/replay.py --output /tmp/writing-replay.json`. The replay applied the actual four-page patch, scored six pages, detected and cleared an uncommitted broken link, and exercised the published correction and verification commands with distinct roles. The first completed run took 32.53 seconds. Ran the compiler and scoped checks from the new writing guide on the working tree. The writing guide and operator page each passed all six rules. These checks cover the site scorecard. A second complete replay took 26.14 seconds. The site built 86 pages. Chromium checked both edited pages at 375 pixels for horizontal overflow, keyboard access to main links and copy activation. Prose quality and broader accessibility still need reader review. [Research sources](../experiments/writing-skills/RESEARCH.md) · [Method, fresh writers and replay results](../experiments/writing-skills/README.md)

## Transfer of standard-derived skills to package and schema maintenance

From the Seikika checkout root, using the 0.2.1 source CLI and workspace connector on Linux, ran the two `seikika skills check` examples in the public maintainer guide. Both example entities passed. Ran `python3 experiments/standard-skills/evaluate.py --loops 3` with a JSON output path twice. All 45 state, rule and behavioral expectations held in both runs. Twelve independent agent sessions supplied saved artifacts for the paired grader. One agent correctly identified a release concern while leaving the behavioral defect unresolved. The follow-up captured that loss and reran both arms. A separate reviewer checked the retained evidence. The results do not establish a comparative productivity gain. [Setup, results and limitations](../experiments/standard-skills/README.md)

## Package author and operator rollout rehearsal

On Linux, using the Seikika 0.2.1 source build with resolved scorecard descriptions, ran `python3 examples/standard-skill-consumer/verify.py packages/file-size` from the repository root. An isolated consumer received the author's procedure, applied its own two-line limit, caught an over-limit file, and independently rejected a wrong result on a passing file. Changing either the consumer limit or the selected author guidance invalidated the installed artifact. Also ran the seven candidate packages' fixture suites and the three edited pages' writing checks. The site built 87 pages and all 84 local destinations from the walkthrough resolved. Chromium at 375 pixels showed no horizontal overflow, reached content links by keyboard and activated a copy button. The rehearsal covers local distribution and manual CLI use. It does not measure natural discovery, live provider checks or comparative productivity. [Selection evidence](design/compiled-skill-rollout.md)

## Pre-edit standards discovery

The same CLI forecast four direct scorecards across three historical merges. A new rubric and a changed exemption required refreshing the lookup. In a separate consumer, the two report commands returned opposite exit codes for the same edit as predicted. Two fresh authors identified both standards and fixed the behavior. The lookup author used two pre-edit CLI calls and the baseline author used three. One session per condition cannot establish a productivity benefit. [Protocol, replay and author receipts](../experiments/pre-edit-lookup/README.md)

## Storybook as a design-review surface

Reviewed Figma's [design-context guidance](https://www.figma.com/blog/why-you-should-care-about-design-context/) and [UX validation guidance](https://www.figma.com/resource-library/ux-validation/), Storybook's [organization guidance](https://storybook.js.org/blog/structuring-your-storybook) and [accessibility testing documentation](https://storybook.js.org/docs/writing-tests/accessibility-testing), and the [GOV.UK Design System contribution process](https://design-system.service.gov.uk/community/develop-a-component-or-pattern/). These sources support task context, realistic states, interaction and responsive review, and separating automated checks from human judgment; they do not establish that Seikika's design is usable. The local review map and standard apply those principles to the current Storybook; [the standard](design/storybook-review.md) names its fixture and research limitations.

## Nested component portals in a checkout and on GitLab

On Linux, tested the maintainer and operator SDLC on the Seikika checkout at
`ed7e2c16` with the component implementation applied. A live workspace scan in the
[monorepo fixture](../examples/nested-monorepo/README.md) measured both three-line
source files. The Rust and TypeScript leaf policies returned opposite results.
The Rust leaf's own meta-rule check reached gold and verified both outcomes on
its fixture suite. Chromium opened both source-qualified size scorecards.
A generated 150-edge chain carried a deepest-leaf catalog alias through export
and a second portal's artifact import. An earlier run exposed the JSON decoder's
nesting limit. The shallow publication table is covered by this round trip.

Ran the self portal with `--tree --skip runner,github-actions` and the
benchmark-authoring portal independently. Their 27 shared benchmark scores
matched. Both child runs produced the same three proposal scores, including
the failed grader challenge for `proposal:report-to-checkout`. The
[design and scope assessment](design/component-portals.md) records why
this component belongs in the graph.

The disposable GitLab CE 19.6.1 integration seeded a private group, two
successive subgroups and a project in the deepest namespace. Both the Rust
and Python connectors passed 12 conformance checks, matched every record
and returned the same results on scoped refresh. The fixture also replays
a four-group chain without a GitLab instance.

## Relational navigation and grouping

Reviewed Port's catalog and dashboard documentation, AG Grid's filtered aggregates, Backstage's directional relations and W3C's table and disclosure guidance. Compared their behavior for a shared team, a cycle and a filtered group. Implemented a Storybook reader task that enters from a nested team's detail, follows its publication path, checks grouped daily assessment counts, reloads the view and follows ownership in the opposite direction. The same task passed on desktop and mobile in light and dark themes. The [design and primary sources](design/relational-exploration.md) give the data and accessibility contracts.

## Security monitoring and release defaults

On 2026-11-29, ran the new security workflow commands against `main` at
`d6249d36` with the monitoring change applied. OSV-Scanner checked `Cargo.lock`
and seven npm or pnpm lockfiles. It reported zero unsuppressed findings after
applying the two documented RustSec suppressions. Authenticated zizmor reported
zero known-vulnerable action references.

Checksum-verified the Linux x86_64 v0.2.1 CLI and git-files connector and ran the
reference portal on an ephemeral port. The shipped CLI refused off-loopback
`dev` authentication without acknowledgement. In `PORT` mode, unauthenticated
REST and MCP calls returned HTTP 401. This host lacks Landlock. The release
reported two refused connectors in `required` mode and reported the unconfined
git-files connector in `best-effort` mode. The Landlock enforcement test still
requires a supporting runner. [Security contracts and monitoring](design/security-operations.md)

## Infrastructure standards, GitLab enforcement and recovery evidence

On Linux, using the Seikika 0.2.1 source CLI and runner connector, evaluated fourteen native infrastructure projects against a reusable package. A fresh GitLab CE run merged seven candidates and refused seven. Served and compared all eighteen Seikika portals, then promoted the approved Terraform source into a fresh AWS emulator and checked a protected bucket against a real destroy plan with OPA. Two blind agent design panels, four rejection cases and independent gate reviews prompted changes to the package and report UI. The final Azure fixture retained an unknown ARM preview and earned bronze. An isolated copy of the package passed 21 fixture expectations, five adapter and CLI tests and three OPA tests. The public adoption guide passed all six site rules. The validation record specifies which service APIs and failure scenarios the exercise covered. [Research](infrastructure-as-code-research.md) · [Fixture matrix and reproduction](../examples/infrastructure/README.md) · [Decisions, reviews and limitations](../examples/infrastructure/VALIDATION.md)

## Independent review of the infrastructure standard and promotion gate

An independent reviewer reproduced three false-green decisions in the original implementation. The creation-plan policy ran after apply, changing the inventory owner or policy did not invalidate prior observations, and a misspelled new-entity floor could accept a failed stack during baseline update. In an isolated consumer of the revised package and CLI, the reviewer verified all three corrections. The same saved Terraform plan digest was refused with missing protection scope and applied after the scope was supplied. The refused destroy plan left the bucket present. Changed owner, framework, durability or policy required new observations. A title change retained its evidence. Both CI and baseline update rejected the misspelled floor and preserved the baseline. Package 0.2.0 requires re-observation of targets enrolled with 0.1 receipts. [Full review, integration results and limitations](../examples/infrastructure/VALIDATION.md) · [Package migration](../packages/infrastructure/README.md)

## First-party connector field guides, November 29, 2026

Reviewed marketplace listings from GitHub, Backstage, Fivetran, Datadog, Airbyte and Port, Stripe’s developer quickstart and the positioning sources in the [research and review receipts](audits/connector-product-marketing.md). Checked settings against all eight connector crates and exercised all eight published example commands with the Seikika 0.2.1 source CLI. The five fixture portals rendered the expected ownership, group hierarchy, documentation, lint, rollout and telemetry results. Captured each image from its offline HTML report in Chromium. Service observations use synthetic data and a fixed observation time. No production provider credentials were used.

The public docs build indexed 106 HTML pages. All 25 directory, overview, reference and example pages reached gold on the writing portal’s site scorecard. Chromium followed the directory → overview → reference → example → overview path by keyboard for every connector. The directory and all 24 connector pages fit 1440-, 390- and 320-pixel viewports. [Publishing standard](design/connector-field-guides.md) · [Browser journey](../npm/report-ui/scripts/connector-guides.mjs)

## Assessment journey review preparation

The maintainer SDLC review map was compared with the hosted portal and report stories; the resulting journey inventory and reader-study protocol are in [the Storybook review standard](design/storybook-review.md). Added an interactive failed-review fixture, a missing-assessment recovery link, and a wide/narrow comparison. The assessment-focused Storybook probe passed 40 views across desktop and mobile in light and dark, including the failure, recovery and comparison interactions. The full sweep passed 406 of 408 views; the two failures identified insufficient dark-mode contrast on the new comparison link. After correcting it, all eight review-map and comparison views passed on a fresh build. These checks use local fixtures and do not substitute for reader research; no representative-reader sessions were conducted in this iteration.

## Connector use cases, November 30, 2026

Compared how Backstage and Port distinguish catalog decisions, checked the independent identity and dashboard operations in Okta and Grafana, and evaluated Cloudflare’s deployment and Cron Trigger APIs. The directory now lists 19 uses across eight connectors. The capability audit links the reader's decision to the consuming manifest, fixture or implementation. [Market evidence and audit](audits/connector-product-marketing.md#breadth-of-use)

Ran the Cloudflare connector conformance kit against the local Workers API emulator. Replayed the deployment-only configuration, both record kinds together, a configured half-hourly trigger, an observed empty list, disabled collection without a token and a failed schedule request. All four service-catalog package assertions passed, including the mismatched Worker identity and a missing Grafana dashboard with valid metric data. The public-site browser test followed each connector from its use cases to the labeled example. These observations use local fixtures. [Acceptance kit](../scripts/service-catalog-acceptance.sh) · [Browser checks](../npm/report-ui/scripts/connector-guides.mjs)

## Assessment evidence hierarchy

An internal task-based inspection of the report's failed-review story found that rubric documentation was mixed with record paths and links extracted from criterion explanations under a single “Sources” heading; a record with no references showed no corresponding section. The report now distinguishes rubric guidance from assessment record and citations, identifies missing references, and opens a failed assessment's recorded summary. The assessment stories exercised 44 desktop and mobile views in light and dark, including a synthetic no-references snapshot. This is internal fixture evidence, not a representative-reader study.

## Portal access and recovery

An internal review of the live portal's shared error state found that an authentication failure showed a development-only identity query parameter, while an expired session inside a signed-in view did not offer a sign-in link in the error. The 401 state now offers the portal's existing `/report` sign-in route and operator guidance; denied access keeps its distinct message and no retry. Simulated expired-session and lost-connection stories join the review map. The hosted-portal interaction probe passed 40 desktop and mobile views in light and dark, including keyboard retry, 401 and 403. The fixtures do not exercise a real identity provider, and no representative-reader study was conducted.

## Scoped search recovery

An internal review of federated search found that a changing snapshot and a repeated pagination cursor were reported as connection failures. These known conditions now give distinct, actionable messages; unexpected request failures retain the connection message. Two simulated scoped-search stories exercise the failures and successful retry across desktop and mobile in light and dark. The first probe exposed an ambiguous test locator; after correcting it, all eight targeted views passed. This is fixture-based interaction evidence, not a real-reader study.

## Unconfirmed action submission

An internal inspection of the action form found that a previous run remained visible if a later dispatch had an uncertain outcome, making that run easy to mistake for the new request. It also advised checking the new run's status without having a run ID. A new dispatch now clears the old run before it is sent; an uncertain result advises checking with the portal operator before retrying. A simulated successful run followed by an unconfirmed submission passed four Storybook views across desktop and mobile in light and dark. The example does not execute a real action or establish the outcome of a lost response.

## Entity detail availability

An internal inspection found that failed or snapshot-mismatched connector-detail and ownership-explanation requests were silently hidden on an otherwise visible entity. The entity now distinguishes restricted access, sign-in, retryable failures and snapshot mismatch, without hiding available sibling information. Simulated restricted ownership, unavailable connector details with retry, and a mismatched snapshot passed 12 Storybook views across desktop and mobile in light and dark. These fixtures do not replace reader research or a live authorization test.

## Storybook journey navigation

An internal review of the expanded Storybook map found that its later journeys required scrolling through many scenario cards. Added a journey index with scenario counts and links to focusable sections. The review-map browser contract exercises keyboard navigation to the assessment journey across desktop and mobile in light and dark; automated checks do not establish discoverability for representative readers.

## Group-wide CI audit before repository adoption (2026-11-30)

On self-managed GitLab CE 19.6.1, a Developer group token with `read_api` inventoried a private group and subgroup. The native static lint endpoint accepted an included local job, rejected a numeric job script, and the connector retained an empty project as unknown. A project-scoped Developer `api` token validated the working copy. Both access tokens required an expiry when created. Staging the proposal kept the federal score at fail. Committing the fix moved the group from one to two of three meeting target. The CLI static export and the authenticated loopback server agreed on every verdict. [Native results](../examples/gitlab-fleet-ci/verified.json) · [Replay](../examples/gitlab-fleet-ci/README.md) · [Provider contracts and alternative sources](../examples/gitlab-fleet-ci/sources.md)

A fresh agent read the separate three-project fixture report, selected the unreadable project for retry and supplied the prescribed repair. All four preregistered checks passed. The trial measured a single handoff. The docs build generated GitLab and GitHub fixture scorecards, and Chromium followed the homepage, directory and GitLab story links to the rendered scorecard. [Agent protocol and submission](../experiments/gitlab-fleet-ci/README.md)

The [independent GitHub Actions job](https://github.com/seikika/seikika/actions/runs/46451450755/job/141962795693) passed the GitLab CE scenario and published the `gitlab-example-reports` artifact at commit `78d7656c`. A third temporary story appeared in the directory and acquired its detail route on build. Removing its directory and rebuilding removed both. Both original examples retained their fixture reports.

The release-retrospective pilot ran the installed v0.4.0 CLI against merged Version Packages #271. Before a review existed, the audit named the release and all three due judgments. With the dated assessment and preserved workflow observations it reported reviewed on time, 963 minutes from PR creation to merge, 53 minutes to observed publication completion and zero publication reruns. The disposable consumer also omitted an entire observation, changed a reviewed measurement and submitted a late assessment. [Pilot and reproduction](../packages/release-retrospective/README.md).

## Operator skill examples and evaluation cases (2026-12-01)

The five skills targeted by `skill-silver` now include concrete commands and three task-specific
evaluation cases apiece (ported from #254). From this checkout, every documented command ran:
`seikika validate examples/reference-portal` reported 0 errors, `seikika test examples/reference-portal`
passed 23 assertions and the OpenFGA tests (3/3 tests, 16/16 checks, 3/3 list-object cases),
`fga model test` (CLI 0.8.2, OpenFGA 1.22.1) passed the same model tests, a local plan against the
unchanged manifest reported "No changes", and the `has-tests` rule brief returned its rubric. All
52 operator skills passed `skills-ref validate`. The 15 evaluation cases are authored fixtures, not
results of paired agent runs; their effectiveness and routing accuracy remain unmeasured.

## Rubric fixture examples (2026-12-02)

`meta-rubric`'s `discriminates` now reads a passing and a failing example per criterion from the
rubric (D01M8T3DM5SCP2P655X354E65MY). Adding `examples:` to all 39 criteria of the 10 rubrics in
`.seikika` and the first-party packages left every rubric hash unchanged: `seikika assess check`
reported no assessment made stale by the examples. The manifest schema accepted a criterion with a
pass and a fail example and rejected a blank `case`, a missing `case`, `verdict: unsure` and an
unknown key. The YAML example on the public assessments page validated. `pnpm verify:package`
passed every stage for `meta-scoring` and `release-retrospective`. The browser stage needed
`PLAYWRIGHT_CHROMIUM_EXECUTABLE` here because the pinned Playwright expected a different Chromium
build than this container provides.

## Enterprise federation scenarios and the playground engine (2026-12-02)

Kind extensions, declared terms and the vocabulary checks (D01M8W1HS7H5R80QYAAWY2MXASE) were
verified at three levels from this checkout. `cargo test -p seikika-org` ran all 16 organization
scenarios (82 portals, 79 assertions) in under a second; each matched its reviewed summary, and
the catalog test now fails on an invalid portal or a record that fails to map unless an assertion
names it. That guard found two fixture mistakes (an unguarded optional field in `divisional` and
`functional` that silently dropped a record), fixed before commit. The harness found real gaps
while the scenarios were written: grouping portals without components were silently invalid, a
namespace first seen in one source lost per-field provenance, the near-name check went quiet once
any one spelling was declared, and a repeated unowned package definition read as a collision.
`cargo test -p seikika-cli --test org_full_stack` wrote nine scenario roots out as checkouts
(component portals, path-included packages, GitLab-style `record` fixtures) and required
`seikika validate --tree` and `seikika report --tree --fixtures` to reproduce the harness's
scores for every portal and its root vocabulary findings; all six tests passed.

The playground engine is `seikika-org-wasm` built for `wasm32-unknown-unknown` with Rust 1.97.0:
6.0 MB, 1.5 MB gzipped, one import. Node 22 evaluated all 16 scenarios with it in 14–173 ms each,
and the JSON was byte-identical to the native harness. jsonschema's `ahash` seeds through
getrandom, whose wasm backend needs wasm-bindgen post-processing; getrandom's documented `custom`
backend, selected in `.cargo/config.toml`, removed every wasm-bindgen import. The built site was
checked in Chromium (Playwright, 1440×1000 and 390×844): editing the `monorepo-components`
scenario to delete the web team's `terms` turned the strict root's collision into an error in the
Vocabulary tab, no page scrolled sideways at phone width, Escape then Tab left the editor, and the
console had no errors.

Limits: the organization-design sources were read as their primary web material and secondary
summaries, not the books in full (Team Topologies, Mintzberg, Galbraith, Goold & Campbell are cited
as books). The scenarios are fixtures, not observations of real organizations, and no agent or
operator trial has measured whether the playground shortens an operator's design loop. In this
container `seikika-api`'s `confine::a_confined_connector_cannot_read_a_sibling` fails because the
tests run as root; it fails identically on unmodified `main`.

The gallery that opens `/federation/` was checked in Chromium the same way: the "Matrix: craft ×
product" filter left one card and wrote `?shape=matrix` to the address, a search for "audit" left
the three-lines scenario, an unmatched search showed the empty-state link, `?shape=platform` on
load showed four, a click anywhere on a card opened its scenario, and neither theme nor the
390-pixel phone width scrolled sideways or logged a console error.

All 16 structures now name a full-stack squad (two or more layers each; twelve gained one in their
own terms, such as a growth squad in the consumer division or an orders squad in a brand) and were
run with 2, 8, 32 and 64 copies. Every copy validated and scored like its template, no existing
score moved, no vocabulary finding appeared and every view grew by exactly one squad per squad. At
64 squads the largest run had 133 portals and took 2.4 s in a debug build; in Chromium the release
WebAssembly build evaluated the acquisition at 20 squads in 115 ms and at 64 in 241 ms. The CLI
reproduced the harness's scores and findings for the acquisition at 12 squads and for version skew
and Spotify at 6, including squads that run their own portals. The test found that an extension's
map rule reading the identity connector created entities; derive now takes identity only from the
kind's own rules, and the reference portal's outputs are unchanged.

## Federation misconfiguration hunt (2026-12-03)

A hunt for configurations that should fail wrote 146 single-fault cases (55 manifest, 91
organization) against valid baselines and printed what the engine said before writing any
expectation. Several passed with no diagnostic at all and now report one
(D01M8WMM84JYSMHZQ63SSXBKJ2D): disagreeing `shared`/`distinct` declarations, two stewards,
ambiguous, conflicting and shadowing aliases, `terms` that apply to nothing, a namespace named
`id`, extension `sources` for fields it doesn't declare or doesn't read, reads of undeclared fields
(`ci.covrage`), unknown `set` keys, extension rules matching no entity, a portal fragment that isn't
a map, catalog aliases pointing at nothing, scopes and fixtures naming an undeclared connector, and
an unused package. The new field-read check added no error to the repo's own portals, the
reference portal or the 16 scenarios; `map.no-match` fired in two scenarios, where a portal's scope
excludes an extension's only records, and they now assert it. A coverage guard fails when any
emitted code has no case (deleting one case made it name `term.conflict`), and 21 cases replayed
through `seikika validate --tree` fail the same way with the same vocabulary findings. Limits: the
cases are written by the author of the checks, so they show what is caught and not what was never
thought of, and derive checks one record per rule, so a key that varies by record can be missed.

## Design system gap analysis and report shell (2026-12-03)

The design system review and the report shell ([design-system.md](./design/design-system.md),
[report-personas.md](./design/report-personas.md); D01M8WNGJSMZMHNEKQ9V3H9J8H9,
D01M8WNGJV4QYBRY621KEVSM8DA, D01M8WNGJWM5WFG1NWHH5SW32XS) were verified from this checkout.
Library versions and licences (PrimeVue 5.0.6, Vuetify 4.3.6, Element Plus 2.14.9, Naive UI
2.45.3, Nuxt UI 4.13.1, Reka UI 2.12.0, Ark UI 5.40.1) were read from the npm registry; Ark UI
5.40.1's manifest pins Zag.js 1.49.0, the version the cascade select already used. The comparison
with Atlassian, Carbon, Primer, Polaris, Spectrum and Material is secondary: it describes their
public documentation structure as commonly known and was not re-fetched here.

`node npm/design/scripts/check-tokens.mjs` computed WCAG contrast for every text token on every
surface in both schemes, and for each medal ink on its level pill. It found two failures, both
fixed before commit: the brand on its tint was 4.47:1, and the `none` medal ink on a light pill was
4.39:1 (axe found the same pill in two scorecard stories). The Storybook probe ran axe on all 152
stories at desktop and phone widths in light and dark (608 views) and passed after fixes to the
guide's scrollable tables, swatch labels and that pill. Its `team-ownership` contract picks a
three-level scope in the new tree, filters the explorer sheet by property, operator and value, and
checks Escape and a reload at both widths. It found a closed side sheet still painted because the
sheet's `display: flex` overrode `hidden`. `federation.mjs` and `smoke.mjs` (with OpenFGA and the
built docs) passed. Screenshots of the docs in both schemes showed the Calibration palette and
lockup in place of Starlight's default theme.

Limits: no persona was observed with real readers; the top-three needs in report-personas.md are a
design judgement checked by stories and probe contracts. In this container `cargo test --no-fail-fast` passed every
target except `seikika-api`'s `confine::a_confined_connector_cannot_read_a_sibling`, which fails as
root on unmodified `main`. An earlier run also failed two `actions::storage` lease tests; they
passed on their own and in the full rerun, so they read as timing-sensitive, not as this change. The ratchet ran with every pinned tool installed
(bats from npm, as its GitHub download returned 403 here).

## Federated storage across memory, Postgres, an adapter, git and a bucket (2026-12-03)

`scripts/federation-storage-acceptance.py` on Linux with PostgreSQL 16, OpenFGA from
`scripts/ci-tools.sh`, git and Python 3 built `examples/federated-storage` (six portals: Postgres,
memory, a SQLite store adapter, a git repository, a bucket read by a command) and passed 23 of 23
cases in five consecutive runs. Measured: a Postgres change visible in payments after 0.57s, the
division 2.02s and the company 2.86s with a 2s refresh per hop; a new git commit in 2.10s; a group
removal in the parent effective in 0.52s; an unchanged report answered 304 in a median 1.0 ms;
60 children of 400 services (9.6 MB) plus a remote git clone and a command source accepted 1.9s
after start, with a 7.4 MB composed report served in a median 660–740 ms at 336–382 MB RSS. An in-place
Postgres restore from version 6 to 3 was refused as rewound until the child published 7.

While Postgres was stopped, the payments server answered no read within 5s: each read waits for
a pool connection before `coherent_read` can compare permission revisions, and sqlx's acquire
timeout defaults to 30s. The division kept the last publication and recovered when Postgres
returned. Recorded as a limit in [federated storage](design/federated-storage.md) §10.

`cargo test -p seikika-store --test contract` (with `SEIKIKA_TEST_DATABASE_URL` set to a
disposable database) held memory, the SQLite adapter and Postgres to the same inputs and versions
for one write script, 6 of 6. A first harness run hung on an oversize command source: the
process blocked on a full stdout pipe while the reader waited for stderr; stderr is now drained
on its own and the child killed at the size limit. A review of the staged change found that a
cancelled adapter call left the next call reading its answer; the new contract test
`a_call_cancelled_before_its_answer_does_not_hand_that_answer_to_the_next_call` failed on the
reviewed code (it read version 99, the late snapshot answer) and passes on the fix. [Decision](decisions/D01M8WVY9E7G9NKSNS232FAKY7T.md)

## Federation under load, and the fixes for its limits (2026-12-03)

`experiments/federation-load/load.py` (oha 1.14.0, Postgres 16, OpenFGA 1.22.1, a release build,
4 CPUs shared by everything) ran ten bars that were written before the first run. They were run
against the federated-storage company at 51bd075 and again after the fixes in
D01M8X0H9P09W6332VHGZZ5RQXN: 4 then 7 of 10 pass. Measured:
- `payments` p95 40.12 ms → 1.91 ms;
- a 60-child parent's 304 p95 680.57 ms → 1.47 ms;
- the slowest answer while Postgres was down 15.02 s (client timeouts) → 2.03 s (503 with
  `Retry-After`);
- the first 200 after Postgres returned 12.53 s → 0.29 s.

B5, B7 and B10 still fail as written. Diagnostics show bar flaws:
- B5's bar is relative to a B1 that got 21 times faster.
- B7's 100 sources were all read without error, but their data was 85 s old against a 10 s
  `maxStaleness`.
- B10's growth follows the records the soak adds. With 20 records rewritten, no server's RSS grew.

Details are in [the results](../experiments/federation-load/RESULTS.md).

Found along the way:
- **Migration 0006 was not applied.** It was missing from `MIGRATIONS`. The test
  `every_migration_file_is_applied_in_order` now compares the directory with the list.
- **The decision cache was off with Postgres,** so a read cost one OpenFGA check per entity
  (4.5 req/s at 303 services). It is now used inside the coherent-read fence (1,430 req/s).
- **Reads of a new snapshot each ran every check.** After a long soak, B8 and B9 failed at 5–8 s.
  Per-request timings and the server log showed eight readers repeating the same OpenFGA checks.
  A first guess, OpenFGA's 3 s request timeout, was refuted: setting it to 1 s made B8 worse
  (8.18 s against 5.45 s). Sharing each tuple's check among concurrent readers brought B8 to
  2.03 s and B9 to 0.29 s.
- **The snapshot loop read an unreachable store's version as 0.** It now waits and looks again.
  This is not measured on its own.

Mutation checks failed the new tests on the unfixed code:
- the coherent-read retry: a read built on a replaced snapshot is built again;
- the report ETag following a child publication;
- the shared decision claims: removing the claim fails two tests, and removing the wake-up hangs
  the waiters.

`scripts/federation-storage-acceptance.py` passed 26 of 26 cases, three of them new: a scoped
read token, a parent killed while its child is down, and a summary read. The authz suite and the
M2 and M3 acceptance scripts pass with the fenced cache.

## Path routes for the site's report (2026-12-03)

D01M8X6TNQA34YD06YRCKPH2WYX was verified from this checkout. `seikikaReport({ routing: "path" })`
builds a shell page per report address and one `data.json`. With the S4S snapshot from
`seikika report .seikika --tree --skip runner,github-actions --baseline .seikika/results.json -o web`
(7,949,965 bytes, 60 scorecards), the site build wrote 4,381 report pages of about 1.5 KB each.
That is 14,758,521 bytes under `dist/report/`, including the snapshot once. Before, the snapshot
was inlined in `/report/` and again in `/report-hosted/`. No route was skipped as unservable. The
`s4s` fixture gives 2,035 pages. `node --test npm/report-ui/scripts/report-paths.test.mjs` checks
four fixtures. Every route has a page whose URL is what `hrefTo` writes in path mode, and
`routeOfUrl` reads it back as the same route. `smoke.mjs` against that build checks the
following. A rail tab and a kind link change the path without reloading the page. Back returns.
The snapshot is requested once per visit. `/report/entity/<id>/` opens directly.
`/report/#catalog/<kind>` and `/report-hosted/#catalog/<kind>` land on `/report/catalog/<kind>/`.
The hash-mode offline bundle (`pnpm --filter @seikika/astro-report build`) and the hosted portal
smoke steps were unchanged and passed.

Limits: GitHub Pages' decoding of `%2F` was not tested, so a rule whose scorecard name contains a
slash gets no page. The current snapshots have none. Public docs still link to `/report/#…`. The
site connector's `links-resolve` resolves a root-relative link only to a content page, a public
file or a route in `site-routes.json`. A path-form report link would read as missing, while the
hash form forwards. The sitemap now lists every report page.

## Report rail, collections and the meta side (2026-12-03)

D01M8X97VNP9RWQ2N9CD8XBG9RP was checked from this checkout's Storybook build.
`node npm/report-ui/scripts/probe.mjs storybook-static` passed all 644 views: 161 stories at desktop
and mobile widths, in light and dark. Each view ran axe and its story contract. The contracts were
changed for the new rail and lists:
- the Assessments tab carries a count;
- `catalog/Campaign` lands on `campaigns`;
- a track, campaign, rubric or assessment links back to its own list ("All campaigns"), on its own
  side, and the list links to the same detail page;
- the other meta kinds link to the meta-catalog.

The first run found an axe contrast failure: status pills on the meta surface were translucent over
the tint. They now sit on the card color. `pnpm --filter @seikika/astro-report smoke`,
`federation.mjs` (the federation contract now goes through the one campaigns page, where each
child's campaign carries its source) and `federation-parity.mjs` passed. So did `pnpm check`,
`pnpm check:coupling`, `pnpm build`, `pnpm docs:build`, `cargo build`, and the report-ui node tests.

The first meta surface used the judged purple as a meta hue. [report-ux §7](./design/report-ux.md#7-standards-and-meta-standards)
rules that out, because a hue collides with the medals and with judged evidence. The surface is now
a double line on the tint, and `--color-meta` and `--color-meta-bg` equal muted and tint.
`node npm/design/scripts/check-tokens.mjs` passed. The ratchet first reported one regression:
`sdk-docs:@seikika/ui` lacked README reference sections for `CollectionView`, `ViewSwitch`,
`collection-view` and the `--meta` variables. With those added, `scripts/sdk-docs.mjs` reports
no gaps for the kit.

An independent Open Code Review of the staged change found one must-fix and five should-fixes. All
are fixed:
- a meta rubric's "View N runs" link carried two `?`;
- a scorecard search dropped `?view=grid` from the address;
- the meta-catalog counted every track and campaign but linked to the meta ones only; it now counts
  each list kind's items on their own side;
- a malformed path escape kept the report from mounting; `report-paths.test.mjs` now covers it;
- list pages kept the previous side's search text and layout key;
- the tracks and campaigns pages said there were none when every one was on the other side.

The OCR rules on `== null` and nested ternaries were left as they are, matching the surrounding code.

Not checked: screen-reader output of the meta rail labels beyond their accessible names, and the
grid layouts at widths between the probe's two.

## Federation threat model and exploits (2026-12-03)

[The federation threat model](design/federation-threat-model.md) maps six trust boundaries:
child to parent, parent to child, viewer to parent, runs down, org repositories, and state at
rest. It rates 24 threats by likelihood and impact. Four rated 6 or higher. Each was first shown
exploitable by a test that failed against the unpatched code, then patched until the test passed:

- **F1, read amplification.** The probe served a parent with one path source and sent
  conditional reads with oha 1.14.0 on 4 connections for 8 s, on a release build. A 14.3 MB
  child publication of 240,000 decision rows took the parent from 28,237 to 9.5 req/s (p50 0.13
  → 411 ms). After the patch: 36,216 req/s, p50 0.09 ms. The unit test counted three walks of
  the child on three conditional reads; it now counts none.
- **F2, grant replay.** A signed grant presented twice to `seikika run --parent-run … --grant …`
  in a child checkout ran a non-idempotent command twice. The second presentation is now
  refused as `already used`.
- **F3, credential exfiltration.** A served parent whose source named `token: SEIKIKA_PATS` sent
  `Authorization: Bearer alice=tbx_…` to a listener the test controlled. Validation and the
  fetch now refuse it.
- **F4, the parent's words.** A failing child's problem code put 1,048,668 bytes, including a
  phishing URL, into the source's `error`. A `seikika-token-expires` header of prose reached
  `tokenExpires`. Removing the token-expiry filter makes its test fail again (mutation check).

Reading the sinks found no exploit in four places:
- the report UI's links and text;
- the offline HTML's embedded JSON;
- git option handling;
- the audience checks on `/children/{key}` and summaries.

Sources: the OWASP Threat Modeling Project and cheat sheet, OWASP API Security Top 10 2023
(API4, API10), MITRE CWE-294, RFC 7519 §4.1.7 and Backstage's threat model. They were read
through search results and localized OWASP pages; the English OWASP pages were not fetched.
[Decision](decisions/D01M8XKPHC4GD3K6545AZ74WSGT.md)

## Rubrics reviewed like rules (2026-12-03)

`meta-rubric` was the only standard for rubrics, and it saturated: 6 of the 8 rubrics in Seikika for
Seikika were gold on it, and none had been judged. meta-scoring 0.6.0 adds the `rubric-quality`
rubric (seven criteria, each with guidance and a passing and a failing example) and the advisory
`review-rubric` card, wired through a new `assessesRubric` relation; decision
[D01M8XH5HSWCWZE1TZ53R3AHZA9](./decisions/D01M8XH5HSWCWZE1TZ53R3AHZA9.md). Seikika for Seikika
tracks both cards at gold in the campaign `sharpen-rubrics`. No Rust changed: freshness reads the
assessment's existing `rubricCurrent`.

One agent (claude-code) assessed all nine rubrics, after `seikika assess brief rubric:seikika/<name>
--portal .seikika --skip runner,github-actions`. Six failed, two were unsure and `writing-quality`
passed; the findings are summarised in
[scorecards-for-scorecards.md §6.1](./design/scorecards-for-scorecards.md#61-assessments-and-rubrics-are-standards-too-d80).
Two checks against the data changed verdicts before they were written: `scorecard-quality`'s
`actionable` was first judged redundant with `meta-rule`, but 16 of its 62 uses fail for reasons no
rule checks; and `testing-contract-quality`'s three always-pass criteria were read against two of
their assessments, whose passes cite negative controls. `rubric-quality`'s own assessment was
written by its author and is unsure on `fails-when-it-should`; every assessment here still needs an
independent `assessment-quality` review.

Ran, with the binary built from the working tree:
- `seikika validate .seikika` and `seikika validate packages/meta-scoring/tests`: 0 errors.
- `seikika test .seikika`: 192 passed, including two new expectations that pin every
  `review-rubric` rule both ways on four fixture rubrics (none, bronze, silver, gold).
- `seikika test packages/meta-scoring/tests`: 6 passed, including a clean rubric review at gold and
  a rubric-quality edit making one stale.
- `seikika assess check .seikika`: rubric-quality 9 fresh, 0 stale, 0 missing.
- `seikika report .seikika --skip runner,github-actions -o json`: `meta-rubric` gold for 7 of 9
  rubrics (`storybook-review-quality` and `writing-quality` bronze on `guided`); `review-rubric`
  none for six, silver for `rubric-quality`, `testing-contract-quality` and `writing-quality`. The
  new card, its rules and the `Rubric` review fields are gold on `meta-scorecard`, `meta-rule` and
  `meta-field`.
- `seikika skills check .seikika/writing-skill.json site-page:npm/site/src/content/docs/packages/meta-scoring.md`:
  every automated rule passed; the guide sections remain for manual review. The page's example
  command is the brief above.
- `pnpm --silent verify:package meta-scoring`: manifest, validate, fixtures (6 expectations) and
  site build passed; the browser step could not start because Playwright's chromium headless shell
  1255 is not installed here (only 1243 is).

## Kind display, the grid's column menu and the assessment page (2026-12-03)

Kinds now declare what readers see first (D01M8XGKQQY4MWEVQRZFPW3BR0E,
[kind-display.md](./design/kind-display.md)). All 31 non-meta kinds in Seikika for Seikika and the
kinds of four first-party packages declare a `display`. `seikika validate .seikika` reported 0
errors, `seikika test .seikika` passed 192, and `scripts/validate-parity.py` matched on 47 cases,
four of them new `display` cases. The AG Grid, MUI X, Backstage and Port comparison in that
document is secondary: it relies on earlier reading of their public docs and was not re-checked here.

Checks on the branch:
- **Storybook probe:** 162 stories × 4 views passed (648), including new contracts for a kind's
  cards and its grid's column menu and filter. The assessment contracts follow the new headings.
- **Other checks:** smoke, `federation.mjs`, `federation-parity.mjs`, `pnpm check`,
  `pnpm check:coupling`, the kit's node tests (16), `vue-tsc`, `cargo clippy` and
  `scripts/check-generated.sh` all passed.
- **`cargo test`:** everything passed except `confine::a_confined_connector_cannot_read_a_sibling`.
  That test can't pass in this container because it runs as root, which reads any process's
  environment.

An independent Open Code Review of each commit found one must-fix: the rail's arrow keys caught
keys typed in the new kinds filter. It also found these should-fixes:
- extension fields (`ci.coverage`) showed "—", because they are stored nested;
- an object field was accepted as a fact;
- "Edit filter…" focused a row in any grid on the page;
- the kit README described header-grip arrow keys that no longer exist.

All are fixed. The probe then caught a group row's count inside its button, which broke the
button's accessible name. It also caught a redacted fact shown as "not recorded"; that one is fixed
too. A redacted fact now shows its lock and who can see it on cards, in the grid and on the entity
page.

The probe and smoke contracts follow the redesign:
- the assessment headings and links are renamed;
- links are scoped to `#report-body`, because the rail now holds the same kind links and they are
  hidden on narrow screens;
- smoke waits for the first visible `h2`, because the kind-chip list and its heading are hidden on
  wide screens, where the rail lists the kinds.

Regenerating the fixtures surfaced two problems that were not from this branch:
- **Citations depended on what was checked out.** An assessment's bare file-name citation counted
  files in git-ignored nested checkouts (`examples/openfga-portal/checkout/AGENTS.md`), so
  `cites-everything` failed locally on two `sdlc-stage` assessments. Nested repositories are now
  skipped, and a unit test pins this.
- **The OpenFGA baseline predates anchor checks.** The workspace connector now checks `#anchor`
  links (#335), and upstream `docs/check/README.md` links to a missing `#ttu-rewrite-examples`.
  That example's baseline accepts the finding.

`s4s-assessments.json` stays at main's copy. The assessment reader-task stories open runs that are
no longer in the repository, such as the failed `seikika-authz` review and a stale same-assessor
review, and a regenerated copy loses them.

## A rubric for rubrics, and the meta-standards for tracks, campaigns and cost (2026-12-03)

D01M8XJEK8YFTC5R51AKQA6P33X was built and run on this repository. `assessment-quality` and
`review-assessment` are removed, together with 385 committed assessment reviews and six assessments
of the removed rules. `rubric-quality` and `review-rubric` replace them.

**The recursion stops after one step, as measured.** An independent agent briefed each of the eight
rubrics with `seikika assess brief` and wrote eight `rubric-quality` assessments, one of them of
`rubric-quality` itself. After writing, it re-ran the brief for `rubric-quality`: the subject hash
was unchanged (`a85b19b4d528`), and only unhashed facts moved (`assessments` 0 → 8). On two more runs,
`seikika assess check .seikika --skip runner,github-actions` reported
`rubric-quality: 8 fresh, 0 stale, 0 missing`, and no subject of another rubric went stale. The property is pinned by `model.rs` `assessing_a_rubric_leaves_its_hash_alone`: an assessment
of a rubric moves its unhashed counts, never the `hash` its subject is pinned to. Seven
rubrics fail a criterion and `writing-quality` passes. The verdicts and findings are in
[meta-standards.md §3.13](./design/meta-standards.md).

**Merged with #343 (D01M8XH5HSWCWZE1TZ53R3AHZA9), which built a seven-criterion `rubric-quality` in
parallel.** The merged rubric has six criteria. A second independent assessor re-checked the eight
rubrics, starting from both earlier assessments' verdicts. It changed seven verdicts, six of them
`stable-subject`, which now also fails when the hash misses what a criterion reads. `assess check`
reported 8 fresh, 0 stale, 0 missing twice, and the subject hash of `rubric-quality` was unchanged
by writing its own assessment (`517c61110f87`).

**Cost, measured as committed assessments × criteria.** Before the change, a full refresh of
`assessment-quality` cost 1,540 verdicts, more than the 1,168 of `rule-quality`, the rubric it
mostly reviewed. `rubric-quality` costs 32. `meta-rubric/within-budget` (400) flags `rule-quality`,
and so does `rubric-quality/right-grain`: two checks, one deterministic and one judged, reach the
same verdict.

**The ratchet accepted seven intended new findings** (`--update --accept meta-kind,meta-rubric,meta-scorecard`):
- `Product` has 53 non-computed fields against a budget of 30;
- `rule-quality` is over its verdict budget;
- the three acme reference-portal scorecards have no track. They are left as they are, because the
  reference portal's `expected/` outputs are byte-exact;
- `vs-backstage-capabilities` and `vs-backstage-security` hold 13 and 8 rules at one level, against
  a limit of 7.

`health-campaign` reads the date, so it is advisory. Advisory cards are kept out of
`.seikika/results.json` (`report.rs`, `advisory`), so a day passing can't make the baseline stale.

**Checks run:**

| Check | Result |
|---|---|
| `cargo build`, `cargo clippy --all-targets -- -D warnings` | Pass |
| `cargo test --no-fail-fast` | 640 passed, 1 failed: `seikika-api` `confine::a_confined_connector_cannot_read_a_sibling`, which cannot hold when the tests run as root (this container). The crate is untouched |
| `seikika validate .seikika` | Pass |
| `seikika test .seikika` | 199 passed, including 14 new meta-standards cases |
| `seikika test` on the ten example portals that include `meta-scoring`, and the starter | Pass (run by the delegate reviewer) |
| `python scripts/validate-parity.py` | 43 checks, 0 mismatches |
| `pnpm check:coupling` | 0 findings |
| `yamark format --check` on the touched YAML | Pass |
| `scripts/check-generated.sh` | Pass after `--write`; `STANDARD.md` was regenerated |

**Not checked:** the reference portal's `fga model test`, because there is no OpenFGA binary here.
Mise could not be installed (mise.run and github.com release downloads returned 403), so the tools
were installed with uv, npm and `go install` at the pinned versions instead.

An independent delegate review (Open Code Review rules, read-only) of the staged change found one
must-fix (the baseline, fixed by the update above) and three should-fixes:
- orphaned assessments: removed;
- a date-dependent fact in the baseline: not one, as above;
- routing for `assessment-quality` in the assessment queue and `seikika-connect`: kept on purpose as
  the opt-in the decision names.

It also found four nits, all fixed: a `days >= 0` guard on the campaign rules, one shared
rubric-hash helper, the `milestones` description, and a README note on the `track` parameter.

## Federation evolution: reorganizations, standards changes and rootless peers (2026-12-03)

`crates/seikika-org/src/evolve.rs` plans and steps through a change to an organization scenario.
After every step, `seikika_org::evaluate` (validation, derivation, vocabulary composition) checks
five invariants: valid, rooted, governed, two-versions and accepted.

**Reorganizations.** Over all 206 moves of a non-root portal under another portal it may join, in
the 16 organizations (`SEIKIKA_EVOLUTION_ALL=1 cargo test -p seikika-org --test evolution`):
- Naive: two owners acting on their own orphaned the portal in all 206. 32 also left errors in
  the final state: `namespace.breaking` 15, `namespace.clash` 9, `term.alias` 6, `schema` 2.
- Protocol (joint, then commit): 180 finished with every invariant holding in every state. 26
  stopped before an invalid state, on `namespace.breaking` (21), `namespace.clash` (11) and
  `schema` (2) only.
- An error is identified by its code, place, term and the portals it is about. A first count
  left out the portals, so a conflict that the moved team extended to one more portal looked
  like the one already there: that count was 189 finished and 17 stopped.
  A conflict that loses a portal is the one already there, smaller, so a move that shrinks a
  conflict is never blocked by it (a review found that the stricter identity first blocked one).

Building the planner found three things:
- A mirror of the moved portal alone, without its subtree, left its own term alias dangling.
- Dropping a declaration whose holder no longer composes the team silently lost the term's
  meaning at the root, with no error. The planner now moves the declaration to the new parent,
  and a test checks the root still reads settlement's `Book` as the shared `Ledger`.
- A parent of components (monorepo `web`) is left with nothing when its only component moves.

**Standards.** On version-skew:
- Changing `ci.minutes` from integer to string breaks the company's view in place, and the
  rollout stops before the first adoption (`namespace.breaking`).
- Renaming the field by expand, then contract keeps every state valid.
- Dropping the field while a rule reads it stops on `cel.field`.
- Tightening the `fast` rule in place drops ledger's levels unaccepted; rolled out, each owner
  accepts their own.

**Peers.** `crates/seikika-org/src/peers.rs` runs gossip rounds over the 16 organizations with
their roots removed. Five properties hold:
- convergence to each link component;
- discovery without federation over a one-sided link;
- departure, which needed tombstones: without them a dropped member came back from a
  neighbour's older roster;
- partition and heal;
- unchanged validity under re-rooting, except a component aggregator composed from below.

**Browser.** In the browser, `seikika_simulate` (wasm, 6.4 MB) planned the deep-hierarchy move in
225 ms. The site build checks the 9 presets in `examples/enterprise-federation/changes.yaml`
against their stories, as the Rust test does. Two stories were wrong when first written, and
both checks caught them:
- the in-place type change was already invalid;
- search-ranking keeps links of its own when search leaves.

Playwright screenshots in light, dark and phone width found no console errors and no horizontal
overflow. Sources: Raft's joint consensus (confirmed through secondary sources), SWIM, Matrix
state resolution, RFC 7033 and Fowler's Parallel Change, read through search results.
[Decision](decisions/D01M8Y6R88YM6RZX1SENZPMASMH.md)

## Standards graphs and the root assessment (2026-12-03)

D01M8Y571ZWW2ETYM027VJ8N5AX, [design/standards-graph.md](./design/standards-graph.md).

**Sources read** for the determinism grader and graph efficiency:
- GitHub Agentic Workflows: the deterministic-ops pattern page, and `pkg/cli/audit_agentic_analysis.go` for the rule-based `overkill_for_agentic` and `partially_reducible` findings. The docs site was read through its repository's sources.
- SlopSift's docs and rule index.
- TypeSafe's Jev announcement. It is secondary: the model isn't public.
- Open Code Review's rules, path map and delegate skill.
- promptfoo's deterministic assertions.

FrugalGPT is cited from memory.

**Measured:**

| What | Before | After |
|---|---|---|
| Verdicts to re-judge rules and scorecards | 1,148 (`rule-quality`) + 244 (`scorecard-quality`) | 366 (`scorecard-quality`, 6 criteria) |
| The portal's total refresh cost | about 1,700 verdicts | 685 (`meta-portal/within-budget` holds it to 1,000) |
| Rubric criteria a rule could decide, by the new grader | — | 1 (`sdlc-stage-quality/beyond-one-reference`, waived) |
| Root brief (`seikika assess brief portal:seikika`) | — | 7.4 KB, then 15.2 KB with tracks, rubric findings, waivers and campaigns; about 21 s |

**Four independent assessor runs**, two per round:
- the root assessment;
- `rubric-quality` on `portal-quality`.

Their verdicts, costs and the convergence are in design/standards-graph.md §5.3. In short:
- **The root's findings reproduced.** Both root rounds found the same three findings without seeing each other's verdicts: the charter's dissent goal has no scorecard, `sdlc-stage-quality` sits below its layer, and the `release.yml` waivers name no end condition.
- **Cost.** Each run cost about 100k to 130k tokens. The richer brief cut what the assessor read beyond it from about 40k characters to about 26k.
- **The rubric loop.** The rubric-for-rubrics loop on the new root rubric was stopped by rule after one revision. Its round-2 findings are listed in design/standards-graph.md §7.

**Fixed points, checked:**
- Writing the root assessment left `portal:seikika` fresh.
- After the rubric edit, both earlier assessments read as stale, not invalid (`assess check` exit 0).
- Unit tests pin that assessments and rubric text don't change the root hash, and that a waiver does.

**Checks run:**

| Check | Result |
|---|---|
| `cargo clippy --all-targets -- -D warnings` | Pass |
| `cargo test --workspace` | Pass, except `seikika-api` `confine::a_confined_connector_cannot_read_a_sibling`, which can't hold as root (this container); untouched |
| `seikika validate .seikika`, `seikika test .seikika` | Pass; 199 passed |
| `seikika report … --baseline .seikika/results.json` | No regressions |
| `pnpm verify:package meta-scoring` | Manifest, validate and fixtures pass. Site-build is blocked here because `federation-data.mjs` needs the `wasm32-unknown-unknown` target, which this container lacks |
| `seikika skills check` on `packages/meta-scoring.md` | Gold, no findings |
| `yamark format --check` on the touched YAML | Pass |

## Public pages on federation evolution (2026-12-03)

Two pages explain the federation evolution design to readers of the site:
- [Changing a federation safely](../npm/site/src/content/docs/concepts/federation-evolution.md) is the concept page.
- [Change without a coordinator](../npm/site/src/content/docs/philosophy/change-without-a-coordinator.md) is the philosophy page.

The evolution simulator is now linked from the sidebar and from the federation concept page; before this, only a button on `/federation/` led to it.

| Check | Result |
|---|---|
| `seikika skills check .seikika/writing-skill.json site-page:…` on both pages and `concepts/federation.md` | All six rules pass on each |
| `astro build`, then both pages at 390 px in Chromium | Built; no horizontal overflow, no console errors, headings in order |
| The accept flow the philosophy page names, on a scratch copy of `examples/repo-portal-starter` with `has-readme` tightened from 50 to 5000 words | `seikika report . --baseline results.json --update` exits 1 with one regression. Adding `--accept repo-hygiene` exits 0 and records it ("accepted 1 regression(s) in repo-hygiene"), and a later plain run exits 0 |

Limits on the sources: martinfowler.com and raft.github.io are blocked in this container, for both curl and WebFetch. The philosophy page's statements about Raft's joint consensus (section 6 of the paper), Paxos, SWIM, Parallel Change and RaftScope rest on the secondary sources recorded in [federation-evolution.md](design/federation-evolution.md#sources), not on a fresh read of the originals. The page presents its organizational analogies as a design choice, not as findings about organizations.

The design doc's summary table still said 23 moves added errors. It now says 32, which matches §4.2.

An independent review checked the pages against `evolve.rs`, the tests, the presets and the Vue components. It ran its own driver on the settle-under-company move, and I checked its two main claims against the simulator's trace data:
- The usual move does report errors: `term.alias` at payments, consumer and the company. The pages and §4.2 had said "no error".
- The commit edits two manifests, payments' and the company's. "Four owners" in the pages and in §4.2 and P2 had no test behind it.

The review also corrected four descriptions:
- The `cel.field` case is a test, not a simulator preset.
- Peers learn their whole mutual-link component, not only their direct links.
- Three of the five peer properties run on one organization each.
- RaftScope shows elections and log replication, not membership changes.

The simulator's outline styles are now described with their ✓, ✗ and ⌀ marks, not by colour alone. All of these are fixed.

## Entity view model in the core (2026-12-03)

D01M8YT5VTWYKZC6QMYJVC8XTW3, [entity-pages.md](./design/entity-pages.md) §7 step 1. The design was
prototyped first on the real `crate:seikika-api` snapshot (four tiers on one engine) and on nine
federated pages from the `seikika-org` scenarios (acquisition, version-skew, monorepo-components,
functional); §8.3 lists what that pressure test found.

**What was built.** `crates/seikika-api/src/view/`: owner, location and the next step per scorecard
(the report UI's `nextStep` rule, ported and unit-tested: unrun checks first, then failing rules at or
below the next level; `waived` passes, `skipped` and `unknown` never block).
`GET /v1/entities/{id}/view` and the MCP `entity_view` tool serve the whole view, built from the
caller-shaped entity and scores; the report embeds compact facts as `views`. The contract is
`entity-view.schema.json`, compiled into the binary. Child reports' `views` are validated before
they are merged, and a location is only ever an `http(s)` address.

**Measured on Seikika for Seikika.** 2,610 entities get view facts. The report grows from 503 KB to
533 KB gzipped (5.9%; 11.7% uncompressed). Owner, location and next steps cost about the same each.
`crate:seikika-api` now shows *Owner group:maintainers (portal owner)* and a *Source* link from the
new `repository` policy. GitHub Actions no longer show their publisher (`Swatinem`) as owner.

| Check | Result |
|---|---|
| `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings` | Pass |
| `cargo test --workspace --no-fail-fast` | Pass, skipping `confine::a_confined_connector_cannot_read_a_sibling`, which can't hold as root (this container) |
| `pnpm build`, `pnpm check:coupling`, report-ui `vue-tsc` | Pass |
| `seikika validate examples/reference-portal`, `seikika validate .seikika`, `seikika test .seikika` | Pass; 199 passed |
| `node npm/report-ui/scripts/federation-parity.mjs` | Pass (needs the CI tools on `PATH`; without `scorecard` the OpenSSF connector fails) |
| `scripts/security-smoke.py` | Pass |
| Ratchet `seikika report .seikika … --baseline .seikika/results.json` | No regressions; baseline updated |
| Schema: a view and its facts accepted, an unknown `next.state` rejected | Pass (`views_match_the_published_schema`) |

## Entity pages from the guide template (2026-12-03)

[entity-pages.md](./design/entity-pages.md) §7 step 2. The entity body is now laid out from the
core's `guide` page spec: *What is it?*, *How good is it?*, *How do I get it to good?*, *How does it
relate to the rest?*, *Where does it live?*, *What can I do with it?*, *Every field*.

**On Seikika for Seikika.** `crate:seikika-api` shows six sections (no actions target it). *How do I
get it to good?* lists *Rust crates: run Clippy clean, Tests pass and report again* first, then
*Crates, reviewed by agents · bronze needs: No open findings* with its fix text, from the core's
`views`. `action:Swatinem/rust-cache` drops the next-steps section (nothing blocks it) and says
under *Where does it live?* that no source reports a location and what would link it. No block
raised an error on either page.

`npm/report-ui/fixtures/s4s.json` was regenerated with the command in `scripts/fixtures.sh`, so the
Storybook probe renders the guide layout. `scripts/assessment-fixture.mjs` fails on the current
report (an assessment id with no entity), so `s4s-assessments.json` was left as it was.

## Light display keys (2026-12-03)

[entity-pages.md](./design/entity-pages.md) §7 step 3, §4.1. A kind's display now takes `template`,
`about`, `relations`, `questions` and `hide`. The core applies them to the template
(`seikika_model::page::resolve`); the report carries the result as the kind's `page` when a key changes
it, and `GET /v1/entities/{id}/view` always does.

**Fixtures.** Each key has a valid case in `crates/seikika-model/tests/display_keys.rs` and an
invalid one in `crates/seikika-model/tests/failing/display-*.yaml` (six files: inbound and outbound
relations are separate). The resolved page passes the page-spec schema.

**On Seikika for Seikika.** The Crate kind rewords two questions and labels four relations, including
the inbound `^assessesCrate` from the model's Assessment kind. `seikika display show Crate --resolved
--portal .seikika` marks each of those lines with `standards/crates.yaml#/kinds/0/display/…` and leaves
the template's lines bare. The `crate:seikika-model` page shows *What does this crate do?* and *What
does it build on, and what uses it?*, with edges reading *Used by ← crate:seikika-api* and *Mentioned in
← doc:…*; no block raised an error.

**Found while wiring it up.** The docs capture listed the CLI's nested command groups by hand, so the
new `display show` skill did not count towards `cli-skill` until `display` was added to the capture in
`.seikika/seikika.yaml`.

## Page specs and display expressions (2026-12-03)

[entity-pages.md](./design/entity-pages.md) §7 step 4. A kind's `display.page` now patches a
template's sections by id, and the `table` and `note` blocks read CEL display expressions over
`entity`, `view` and `row`, with `num`, `source` and `standing`. The `improve` and `map` templates
ship as YAML next to `guide`.

**Fixtures.** `crates/seikika-model/tests/display_keys.rs` resolves a page that adds, moves and
removes sections and checks the origin each change records. Twelve invalid cases in the model
crate's misconfigured-manifest corpus cover an unknown template, `after` target, removed section and
block, a block with two keys, a CEL syntax error, an unknown variable, `row` outside a table, an
undeclared field (in a page and in a tier 1 `about`), a table missing its parts and a literal `when`.
`crates/seikika-api/src/view/expressions.rs` tests a table's filter, sort, limit and links, a `when`
that hides, and an error kept to its block. `crates/seikika-cli/tests/display.rs` previews a
Repository with a new section as JSON, Markdown and HTML.

**On Seikika for Seikika.** The Crate kind adds *Where is the code hardest to change?* after
*How do I get it to good?*. `seikika display preview Crate --entity crate:seikika-derive --portal
.seikika --fixtures` printed that section with five functions, most complex first, and
`Pipeline::run` linked to `crates/seikika-derive/src/lib.rs#L185`. The live report evaluated
it for all 21 crates with no block errors. The Storybook probe passed the guide, improve and map
stories at both widths in light and dark, after one fix: `main-side` now stacks below 720 px,
because the map template's standings column was squeezed on phones.

**Found while wiring it up.** The ratchet flagged the first Markdown renderer and the page validator
as too long and too complex for `maintainer-crate`. Both are now one small function per block or
check. The local review found that a `sort` mixing numbers and text could make Rust's `sort_by`
panic (the order was not total), that `row` passed validation outside a table, that `when: false`
was ignored, and that the report's `view` variable lacked keys REST and MCP had. Each is fixed and
covered by a test or an invalid case.

## Extension contract v2 and display eject (2026-12-03)

[entity-pages.md](./design/entity-pages.md) §7 step 5 (D01M8YZ0QK5J44R9626NKAWVWNG). Version 2 of
the catalog extension contract adds a `block`, which a page spec places by its namespaced id, and a
`page`, which arranges a kind's sections through one native slot each while the host still draws
them. `seikika display eject KIND` prints the resolved page as a Vue component with those slots.

**Example, run in a built report.** `examples/catalog-ui-extensions/check.sh` passed. Its
GitHubApp fixture places `example/permission-list` (React) in a new *permissions* section, with a
`text` of `${entity.slug} asks for these permissions.`, and registers `example/app-page` (Vue), which
puts the sections in two columns. `catalog-extensions.mjs` opened `githubapp:renovate` and found the
block's evaluated text and its five permissions, each section in the slot of its own id, and no
section left unplaced. The registry tests cover a v2 block and page, and a page and a v1 layout on
one kind, which drop each other.

**Ejected page.** `seikika display eject Crate --portal .seikika` printed eight slots, from *what*
to *fields*. The output is committed as the `EntityEjected` story; a CLI test keeps the file equal
to what `eject` prints, and the Storybook probe found each of the crate's sections assigned to its
own slot, in order, at both widths in light and dark. Another CLI test ejects a Repository page with
a section added by `after` and one hidden, and checks the slots follow the resolved page.

**Text form.** `display preview -o md` and MCP `entity_view` print an extension block's `text`
parameter, evaluated by the core, in the block's place. A block without one appears as a
placeholder that names it.

**Found while wiring it up.** The example check failed before any v2 code ran: since the guide
template branch, the entity view read the registry through a helper that asks for the lazy module,
so a catalog listing loaded the detail components. CI does not run that check. The view now reads
the registry without asking, and the fix was merged forward from the guide template branch.

## Fix text on every example scorecard rule (2026-12-03)

Every scorecard rule in the example federations now says how to fix it. Rules must have fix text, because an entity page can't say how to improve without it. `meta-rule`'s `explains-fix` (at least five words naming what to change and where) enforces this for portals that include meta-scoring, and Seikika for Seikika has no failures. The examples had no such check, and 66 of their rules had no `fix`:
- 64 rules in 16 scenarios under [`examples/enterprise-federation/orgs/`](../examples/enterprise-federation/orgs/);
- 2 rules in [`examples/federated-storage/shared/catalog.yaml`](../examples/federated-storage/shared/catalog.yaml).

Each fix names the change and where it is made, in the scenario's own terms: the pipeline, repository, registry or GRC tool the rule's facts come from. The same rule copied across package versions keeps identical text, as in `inner-source`, `matrix` and `version-skew`. Checks, levels and names are unchanged. Parsing every file before and after and removing `fix` gives identical documents. Sixteen flow-style rules became block style, which is how Yamark lays out a mapping wider than 80 columns.

[`crates/seikika-org/tests/rule_fixes.rs`](../crates/seikika-org/tests/rule_fixes.rs) keeps it that way. It counts words the way `explains-fix` does, and has two checks:
- Every scenario is read with `Scenario::parse`, and the test checks the scorecards in each package's and each portal's manifest.
- Each federated-storage portal is loaded with `seikika_model::load::load`, which merges its includes. The test then checks the merged scorecards.

A failure names the scenario or portal, the package or portal, the scorecard, the rule and its word count. On the old `functional.yaml` and `shared/catalog.yaml` both tests failed and named every rule without a fix. The scenario summaries in `expected/` don't carry rule text, so none changed.

| Check | Result |
|---|---|
| `cargo test -p seikika-org` | Pass (37 tests, including the 3 new ones and `every_scenario_holds` against the unchanged `expected/`) |
| `cargo clippy -p seikika-org --all-targets -- -D warnings`, `cargo fmt -p seikika-org --check` | Pass |
| `cargo test -p seikika-cli --test org_full_stack` | Pass (8 tests) |
| `seikika validate` on each `examples/federated-storage` portal | Pass, 0 errors |
| `yamark format --check` on the 17 touched files and on every tracked YAML file | Pass |
| `scripts/check-generated.sh` | Blocked: the STANDARD.md step stops on `maintainer-openssf`, because `scorecard` isn't installed here, and `shellcheck`, `actionlint`, `osv-scanner` and `shfmt` are missing too. Its other steps were run by hand and pass: the maintained-Python roster, the four compiled skills, the CLI reference fingerprint and YAML formatting |
| Ratchet with the missing tools' connectors skipped (`--skip runner,github-actions,maintainer-openssf,maintainer-shell`) | No regressions. The only changes are unknown `actionlint-clean` outcomes and the skipped OpenSSF checks |
| `scripts/federation-storage-acceptance.py` | Not run: it needs OpenFGA and a PostgreSQL 16 server, and neither is in this container. CI doesn't run it |

## Federated entity pages (2026-12-03)

[entity-pages.md](./design/entity-pages.md) §7 step 6 (D01M8Z270N9Z9DDGHZ40NDTXJJ7). The core builds a
federated report per viewing portal from the `seikika-org` engine's output, with the v2 view keys,
and five new blocks in the `guide` template show them.

**Every scenario, every page.** `crates/seikika-api/tests/federated_pages.rs` evaluates the 16
scenarios in `examples/enterprise-federation/orgs/`. Their 26 parent views list 135 entities, and
each gets a page whose view facts match `entity-view.schema.json` and whose levels and rule
outcomes are in the scorecard definition they are read against. For every parent, and for each
child hidden from it in turn, the scenario is evaluated without that child
(`seikika_org::evaluate_visible`), and no `sources`, `findings`, `reported`, `results`,
`foreign`, page id or finding text names it. The check is structural: in acquisition, the
`design-system` scorecard shares its name with the hidden portal, so a text search for the bare
name would prove nothing; the finding-text check looks for the source paths through it. Further
tests show that counts and term meanings leave a hidden portal out, that each source shows the
version it runs, that an aliased record keeps its own fields and results, that a conflict shows on
its own entity only, and that the text form of Kumo's `dashboard`, seen from the CTO office, names
the steward, the alias, Kumo's own fields, the `term.steward` finding and the team that reports it.

**Rendered.** Storybook's *Pages/Federation* renders one page per level in §8.1 and all 152 pages
of the fixture, which adds three acquisition reports (commerce, ci-platform and a viewer without
design-system) to the parent views. The probe passed 7 stories at both widths in light and dark:
commerce's cards follow its `namespaces.order` (design, then ci); ci-platform's `focus` puts ci
first; the CTO office's `checkout-web` lists four sources that agree; Kumo's Workload shows its
alias, its facet and its finding; ui-kit's distinct Component shows the open `term.near` finding;
a viewer without design-system sees no element naming it; and every page renders with sections
and no block error.

**Found while building it.**
- Every federated page lacked next steps: the scorecard parsed from the engine's output had no
  `owner`, so parsing failed silently. 134 of the fixture's 152 pages now carry `next`.
- Two distinct terms can give the same entity id (holding-company's group view), so a page is keyed
  `@<qualifier>/<id>` there.
- The first render showed the portal header as JSON, because `portal` held an object; it is now the
  portal's title, as in a lone portal's report.

**Found by an independent review of the first candidate, and fixed.**
- Filtering hidden sources after the engine ran was not enough. The engine had counted them
  (version-skew's `namespace.skew` said "in 2 of 3 sources" with one hidden) and they shaped a
  term's meaning (divisional's Account stayed "distinct" with its other definition hidden). A
  finding's text named a hidden intermediate portal (deep-hierarchy's
  `consumer/payments/settlement` with payments hidden), and so did a page id
  (`@web/ui-kit/…` with web hidden). The engine now runs without the hidden portals, and the
  builder treats a source as visible only when every portal on its path is. A distinct term with
  one visible definition reads as that portal's own kind, since the viewer's own `terms` may still
  declare it distinct.
- Namespace cards took one definition from anywhere in the organization, so version-skew's cards
  named `ci@1` for sources running `ci@2` or `ci@3-draft`. Each card now reads the entity's own
  sources. A scorecard's definition was the first one seen, so storefront's gold was read against
  `ci@1`'s bronze and silver; another version now gets its own entry, titled with its levels,
  and sources are compared only when they run the same definition.
- Catalog aliases were ignored: the engine records an aliased record's own id (`ids`), and the
  builder reads the source by it.
- `entity.conflict` findings appeared on every entity of the term; conflicts now come from the
  view's `conflicts`, for their own entity.
- The collision sentence lacked its noun, and the text form now prints the sources' disagreements
  and agreement, and the team only where it isn't the owner.

## Default pages and federated pages in the product (2026-12-04)

**Conclusion.** A kind with no `display` now gets a useful page, and a root portal's
`seikika report --tree` now carries the federation keys that the scenario harness proved
(entity-pages.md §7, steps 7 and 8). The served portal still does not compose its sources.

**Tier 0, audited on this repository's portal.** 10 of the 41 kinds in `.seikika` have entities
but no `display.facts`. Before this change their pages featured nothing. All 10 now feature the
fields their scorecards read; for example, Kind features `fixtureEntities`, `tested`, `described`
and `ownFields`, and Campaign features `described`, `days`, `milestones` and `daysPastEnd`.
The pages were read in a browser before and after the change. These defaults changed as a result:
- facts with no value are named once;
- field and relation names read as words, by one rule in Rust, the kit and the report UI;
- a path with no link says which policy would link it;
- objects show as pairs and uniform record lists show as tables;
- the facts card names the common source once;
- owners drop the `group:` prefix.

**Federation, checked against the harness.** `tests/org_full_stack.rs` writes seven scenarios out
as checkouts, runs `report --tree --fixtures` and compares the root's pages with
`federated_overlay` over the in-memory evaluation. The first run differed only in namespace
versions: the CLI found packages only from included files below a `seikika-package.yaml`, while
the exported scenarios include packages as `{package: …}` entries, whose fragments are labelled
`name:file`. Reading the root manifest's package entries fixed this.

The deep-tree test then exposed the cost of a per-source copy. A chain of 150 portals that all
report one entity produced a 35 MB overlay, over the 16 MiB publication limit, and composing every
parent's view took about 170 s. The tree now composes the root's view only
(`seikika_derive::compose::compose_view`) and writes each page once with a per-source index. The same test
runs in about 1 s.

The composition engine moved from `seikika-org` to `seikika_derive::compose`. `seikika-org` is
unpublished, and `cargo package -p seikika-cli` refuses a dependency that has no version.
`seikika-org` re-exports the engine, so the scenarios still compose with the same code.

A child's entity page in the acquisition scenario's rendered report shows:
- the term's steward as owner;
- the CI namespace card with `ci 2.1.0`;
- the four reporting portals with their package versions;
- agreement on CI baseline;
- the `term.steward` finding.

**Checks run.**
- `cargo test` for `seikika-api`, `seikika-model` and `seikika-cli` (`org_full_stack`, `component_tree`).
- `pnpm build` and `pnpm check:ui`.
- The Storybook probe: 688 of 688 views.
- `catalog-extensions.mjs`.
- The report-ui `smoke.mjs` entity checks, with OpenFGA; its later package-guide step needs a fresh site build.


## Reserved kinds (2026-12-04)

Eight rounds of page mocks for the kinds Seikika ships led to
[reserved-kinds.md](./design/reserved-kinds.md) and four decisions (D01M91JBXQ58ZQ5ECCKPE4DJB9W,
D01M91JBYV2Z4TGTJ6YQ1XVXJ61, D01M91JBZYCJTWTDF6KFTVT5YPK, D01M91JC11SHN4M9K4K4T60AV3Q).
What was checked by hand before deciding:

| Question | Method | Finding |
|---|---|---|
| Can a portal extend a package's kind today? | Read `crates/seikika-model/src/extend.rs` and `validate.rs` | Yes, through namespaced `kindExtensions`; redeclaring is `xref.duplicate`, and nothing protects model kinds |
| Can an operator set display on a package's kind? | Read `manifest.rs` (`PortalDisplay`, `KindExtension.display`) | No: only `focus` and namespace order, and an extension's own facts |
| Which of `meta-scoring`'s 202 fields are opinions? | Classified every field of its 11 kinds by description | 28: review state over its own rubrics, text heuristics, and facts naming its own cards; 13 of them are computed in Rust by `describe portal` |
| Which portals declare a reserved name? | `grep` over every manifest | `Group`/`User` in five examples and `seikika init`'s catalog; `Portal` in federated-actions/org; `Assessment` in `.seikika/writing` |
| What org structures must `Group` hold? | Read the sixteen `examples/enterprise-federation/orgs` scenarios and `seikika-org`'s `Team` | a reporting parent, a type, and six interaction modes (collaboration, x-as-a-service, facilitating, dotted-line, reports-to, member) |
| Are actions entities? | Read `seikika-api/src/report.rs` and `report-ui/src/lib/meta-catalog.ts` | No: the report lists them and the UI invents `action:<portal>/<name>` ids |

The Team, User and Action pages were mocked on the reference portal's fixture snapshot
(`seikika report examples/reference-portal --fixtures -o web`), with its real groups, members,
ownership claims, levels and FGA relations.

### Building steps 1 and 2 (2026-12-04)

Checks run on the long-running branch after the core began declaring and feeding the model kinds:

| Check | Result |
|---|---|
| `cargo test --workspace` | All pass except `confine::tests::a_confined_connector_cannot_read_a_sibling`, which fails the same way on the unchanged base in this cloud container |
| `cargo clippy --all-targets -- -D warnings` | Clean |
| `seikika validate` on every manifest in the repository | 0 errors, apart from three files named `seikika.yaml` that are not manifests (an assessment and two comparison records), unchanged |
| Reference portal: `seikika validate`, `tools/validate.py`, `tools/reference.py --check`, `crates/seikika-derive/tests/reference.rs` | Pass; byte-for-byte outputs unchanged |
| `scripts/validate-parity.py` | 47 checks, 0 mismatches |
| `seikika test` on `.seikika`, `packages/meta-scoring/tests`, the nested-monorepo runtime and the GitHub organization portal | 210, 6, 2 and 22 passed |
| S4S report against `.seikika/results.json` | No regression after `describe portal` left out the core's own declarations (first run: 402, 379 of them the reserved kinds' fields counted again in the two described examples) |

### Building step 4: Group and User (2026-12-04)

| Check | Result |
|---|---|
| Reference portal, `tools/reference.py --check` and `crates/seikika-derive/tests/reference.rs` | Pass. `authz/tuples.expected.json` is unchanged: the core's membership and ownership derivations reproduce the three hand-written emits exactly. `expected/entities.json` changes only by `githubTeam` → `externalIds` and `displayName` → `name`, regenerated after review |
| `seikika test examples/reference-portal` with `SEIKIKA_OPENFGA_BIN` | 23 assertions pass; `authz/model.fga.yaml`: tests 3/3, checks 16/16, list_objects 3/3 with no hand-written membership emits |
| `cargo test -p seikika-authz --test fga` | 6 passed |
| `scripts/validate-parity.py` | 50 checks, 0 mismatches, with three new cases (`reserved.bound` twice, `reserved.redeclared`) |
| `seikika validate` on the migrated portals | 0 errors: reference-portal, acme-live, federated-actions/gitlab-org, nested-monorepo, the six federated-storage portals, experiments/backstage-compare |
| `experiments/typescript-builder`: `npm run check` | Builder output equals the reference manifest (601 canonical lines), with the new `bind()` |
| `cargo test --workspace`, clippy | All pass except the same environmental `confine` test; clippy clean |
| S4S report against `.seikika/results.json` | No regression after splitting two functions that `short-functions` caught |

### Building steps 5 and 6: Action and the reserved-kind pages (2026-12-05)

| Check | Result |
|---|---|
| `seikika serve examples/reference-portal --fixtures`, then `seikika get action:acme/install-approved-app --as user:dave` | Returns the entity from `connector:seikika`, with `actsOn` → `kind:acme/Repository` |
| S4S `seikika report -o web`, opened in Chromium | Scorecard, Rule, Kind, Field, Portal, PortalConnector, Track, Campaign, Rubric and Action pages draw an `own` section through the page engine; `#scorecard/maintainer-crate` rewrites to `#entity/scorecard%3Aseikika%2Fmaintainer-crate`; no console errors |
| Reference portal `seikika report --fixtures -o web` | `group:payments` lists what it owns (Payments API, bronze), its subgroup and its member; `user:alice` lists her group and what it owns |
| `npm/report-ui/scripts/model-routes.test.mjs` | 2 passed: model pages are the one address; actions and older reports keep their routes |
| `vue-tsc --noEmit`, `node --test` in `npm/report-ui`, `pnpm check:coupling` | Pass |
| `cargo test --workspace --no-fail-fast`, clippy | All pass except the environmental `confine` test; `federation-pages.json` regenerated, adding only `pageTemplates.model`; clippy clean |
| `scripts/validate-parity.py`, reference portal `validate.py` and `reference.py --check` | 50 checks, 0 mismatches; pass |
| S4S report against `.seikika/results.json` | No regression after splitting `page::resolve` and `model::records`, which `short-functions` and `simple-functions` caught |
| Storybook fixtures | Not regenerated: they predate the `model` page, so the stories and the probe still exercise the dedicated views, as an older report does |

### Building step 3: seikika-meta-signals (2026-12-05)

| Check | Result |
|---|---|
| The tool against the old describer on `.seikika` and the two portals it describes | 293 signal values compared, 0 differences, no record missing |
| S4S `seikika report -o web` before and after the split | All 1185 `meta.*` values on 410 entities equal |
| S4S report against `.seikika/results.json` | No regression; `crate:seikika-meta-signals` and `connector:seikika/meta-signals` new at gold. The first run regressed 51 entities until S4S's fixtures moved the signals into `fixtures/meta-signals.ndjson`, and warned on every `portal` record until federation discovery left self-mapped `portal` records alone |
| `seikika report examples/github-org-federation/public.yaml --skip github-org -o web` (the pages path, without the GitHub API) | The organization's portal and rubrics carry their `meta.*` signals from the tool |
| `cargo test -p seikika-meta-signals` | Unit tests and three CLI tests that run the binary on a fixture portal |
| `seikika validate` and `seikika test` on `.seikika`, `packages/meta-scoring/tests` and the organization example | 0 errors; 210, 6 and 22 passed |
| `pnpm --silent verify:package meta-scoring` | Five stages pass, with `PLAYWRIGHT_CHROMIUM_EXECUTABLE` set to the container's Chromium |
| `cargo test --workspace --no-fail-fast`, clippy, `validate-parity.py`, `check:coupling`, `bats tests/shell` | All pass except the environmental `confine` test; clippy clean; 50 checks, 0 mismatches; 0 coupling findings |

### PR #361's CI: what the reserved kinds broke elsewhere (2026-12-05)

The reserved kinds add expressions, a connector and snapshots to every portal. Several checks failed
on that, each for its own reason.

| Check | Cause | Fix, and the result after it |
|---|---|---|
| `scale-gate` | Serial instructions +4.26%: Callgrind showed CEL parsing doubled (`parse_with_source_info` 62M → 118M) because `Pipeline::new` compiled every declared expression, the reserved kinds' maps included, on each recompute | Compile each expression on first use. Serial 744,555,314 (−0.97% against the baseline), parallel +1.32%: within tolerance |
| Pages `build` (smoke) | `seikika report --tree` loads each portal by its absolute path, so the core assessments connector got absolute globs, and the workspace connector matches globs against repo-relative paths: S4S published 0 assessments, 129 without `--tree` | The workspace connector makes an absolute glob under its root relative. The tree report has the same 129 assessments; a unit test covers it |
| `rust` (pre-edit replay) | The replay runs today's binary on pre-reserved-kind commits, whose `.seikika/writing` declares `Assessment` | The replay rewrites a historical checkout's reserved-kind declarations as today's portals write them (the relation becomes an extension). Passes against full history |
| `acceptance` (M5) | The org portal publishes again whenever a child changes; an action request spanning a publication gets `snapshot-not-ready` (503 with Retry-After) having done nothing | The script's REST helpers retry that answer. `scripts/m5-acceptance.sh` passes |
| `acceptance` (M2, M4) | M2 read `User.displayName`, which the reserved User kind calls `name`. M4 serves with real connectors, so the core describer also reports the portal's own kinds, fields and actions, which the fixture-derived oracle never had | M2 reads `name`. M4 leaves out the entities only the core connectors report, compares the rest byte for byte, and prints the diff when a file differs. M2, M3 and M4 pass against PostgreSQL 16; the service-catalog script needs Docker, which this session lacks, so only its `validate` and `test` steps ran (pass) |
| Pages `build` (`federation.mjs`) | Three causes. The served report was read at readiness, before the core describer's first snapshot. The synthesized `federation` connector's hash covered its clones directory, which differs between `report` and `serve`. The model-page redirect sent `#campaign/@alpha/zizmor`, a child's campaign, to an entity page the parent doesn't draw | The test waits for the served catalog to settle (about a second). The connector hash leaves the clones directory out. A child portal's entities keep their dedicated views, with a route test. `federation.mjs` passes, including the browser checks |
| `gitlab-acceptance` | Every served portal now runs `seikika-connector-runner`, which the GitLab job didn't build | Build the runner in the GitLab job |
| Workers Builds (PR preview) | Not this change: the preview build has failed on every PR from the branch `ccr-603ed88a-5e9byx` since #337, while PRs from its sibling branches and `main` passed. The log is on the Cloudflare dashboard, which this session can't read | `stage.sh` now stages `seikika-meta-signals`, which S4S's report runs. Every step of `build.sh` passes locally on the merged head with release binaries, and Workers Builds passed on `main` after the merge (`e88ff08a`) |
| `rust` (meta-source rehearsal, federation parity) | meta-scoring's `meta-signals` job ran `seikika-meta-signals` on its `portal` parameter, default `.`, but a runner job runs where Seikika runs: the repository root for `report .seikika`, the component directory (not its `.seikika`) under `--tree`. `meta_source.py` and the nested-monorepo tree report both found no manifest. The rehearsal's skipped lookup also still skipped `meta-catalog`, which the core `seikika` connector replaced | A package can write `${seikika:portal}`, the including portal's path as Seikika was given it, which the loader substitutes after the parameters; `portal` defaults to it, as the core describer's command does. The skip names `seikika`. `meta_source.py`, `federation-parity.mjs`, the nested-monorepo tree report, `federation.mjs` (browser checks included) and `verify:package meta-scoring` pass |
| `rust` (security smoke) | The smoke expected one refused connector without Landlock; every portal now has the core's two as well | It expects all three refused (required) or unconfined (best-effort). `security-smoke.py` passes; the rest of the `rust` job's steps after it pass locally |
| `rust` (rebellion smoke) | The workbench copies the CLI and the workspace connector into each trial project's `tools/`, and the copied CLI looks for connectors beside itself: the core describer's runner wasn't there. A local run passed only because `SEIKIKA_CONNECTORS_DIR` pointed at the build | Trial projects get the runner too, protected like the other inputs, and the hearing allows it. `smoke.py` passes with no `SEIKIKA_CONNECTORS_DIR`, and the workbench's 47 unit tests pass |

### Assessment trust, step 4: findings (2026-12-05)

Findings (D01M92BWVJ8GY2QDM4CWQ0H5RMR, [assessment-trust.md](design/assessment-trust.md) §5) were
run against this repository's own assessments and the package's test portal.

| Check | Result |
|---|---|
| `seikika assess findings .seikika --skip runner,github-actions` | 222 open findings in this repository's assessments: 91 `open`, 131 `stale` (their subjects changed since), none `due` or `orphaned`; every one resolves an owner |
| The same with `--changed-since origin/main` | Exit 0, nothing closed: adopting revisions in step 3 kept every finding's id |
| `crates/seikika-cli/tests/assess.rs` `a_finding_closes_only_by_a_fresh_pass` | In a git repository: a verdict flipped under the same `at` closes as `edited` and exits 1; a deleted assessment as `deleted`; a later passing assessment as `passed`; the brief writes `since` for the open finding |
| A waiver on `meta-finding` in a copy of `packages/meta-scoring/tests` | With `expires: 2099-01-01` the rule reads `waived`; with `2026-01-01` it fails again, so a finding is never accepted for good |
| `seikika test` on `.seikika` and `packages/meta-scoring/tests` | 218 and 9 passed |
| `seikika skills check '.seikika/writing-skill.json' 'site-page:npm/site/src/content/docs/operators/assessments.md'` | All six structural rules pass after the "Close a finding" section |
| The ratchet | Caught two gaps before the commit: the `assess-findings` skill's description had no trigger word, and no fixture finding carried `part`; both fixed, no regressions |

### Assessment trust, step 5: assessors and calibration (2026-12-05)

Calibration (D01M92BWVM0DGQ2WAM3F7CZGK53, [assessment-trust.md](design/assessment-trust.md) §6)
was run on a disposable portal and on this repository's fixtures.

| Check | Result |
|---|---|
| `seikika assess calibrate PORTAL --rubric thing-review --brief` on a copy of the CLI test's portal, with two cases (one expecting `fail`) | The brief lists both cases, the criterion, the rubric hash and a run template, and never the word `expected` |
| `seikika assess calibrate PORTAL` after two runs by `careful` (both right) and one by `generous` (passes everything) | `careful`: agreement 1.0, fail recall 1.0, stability 1.0, qualified. `generous`: agreement 0.385, fail recall 0.0, stability shown as "one run", not qualified. A run on an old rubric hash is listed as set aside, after the table |
| `crates/seikika-cli/tests/assess.rs` `an_assessor_qualifies_on_the_calibration_cases` | The same, then `assess check -o json` reports the assessment by `generous` with `assessorId` `generous` and `qualified: false` |
| `calibration.rs` unit tests (4) | Assessor ids; AC1 is 1.0 for perfect agreement and below 0.6 for an always-pass assessor; an assessor that repeats itself and finds the fails qualifies, a flaky one (fail recall 0.5) does not, and runs on another hash are set aside; a set with no expected fail or an unknown criterion reports both problems, a second case under a taken name is refused rather than merged, and a set with no cases says so. The OCR review of this step found the last two gaps |
| `seikika test .seikika` | 219 passed. The first run of the new test failed: `qualified-assessor` read `unknown`, not `pass`, under a rubric without calibration, because `assessorQualified` is null there. The check now treats a missing value as a pass |
| `seikika skills check '.seikika/writing-skill.json' 'site-page:npm/site/src/content/docs/operators/assessments.md'` | All six structural rules pass after the "Check whether an assessor can be trusted" section, whose sample output is the run above |

Not verified: whether real agents qualify on a real rubric. Step 6 adds the first calibrated rubric
in this repository.

### Assessment trust, step 6: a rubric for skills (2026-12-05)

`skill-quality` (D01M92J9CE7BXAQVSM820PZ8EY6, [assessment-trust.md](design/assessment-trust.md)
§6.3) was calibrated before any skill was reviewed with it.

| Check | Result |
|---|---|
| Nine cases in `.seikika/calibration/skill-quality/`, written before any run, with a pass and a fail for each criterion (five expected fails) | `seikika assess calibrate .seikika` reports no set problems |
| Two runs by fresh agents that were given only the calibration brief and told not to open the case files, as `claude-code#skill-quality-reviewer` | Agreement 1.0, fail recall 1.0, stability 1.0: qualified |
| What that measures | Less than it looks. Perfect agreement on nine short cases says the cases are easy, not that the assessor is good: they don't separate a careful reviewer from a lenient one. Borderline cases (a trigger that overlaps a sibling on one task; a step that works only from one directory) are the next addition. That the agents did not read the case files rests on their instructions, which is the convention §6.2 names |
| `crates/seikika-connector-workspace` `reads_a_focused_skill` | The new skill `hash` is 12 hex digits and changes when only `evals/evals.json` changes |
| `seikika test .seikika` | 220 passed, including `review-skill` on the fixtures: a gap-free current review at silver, one with a gap at bronze, an unreviewed skill `missing` |
| `python3 scripts/test-assessment-pr.py` | 8 tests pass with the `calibration` check and route |
| The same agents then reviewed four operator skills, with quotes | `assess-findings` passes all four criteria. `report` and `validate` fail `evals-discriminate`: neither has an `evals/evals.json`. `assess-calibrate`, written in step 5, fails `routes-precisely`: its description promises help "before adding cases or bars to a rubric's calibration", which its body never gives. The findings stay open for their owner; this change does not fix the skills it reviewed, so the reviews stay current |
| `seikika assess check .seikika --skip runner,github-actions` | Exit 0; the four reviews are fresh, quote what they cite, and carry `assessorId` `claude-code#skill-quality-reviewer` with `qualified: true`. The other 59 skills are `missing` |
| The disk filled during the build (the linker died with a bus error) | Clearing `target/debug/incremental` freed 19 GB; nothing in the working tree was truncated |
| `meta-assessment` on the four reviews | `report`'s review stopped at bronze: `cites-everything` and `cites-for-findings` listed two verdicts that quoted `SKILL.md` verbatim but whose reasons named no file, because `uncited` looked only at the reason. A verdict with quotes now counts as cited (unit test `a_quoted_verdict_is_cited_even_when_its_reason_names_no_file`); the review reaches gold |
| `scripts/check-generated.sh` after the commit | Failed on YAML formatting: it checks tracked files only, and the agents' four reviews and two runs were untracked when it passed before the commit. `yamark format` needed two passes on them to settle. A follow-up commit formats them; `assess check` and `assess calibrate` give the same results after it |
| `cargo test --workspace --no-fail-fast` | 784 passed, 1 failed: `confine::tests::a_confined_connector_cannot_read_a_sibling`, which needs a non-root user and fails in this root container on `main` too |
| `seikika validate examples/reference-portal`, `scripts/validate-parity.py`, the reference portal's `validate.py` and `reference.py --check` | 0 errors; 50 checks, 0 mismatches; 0 errors; 0 assertions failed. `fga` is not installed here, so `fga model test` did not run (nothing in `authz/` changed) |

## Languages from tokei (2026-12-05)

`seikika-connector-tokei` links the tokei 15.0.0 library without its `cli` feature; the
`languages` package maps its records to `Language` and `CodeUnit`, and Seikika for Seikika relates
them to its crates, connectors, npm manifests, standard packages and plugins with kind extensions
(D01M92F2SKX621PH8DS7DBGBWTM, [language-statistics.md](./design/language-statistics.md)).

| Check | Result |
|---|---|
| Parity with the tool: `tokei . --output json` (tokei 15.0.0, `cargo install tokei --version 15.0.0 --locked`) against `seikika connector drive --kinds language --config '{"root":"."}'` on this checkout | 29 languages with files: files, code, comments and blanks equal for all 29. Embedded blocks (the CLI's `children`, summarised) equal for all 14 languages that have them |
| Speed: the same drive with S4S's units | 0.6 s wall clock for 32 language records over the whole checkout (debug build) |
| `cargo test -p seikika-connector-tokei` | 7 tests: counts, excludes anchored at the root, embedded blocks, code share, units, `types`, unknown ids, config errors, capabilities |
| `seikika connector test --name tokei --portal packages/languages/tests` and `--portal .seikika` | 12 passed, 0 failed each: register, resync of both kinds with `snapshot_complete`, scoped refresh, `not_found`, idempotent refresh, cancel |
| `seikika test packages/languages/tests` | 8 passed over `tests/fixtures/tokei.ndjson`, which is the connector's own output for a sample monorepo (services, a library, docs, a vendored and a fixture directory excluded) |
| `seikika test .seikika` | 214 passed; four new cases cover every `Language` and `CodeUnit` field and both `s4s` extensions |
| Relations in `seikika report … -o web` | Package fixture: every `CodeUnit` → `Language` edge resolves both ways. S4S fixture: `crate:seikika-derive` has inbound `usedByCrate` from `language:rust` and `language:toml`, and `measuresCrate` from its code unit |
| `pnpm --silent verify:package languages` | manifest, validate, fixtures, site-build and browser stages pass (with `PLAYWRIGHT_CHROMIUM_EXECUTABLE` set to the container's Chromium, after `node npm/site/scripts/federation-data.mjs`, which needed `rustup target add wasm32-unknown-unknown`) |
| Connector guide journey (`checkConnectorGuides` from `npm/report-ui/scripts/connector-guides.mjs`) on `astro build` output | Passes with the tokei guide in the directory and sidebar |
| `seikika skills check .seikika/writing-skill.json` on the six new pages | gold on each |

Screenshots: `npm/site/public/connectors/screens/tokei.png` and
`npm/site/public/packages/screens/languages.png`, from the capture entries added to
`connector-captures.mjs` and `package-captures.mjs`, run alone so the other screenshots stay as
they were.

What tokei brought: `term_size` (RUSTSEC-2020-0163) and, at build time through `tera`,
`chrono-tz-build` (RUSTSEC-2026-0559), both informational unmaintained notices, ignored in
`osv-scanner.toml` with reasons; and `thiserror` 1.0.69 through `table_formatter`, waived on
`maintainer-dependency/one-version`. tokei 13.0.0 and 14.0.0 have the same unconditional
dependencies, so an older release would not avoid them.

Workers Builds (PR preview) failed on the first push (#376). `examples/cloudflare-containers/stage.sh`
copies a fixed list of binaries beside `seikika` and then runs the S4S report, which now starts
`seikika-connector-tokei`. Reproduced locally from a directory with only the listed binaries:
`error: connector tokei: cannot start seikika-connector-tokei` (exit 2). With the connector staged
the same command passes with no regressions. `scripts/self-portal.sh` builds it too.

## Skill-quality findings: evals for report and validate (2026-12-05)

The first `skill-quality` reviews left three findings open: `report` and `validate` had no evals, and
`assess-calibrate`'s description routed adding calibration to a body that never said how. Fresh
agents re-reviewed each change under the calibrated assessor id (`claude-code#skill-quality-reviewer`),
seeing only the brief, the skill and its siblings, not the earlier verdicts or the calibration cases.

| Check | Result |
|---|---|
| First re-review of the three skills | `report` passed every criterion. `validate` still failed `evals-discriminate`: an agent without the skill passes its evals, because `seikika test` already refuses to run while validation fails and `--help` gives the exit codes. `assess-calibrate` failed `routes-precisely`: "after a rubric's criteria are revised" overlapped `assess-impact`, and "can be trusted" overlapped `assess-check` |
| Changes after it | `validate` forbids deleting the rule, include or fixture an error names just to reach exit 0, with an eval for it. `assess-calibrate` hands rubric-edit impact and freshness to those two skills by name |
| Second re-review, by another fresh agent | Both pass every criterion. It broke a scratch copy of the reference portal to confirm `validate`'s exit codes (1 for a bad CEL field or fixture line, 2 for a missing include or invalid YAML), and ran a two-case calibration of its own to confirm `assess-calibrate`'s steps |
| `seikika assess check .seikika` | Exit 0; skill-quality 4 fresh, 0 stale |
| `seikika assess findings .seikika --changed-since origin/main` | All three findings closed as passed by a fresh assessment |
| `agentskills validate` on the three skills | Valid |

The reviewer noted one inaccuracy it did not fail: `validate`'s step 2 says most errors suggest a
fix, but the errors it produced named the problem without one. Both reviewers ran with more
connectors skipped (`surfaces`, `module-coupling`, `js-coverage`, `maintainer-openssf`,
`maintainer-shell`) because the worktree had no `node_modules` or Scorecard; none of them reports
facts about skills, and `assess check` confirms the subject hashes.

## Actions on the connector protocol (2026-12-05)

D01M93WWPNRQ4ZACJ7HX61CPY54. Executor protocol v1 is deleted; preview and run are connector commands.
The research behind it read Port Ocean (`a7cf416`), port-agent (`858f275`), the Airbyte protocol
(`79375c2`), crossplane-runtime (`1a3c847`), Terraform (`443ebd7`), the MCP specification
(`e1effa0`), the Language Server Protocol (`78d0093`), Backstage (`62ea43e`), Temporal's TypeScript
SDK (`57c7bb9`), the Kubernetes dry-run KEP and GitHub's REST description, cloned locally; the
decision's evidence table cites the files.

| Check | Result |
|---|---|
| `cargo test --workspace --no-fail-fast` | 85 of 86 test binaries pass. `seikika-api`'s `confine::tests::a_confined_connector_cannot_read_a_sibling` fails in this container (Landlock is available but does not stop the read here); `confine.rs` is unchanged. `a_released_lease_is_free_while_children_are_spawned` failed once under load and passes alone |
| `cargo clippy --workspace --all-targets -- -D warnings` | Clean |
| `cargo test -p seikika-connect-core --test probes` | 31 pass, 3 of them new: the `actions` probe previews with a plan, runs once, tracks a record and cancels it |
| `node extensions/connectors/sandbox/check-native.mjs target/debug/seikika` and `node npm/site/scripts/connector-sandbox-data.mjs` (offline) | Both report the failures `cards.json` lists for all ten cards; the new `acting` card passes 19/19, including the two action checks |
| `python tools/validate.py` (reference portal) | 43 messages, 0 errors, including a run without `run_id` rejected |
| `python tools/reference.py --check` | 0 assertions failed |
| `python scripts/validate-parity.py` | 50 checks, 0 mismatches, including a removed `in-image` executor whose error names the replacement |
| `npm run check` in `experiments/typescript-builder` | The builder output equals the reference manifest (591 lines) |
| `seikika skills check .seikika/writing-skill.json` on `reference/connector-protocol.md`, `reference/contracts.md`, `maintainers/index.md` | Gold. The new example lines on the protocol page validate against `connector-messages.schema.json` (Draft 2020-12, 8 of 8) |

Not verified: a real GitHub connector carrying out `install-approved-app` (the github connector's
actions are specified in `examples/reference-portal/actions/README.md`, not built); the Node,
Python and Go SDKs, which stay read-only.

## Connector protocols compared (2026-12-05)

Public pages under `npm/site/src/content/docs/compare/protocols/`: one grid and eight comparisons,
published to gather corrections. Each page carries a `.github/ISSUE_TEMPLATE/protocol-comparison.md`
link. Every cell cites lines at a pinned commit. The sources were cloned into a scratch directory
and only read; nothing from them was run.

| Protocol | Repository and commit | Version |
|---|---|---|
| Airbyte | `airbytehq/airbyte-protocol` `79375c2`, `airbytehq/airbyte` `128c721` | 0.19.0 (YAML says 0.3.2) |
| Singer | `singer-io/getting-started` `f795829`, `singer-python` `f9c3c18`, `singer-tools` `46dd535`, `meltano/hub` `6f59eda` | Spec 0.3.0 |
| Port Ocean | `port-labs/ocean` `a7cf416` | 0.66.0 |
| Backstage | `backstage/backstage` `19f610e` | 1.58.0-next.1 |
| Crossplane | `crossplane-runtime` `1a3c847`, `crossplane` `ced9af6`, `upjet` `9bbe68d`, `uptest` `5c8d996` | v2 main |
| Terraform | `hashicorp/terraform` `ae1d170` (v1.17.3), `go-plugin` `415e29b`, `terraform-plugin-testing` `820f18f`, `opentofu/registry` `8bee729` | Protocol 6.11 |
| MCP | `modelcontextprotocol/modelcontextprotocol` `e1effa0` | 2026-07-28 |
| LSP | `microsoft/language-server-protocol` `78d0093` | 3.18 |

| Check | Result |
|---|---|
| Every GitHub link on the nine pages, checked against the local clones and `git cat-file` | Each file exists at its commit and each line anchor is within the file. This checks that anchors exist, not that they support the claim |
| An independent review of the staged pages: at least 12 cells across 6 pages opened at their cited lines, and the grid compared with the detail pages | It found claims the cited lines did not support. All were fixed before commit: an unreleased version called shipped, Seikika's handling of unknown keys stated one-sided, the Ocean deletion guard overstated, the Crossplane timeout, MCP's subscription change, Ocean's counts and six citations |
| `seikika skills check .seikika/writing-skill.json` on the nine pages, `compare/index.md` and `reference/connector-protocol.md` | All six rules pass on each |
| `pnpm docs:build` | 3,574 pages built |
| Playwright, the "Fact-check this page with your agent" prompt on `/compare/protocols/` and `/compare/protocols/mcp/` at 1280 and 390 px | The copy button copies the two-sentence prompt as one line, without the `text wrap` meta; the block wraps with no page overflow |
| Playwright at 1280 and 390 px wide, `/compare/protocols/` and `/compare/protocols/mcp/` | No horizontal page overflow and no page errors |

Counts with limits. The Terraform Registry and the OpenTofu registry website are blocked here, so
the provider count (4,893) comes from the `opentofu/registry` Git tree. The Crossplane provider
count came from GitHub search, which cannot be pinned, so the page cites Upjet's own claim instead.
The LSP implementor lists are self-reported. MCP's registry count lives only in the live registry
and is not given. Airbyte's socket-mode speedup is Airbyte's own claim.

A trial of the fact-check prompt: a fresh agent was given the LSP page's two-sentence prompt, with the local source in place of the undeployed URL and no permission to push. It checked about 90 claims and wrote a patch: LSP claims stated as rules that are recommendations (crash restart, process-ID exit, channels, versioned edits), a meta-model claim the spec does not make, three weak citations, and three Seikika cells (per-kind versus connector-wide cursors, the explicit wire-major selector and open `capabilities`, `partial` at best). Each was confirmed at its cited lines and applied; the Seikika fixes apply to all eight pages. The agent said the prompt was enough to act on, and noted it does not mention this repository's own page check or review trailer.

Not run: the "Try both on the same input" evaluation on each page. Each one is labelled a proposal.

## Sandbox code editor (2026-12-05)

Chose CodeMirror 6 for the docs sandboxes (D01M949J9E8ZHE2Q9BGZ25S097S).

| What | Result |
|---|---|
| Bundle sizes, esbuild 0.28.2 minified, gzip -9, JavaScript and YAML | CodeMirror 6 (`basicSetup`, view 6.44.2) 173,752 B; Monaco 0.58.0 full package 1,209,379 B plus 27,901 B CSS and an editor worker (its `editor.api` ESM entry did not bundle through the package's exports); Ace 1.45.2 141,597 B; prism-code-editor 5.4.0 9,363 B |
| As built in `npm/site/dist` | Editor chunk 116,699 B gzipped; JavaScript language 32,250 B plus 8,757 B shared; YAML 5,070 B plus the same 8,757 B. Loaded after hydration on the workbench and playground pages only |
| Licenses (`package.json`) | CodeMirror, Monaco and prism-code-editor MIT; Ace BSD-3-Clause |
| Mobile | Monaco's README lists mobile browsers as not supported. CodeMirror's claim of touch and input-method support is from its documentation, not tested here beyond a 390 px Chromium viewport |
| Token contrast | The plain `--sl-color-<hue>` variables: 600 shades on light paper 5.4–6.6:1, 300 shades on dark ink 7.6–10.5:1. Starlight's `-high` variants failed (near-white on dark, too dark on light) |
| `PLAYWRIGHT_CHROMIUM_EXECUTABLE=/opt/pw-browsers/chromium node npm/report-ui/scripts/docs-simulators.mjs` | All 11 checks pass: typing, Tab indents and Escape-then-Tab reaches Run, an inline JavaScript syntax-error marker, the federation engine's problem as a gutter marker with its `at line 1 column N` tooltip, Reset clears both, axe-core (WCAG A/AA, serious and critical) in light and dark, and no overflow at 390 px. axe-core first flagged `.cm-scroller` as an unfocusable scroll area; `tabindex="0"` on the content fixed it |
| Not checked | Screen reader output, Firefox and Safari, real phone keyboards |
