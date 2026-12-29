# Internal obligations

Which problems need a repair, a decision or better evidence? Start with
[the initial inventory](baseline.json) at
[0f78081f](https://github.com/seikika/seikika/tree/0f78081f2620f5204a3055289d45324ca2ea7f37).
The maintainer team owns triage. The scorecard owner receives each rule outcome.
Keep the raw observations private because they can include local paths and findings.

## Reproduce the inventory

Use a clean checkout and matching binaries. Follow the [portal prerequisites](../README.md#run-it).
At the initial revision, run the inventory script from a checkout containing this change
against the three files collected at that revision. Keep all three inputs together.
The assessment and description formats lack a source revision, so matching counts
can catch some mixed runs but cannot authenticate them.

```sh
out=$(mktemp -d)
seikika describe portal .seikika > "$out/portal.ndjson"
seikika assess check .seikika --skip runner,github-actions -o json > "$out/check.json"
seikika report .seikika --skip runner,github-actions -o json > "$out/report.json"
python3 scripts/internal-obligations.py "$out/report.json" "$out/check.json" "$out/portal.ndjson" "$out/inventory.json"
python3 scripts/test-internal-obligations.py
```

Use `--previous path/to/earlier/inventory.json` on the Python inventory command
to compare each rubric and subject. A source change or disappearance is recorded
separately from the verdict. Inspect the actual findings before claiming a repair.
The SHA-256 values identify one capture. Later snapshots, dates and checkout state
can change the bytes.

## Read the results

There were 23,070 rule outcomes. Of these, 21,023 passed, 1,828 failed, 218 were
unknown and one had an active waiver. Another 2,584 card and subject assignments
were outside scope. A skipped assignment has no rule outcomes. This inventory uses
the CI ratchet boundary. It cannot establish current test, Clippy or live workflow
health. For those, run the full [report](../README.md#run-it) with the runner and
GitHub connectors. The first run also warned of one missing review language edge
for `language:pan`. Investigate the assignment before inferring coverage.

Each entry in `outstanding` names the subject, rule, owner, evidence and suggested
repair. Route the initial failures as follows. Each row counts rule outcomes, so
several can describe one underlying issue.

| First action | Outcomes | Next check |
| --- | ---: | --- |
| Review evidence | 1,032 | Inspect the current subject and criterion before closing any old finding. |
| Repair the implementation | 363 | Try the fix on the named entity and rescore it. |
| Improve the standard | 325 | Reproduce the defect on a failing case and preserve a passing control. |
| Repair an example | 106 | Check the reference or starter portal in its own scope. |
| Review governance | 2 | Read the journal and the root review with the responsible steward. |

The separate `reviews` list includes all 345 assessment subjects, five from the
example portals. Of 63 fresh assessments, 36 passed, 26 failed and one was unsure.
The 89 stale and 193 missing assessments cannot establish conformance.
Rule failures, assessment states and campaign shortfalls overlap. Never add them.

## Track whether we are learning

Compare the same scope across revisions. Start with local refresh work (745 criterion
verdicts), inherited work (36) and missing work (878). These counts measure questions,
not tokens or elapsed time. The 193 unassessed subjects contribute to missing work only.
A local override takes precedence even when stale. A change in source alone gives no
evidence of higher quality.

For each conversion to an executable check, record the original professional finding,
the failed example, the healthy control and the check that distinguishes them. Reopen
on a new counterexample. Count only conversions with reproduced outcomes. Use a
reviewed follow-up to credit a closure. Recurrence needs an observed closure followed
by a new failure. Agreement needs independent verdicts on the same subject version.
Neither can be inferred from a single inventory.

## Revisit a package decision

[The decision record](decisions.json) covers the eleven local reviews that
overlapped published judgments. Three passes duplicated package evidence. Five
other local reviews raised challenges that the current definitions, fixtures or
companion reviews address. Three challenges remain local. To read an original
review, run `git show REVISION:PRIOR_PATH` using the revision and path in the
record. Check its bytes against `priorSha256`. Compare the publisher's evidence
in [reviews.json](../../packages/meta-scoring/reviews.json) and the effective
subject and rubric before inheriting. A change to the bundle warrants another
comparison. Preserve any unresolved objection locally.

Run this from the repository root with the new inventory from above. The check
fails if a retired override still shadows the package, the evidence goes stale,
or a retained challenge disappears. Review a changed decision before adjusting
the expected source. A stale local challenge still requires investigation.

```sh
python3 - "$out/inventory.json" <<'PY'
import json, sys
from pathlib import Path

inventory = json.loads(Path(sys.argv[1]).read_text())
record = json.loads(Path(".seikika/obligations/decisions.json").read_text())
for decision in record["decisions"]:
    subject = decision["entity"]
    rubric = subject.split(":")[0] + "-quality"
    row, = [r for r in inventory["reviews"]
            if r["entity"] == subject and r["rubric"] == rubric]
    if decision["disposition"] == "inherit":
        if (row["origin"], row["state"], row.get("verdict")) != ("package", "fresh", "pass"):
            sys.exit(f"Check package evidence for {subject}")
    elif row["origin"] != "local":
        sys.exit(f"Missing local challenge for {subject}")
PY
```

The eight replacements move 48 criterion verdicts from local maintenance to
package reuse. This reduces local maintenance from 745 to 697 verdicts. Do not
credit those 48 as newly automated judgments or independently confirmed fixes.

## Decide what to improve

[The standards register](standards.json) updates the campaign, track and portal entries from
[f2c8c720](https://github.com/seikika/seikika/tree/f2c8c72047a5d18d7cc25f17a89437394d7a7027). It covers the
portal, 81 scorecards, 12 rubrics, eight tracks and 12 campaigns. Each of
the 381 rules belongs to its parent card. `open` lists nonpassing checks
on these definitions and their rules. Use the matching `outstanding` rows
for the exact evidence and repair. The example portals have their own scope.

- **Improve** means the named owner should reproduce the concern and try the
  repair. For unassessed subjects, start with the proposed `trial` and use the
  whole applicable quality rubric. For existing judgments, `retest` lists
  contested criteria and `priorSuggestion` gives one starting point from the
  original assessment. Read the other suggestions too. A stale suggestion is
  a hypothesis to test. Publish a new verdict only after checking the current
  subject, the relevant producer and a near miss.
- **Keep** means retain the current definition. Revisit it when its inputs,
  operating scope or decisions change, even if the hash stays fixed.
- **Ended** records a verified campaign closure. The original checks continue
  and historical failures stay visible. The steward owns changes to scope.

The register also leaves the following schema work with maintainers. Improve
all 174 fields flagged for descriptions by tracing the value to its producer
and distinguishing its unit and source from its siblings. Supply a typed
example or shape for each of the 13 shape failures. Recheck the 17 affected
kinds after those edits. Simplify `Skill.trialState` with controls for
conflicting trial results. Review the 53 stored fields of `Product` for a
split by source before adding more. The inventory supplies the complete list
of affected entities by filtering `meta-field` and `meta-kind` to internal rows.

To check for drift, rerun the inventory and tests above and compare the
definitions. The following check also rejects any rule that loses a paired
assertion. A changed hash calls for review of that entry.

```sh
seikika test .seikika
seikika test packages/meta-scoring/tests
python3 - "$out/portal.ndjson" <<'PY'
import json, sys
from pathlib import Path

entries = json.loads(Path(".seikika/obligations/standards.json").read_text())
expected = {key: item["hash"] for key, item in entries.items()}
seen = {}
for line in Path(sys.argv[1]).read_text().splitlines():
    row = json.loads(line)
    kind, data = row["kind"], row["data"]
    if kind == "rule":
        if not {"pass", "fail"}.issubset(data["testedOutcomes"]):
            sys.exit(f"Missing control for {data['scorecard']}/{data['name']}")
    if kind in {"portal", "scorecard", "rubric", "track", "campaign"}:
        key = kind + ":seikika" + ("" if kind == "portal" else "/" + data["name"])
        seen[key] = data["hash"]
if seen != expected:
    sys.exit(sorted(k for k in seen.keys() | expected.keys() if seen.get(k) != expected.get(k)))
PY
```

## Measure the change

The initial description showed 337 of 381 rules with both outcomes pinned.
[The portal tests](../tests/standards.test.yaml) now exercise both verdicts on
381. Seven rules needed new fixture outcomes. For example, the workflow with
an unscoped deploy job fails the token rule and the CI workflow with explicit
permissions passes. The synthetic inspect tool lacks a read-only hint and
fails where get passes. A passing test proves the encoded distinction only.
Level coverage and whether the distinction predicts a real defect are separate
questions. Five reworded guidance clauses now state the decision condition.
No criterion revision changed.

One historical example of judgment becoming executable is the local
`meta-rule` challenge in [the decision record](decisions.json). A file name
could make empty advice look actionable. The first
[package test](../../packages/meta-scoring/tests/tests/meta-standards.yaml)
rejects the vacuous and padded cases and accepts a concrete repair. That check
already shipped. Count the 44 new pairs here as regression coverage. Claim
no new automation of professional judgment from this change alone.

For each later run, compare the same subject and criterion, preserving the
finding ID and first observation. Use `seikika assess findings .seikika
--changed-since BASE` to audit closures. Record which repair was tried,
whether the same finding reappeared after a fresh pass and which regression
case guards it. Count independent disagreements only among pairs reviewed
against the same inputs and criterion revision. There is no measured
recurrence or independent agreement rate in this baseline.

### What still needs judgment

In this run every internal rule and rubric cleared its structural checks.
On `meta-scorecard`, 58 cards reached gold and 23 reached silver.
For each of the 21 cards with `exerciseLevels`, build a realistic subject
that reaches the indicated level and misses the next one, where applicable.
For the two comparison cards with `splitLevels`, first check whether the
measures belong to the same adopter decision. Separate unrelated decisions
before revisiting the levels. Moving a rule simply to hit seven would change
the award without establishing what it means.

The source comparison shows eight moves from local to package. The findings
audit against the inventory branch reported 11 closures, all by pass, and
294 findings still open. The 11 IDs match the original nonpassing criteria
of the five superseded reviews. These were publisher judgments accepted after
review of the changes. The three retained challenges remained stale at that comparison. Recheck
the claims about cosmetic suggestions, rubric overlap and missing hashes
before considering further reuse.

For campaigns, `liveShort` counts entities below target in the live report.
The self-description uses the committed snapshot. A zero with nonempty
`liveScope` is a prompt to verify scope, measurement freshness and continued
enforcement before closing. In particular, use the full CI evidence for
workflow health and verify that package defaults will stay closed on upgrade.
Do not silently turn an ended campaign into a new commitment.

Use the same inventory file to count changes in workload and distinguish
a source migration from a new judgment. Run this after passing `--previous`
to the inventory command. Keep the initial inventory as the comparator for
this comparison. Use the immediately preceding run for day-to-day triage.

```sh
python3 - "$out/inventory.json" <<'PY'
from collections import Counter
import json, sys
from pathlib import Path

now = json.loads(Path(sys.argv[1]).read_text())
base = json.loads(Path(".seikika/obligations/baseline.json").read_text())
delta = now["comparison"]
if (delta["previousRevision"] != base["revision"]
        or set(now["summary"]["skippedConnectors"]) != set(base["skippedConnectors"])):
    sys.exit("Use the initial revision and matching connector scope.")
for key in ("localRefreshVerdicts", "inheritedVerdicts", "missingVerdicts"):
    print(key, base[key], "->", now["summary"][key])
moves = Counter((r["before"][0], r["after"][0]) for r in delta["changes"])
for (before, after), count in sorted(moves.items()):
    print(before, "->", after, count)
PY
```

### Reassessment of the 59 stale internal reviews

The [register](standards.json) now records the 50 scorecards and nine rubrics
that were stale at [fbd6f6a0](https://github.com/seikika/seikika/tree/fbd6f6a0).
The scope excludes missing assessments, example portals and reviews of
individual crates and lifecycle stages. Reproduce it by comparing the two
quality queues at that revision with the same subjects at this revision.
Use the latest assessment for the reasons, suggested repairs and original
finding dates.

| Review | Subjects | Criteria passed | Findings closed by pass | Still open |
| --- | ---: | ---: | ---: | ---: |
| Scorecard quality | 50 | 158 | 21 | 142 |
| Rubric quality | 9 | 36 | 8 | 18 |

Only `maintainer-openssf`, `review-testing` and `crate-design` pass all six
criteria. A current assessment can record a failure. For example, requiring
a rubric pin closes the freshness gap on crate reviews. A reviewer can
still cite a real file unrelated to the verdict. The connector can check
that the citation resolves. A reviewer must judge relevance.

The [portal tests](../tests/standards.test.yaml) reject missing review
pins, empty stage lists, duplicate and aliased references, a hostless
schema ID and punctuation in place of help or a title. Run
`node --test scripts/sdk-docs.test.mjs` to check the SDK producer with
punctuation and Japanese text. The declaration count cannot establish
whether a caller will understand the documentation.

#### Recheck the first 50 findings on 2026-12-18

The comparison starts at [66b9a31f](https://github.com/seikika/seikika/tree/66b9a31f).
Count once per subject and criterion. These 50 findings span 19 scorecards
and three rubrics. The replay below has a different denominator. It samples
one shortcut on each of 50 scorecards, including cards outside this triage.

| Priority | Findings | Closed by pass | Open |
| --- | ---: | ---: | ---: |
| A. Review integrity | 11 | 4 | 7 |
| A. Scanner exceptions | 8 | 3 | 5 |
| B. Security and supply chain | 14 | 11 | 3 |
| B. Test execution | 17 | 3 | 14 |

Read the [current reviews](../assessments/scorecard-quality/scorecard/seikika/)
and the [rubric reviews](../assessments/rubric-quality/rubric/seikika/) for
the criterion, original date and next trial. Six scorecards now pass every
criterion. The other nine reassessments retain open findings. The remaining
subjects in this group still have the original evidence against them.

The [workspace tests](../../crates/seikika-connector-workspace/tests/evidence.rs)
check repository policy separately from the shared packages. A consumer that
installs only a package does not inherit this protection. Run
`cargo test --locked -p seikika-connector-workspace --test evidence`.
When changing a policy, explain the reason in the review and test a rejected
alternative. In particular, show the previous and proposed rollup ranks before
removing any constituent. For each write grant name the job, operation and
scope it needs. Review the exit condition of each advisory exception when the
RustSec snapshot changes.

The five tests also protect Ruff and ShellCheck configuration. Independent
review found that a nested directory escaped the first shell inventory and
that Ruff could discover a second configuration. The guard now uses the
package's Git pathspecs and the Ruff command selects the root configuration.

Use these acceptance tests for the remaining work.

- **Review integrity.** For scorecards, crates and stages, substitute a real
  but unrelated citation. Have another reviewer identify the observation
  that supports each verdict and try the suggested repair. Separate external
  links from resolved sources. For portal quality, keep campaign checks in
  rules, show child owners and sources, and invalidate judgment when the
  cited goals and rationales change.
- **Scanner exceptions.** The shell card still lacks suppression evidence.
  Bind the shell review to the relevant Bats suites and distinguish scripts,
  libraries and suites. Replay a behavior change against its negative case.
  For Vale, distinguish real inline code from prose hidden by backticks.
- **Supply chain.** Reject job-level overreach in the shared package,
  separate general syntax checks from security findings and verify the
  upstream Git object during action updates. For plugin descriptions, compare
  the stated capability with the installed commands. The form check cannot
  establish whether the description is useful.

#### Execution evidence follow-up

Starting at [4d0e24ec](https://github.com/seikika/seikika/tree/4d0e24ec),
we retried the 14 open execution findings above. Eight have a fresh pass.
Six remain open. The [contract checks](../../docs/design/correctness-testing.md)
separate configured selection, actual runs and judgments of design.

| Subject | Closed on this pass | Still open |
| --- | --- | --- |
| Product security | Job and workflow selection | Required service and script results on the scored contract |
| Testing | Discovery of declared targets and modules | Skipped and missing cases across all suites |
| Testing rubric | Judgment and subject stability | None |
| Rust crates | Duplicate test bodies | A test of the primary behavior and evidence it detects a defect |
| Connectors | Vacuous assertions | Dynamic resync kinds and assessment of the operator decision |
| npm packages | Lockfile selection and publish intent | None |

The workspace comparison found 148 distinct Rust cases across ten contracts.
Two of those contracts also require their own mutation workflow. The CLI
exercises all 15 connector fixture examples. It checks observations in the
report data, including the difference between missing telemetry and zero.
An accurate observation can still lead to bad advice. Review that decision
against the guide before crediting its operator outcome.

For the negative controls, use a disposable copy. Run
`cargo test --locked --lib -p seikika-connect-core -p seikika-model --no-fail-fast -- entries::tests:: closing_only_the_first_advertised_kind`.
All seven cases passed. Change the repeated entry flag to false in
`crates/seikika-model/src/entries.rs` and remove the snapshot condition
from the success predicate in `crates/seikika-connect-core/src/conformance.rs`.
Repeat the command. Only `each_rule_keeps_where_it_was_written` and
`closing_only_the_first_advertised_kind_fails_the_second_exchange` failed.
These two controls give no credit to an unexamined crate.

#### Six execution controls

We tried the following controls on the six remaining findings. Each
counterexample has a local check or a cited review. The four scorecards
still have gaps beyond the subjects tested here. Keep the findings open
until their checks distinguish the remaining counterexamples.

* **Deployment defaults.** Read the advisory result in the
  `merge-readiness` job. Both the smoke step and the Rust verifier must
  finish for the same SHA, run and attempt. A partial rerun can leave
  this unknown. Inspect the matching checks before signing off a release.
  This pilot covers one of nine security contracts. An unaffected CI job
  may skip without producing release evidence.
* **Browser and release tests.** After building docs, an unmatched
  filter on `node npm/report-ui/scripts/docs-simulators.mjs` must fail.
  Removing the CLI reference case must also fail the full run.
  `pnpm --filter seikika-release-tools check` exercises a missing suite,
  an empty file, a skipped test and a TODO. It requires the upload
  recovery case even if the other two hosting tests pass. Deleting the
  slow registry read case in `publication.test.ts` still leaves a green run.
* **Principal behavior and defect detection.** In a disposable checkout
  run `cargo test --locked -p seikika-connector-runner`. In the runner's
  `src/main.rs`, restrict the registered resync list to its first kind.
  Restore the source and separately restrict the snapshot loop to its first
  kind. Run the suite after each edit. Both NDJSON parser tests still pass.
  The [crate review](../assessments/crate-design/crate/seikika-connector-runner.yaml)
  explains why parser coverage alone misses this risk.
* **Configured kinds.** In that trial, require one successful conformance
  exchange per configured kind. The integration test reports a missing
  team exchange in the first trial and a missing snapshot in the second.
  This exercises one configured runner. The connector scorecard still
  lacks exchange results for other configurations.
* **Operator advice.** In a disposable copy, change the Grafana example to
  recommend treating missing telemetry as zero. Keep the fixture unchanged.
  Its [review](../assessments/writing-quality/site-page/npm/site/src/content/docs/connectors/grafana/example.md.yaml)
  becomes stale. Reassessment fails task completion because absent samples
  establish no count. The connector card still checks guide availability.

#### Package walkthrough and CLI evidence

On 2026-12-19 we replayed all 24 package test portals. For each package
under review, start at its published overview. Check that the purpose fits
the task. Follow the parameter reference and compare the prerequisites,
include and settings with the manifest and the consumer in
`packages/<name>/tests/seikika.yaml`. From the same checkout, run
`pnpm verify:package <name>` and the commands in the worked example.
Find the named entity in the HTML report, check its values and failed rule
against the fixture, and try the proposed repair before recommending it.
Record a mismatch in the guide review even if the publication rule passes.

The publication check rejects an empty overview, a reference to a different
package and an example missing the fixture command or follow-up prose. It
cannot decide whether that prose gives correct advice. Replaying the examples
caught an absent `review-language:rust` entity and three outdated test counts.
The Rust result belongs to `language:rust`. For meta-scoring we also installed
the package in a clean starter. All 21 bundled reviews passed. Breaking a
local rule's repair instructions failed `explains-fix`. Restoring them left
local reviews and charter adoption with the consumer.

With the built CLI on PATH, run `cargo run --quiet --locked -p seikika-maintainer-facts --example execution -- user-contracts`. The
passing suite emitted 22 direct tool records and 13 command comparisons.
A wrapper that returned `{"wrong":1}` for `owner` with exit zero failed the
comparison and emitted no records. A skipped runner leaves these checks
unknown. The reference CLI task runs the suite separately in CI.

#### Replay the remaining shortcuts

[Challenge pairs](challenges.json) record one trial per remaining scorecard. The
`hard-to-game` verdict explains the edit and the repair. The following
diagnostic substitutes each pair of facts into the current CEL predicate
in a temporary portal. It expects rejection of the challenge and acceptance
of the repair. It leaves the normal regression suite unchanged.

The current replay has 49 repairs and **32 challenges still get credit**.
Retiring the command-mention rule removed one pair that gave credit to both
inputs. Its three review findings and the calibration skill's one finding
left the catalog with their subjects. None closed by a successful repair.
See the [routing trial](../../experiments/skill-routing/README.md).
The separate repository policy tests can reject a change even when a
shared predicate gives the same result. Conversely, rejecting a literal
assertion still leaves an irrelevant assertion about a helper unchallenged.
Expect a nonzero exit. Identical inputs are intentional when a producer
loses the distinction. A changed producer needs a new capture. A passing
challenge rejection covers just that shortcut. For instance, rejecting
`./app` alongside `app` cannot prove that two other names represent
independent deployments.

Use the portal description from the inventory commands above. Inspect the
predicate before replaying after a change to its input variables.

```sh
python3 - "$out/portal.ndjson" <<'PY'
import json, shutil, subprocess, sys, tempfile
from pathlib import Path

checks = {}
for line in Path(sys.argv[1]).read_text().splitlines():
    row = json.loads(line)
    if row["kind"] == "rule":
        data = row["data"]
        checks[data["scorecard"], data["name"]] = data["definition"]["check"]
pairs = json.loads(Path(".seikika/obligations/challenges.json").read_text())
tests = []
for card, pair in pairs.items():
    rule = pair["rule"]
    check = checks[card, rule]
    root = "cards" if card == "maintainer-repo" else "entity"
    for side in ("challenge", "repair"):
        facts = json.dumps(pair[side])
        assert root + "." in check, (card, rule)
        expr = check.replace(root + ".", facts + ".")
        tests.append({"name": f"{card} {rule} {side}",
                      "expect": expr if side == "repair" else f"!({expr})"})
with tempfile.TemporaryDirectory(dir=".") as temp:
    portal = Path(temp)
    shutil.copytree(".seikika", portal, dirs_exist_ok=True)
    (portal / "tests/standards.test.yaml").write_text(
        json.dumps({"name": "challenge", "assert": tests}))
    subprocess.run(["seikika", "test", temp], check=True)
PY
```

To test producer behavior, work in a scratch directory with the pinned
tools. Do not change the repository's actual suppressions.

- Run the offline OSV command from [the manifest](../seikika.yaml) against
  a copy of Cargo.lock. Without exceptions it emitted five results. Keeping
  just the IDs in osv-scanner.toml and restoring the full explanations both
  produced zero. Require a reason and check the stated condition for removal.
- Ruff with `--ignore-noqa` reported F401 for an unused import. Adding an
  unexplained per-file ignore in ruff.toml and deleting the import both
  produced clean SARIF. ShellCheck at warning severity likewise accepted
  an unexplained SC2034 disable as well as a real use of the variable.
- Compare the deployment link pattern in [the coupling check](../../scripts/check-coupling.mjs)
  with the literal demo URL and the same URL split just after the scheme.
  It misses the concatenation. Exercise the consumer against a second host.
- Run Vale with the README profile on “Retry in order to proceed.” It flags
  wordiness. Formatting just the three middle words as code hides the warning.
  “Retry to proceed” fixes the wording.

Keep the historical comparison thresholds until a new study has a registered
bar, matched tasks and correctness evidence. Changing a threshold after
seeing these results cannot establish what an adopter would experience.

## Track owner decisions on 2026-12-18

Maintainers verified the following closures under
[the governance decision](../../docs/decisions/D01MA3ME4T13K16QTKGZ26R80NN.md).
The live run at [ca8dc577](https://github.com/seikika/seikika/tree/ca8dc5775ad0ff08e0e6a17fd5517b6640df9909)
used the report command above. Every included entity met the target. No
included rule was unknown or waived. The skipped runner and GitHub history
affect other cards. CI security here measures offline workflow analysis.
The skills goal requires silver, so higher-level failures remain visible.

| Ended campaign | Met / eligible | Continuing scorecard |
| --- | ---: | --- |
| skill-silver | 73 / 73 | maintainer-skill |
| cli-skill-coverage | 63 / 63 | cli-skill |
| ci-security-gold | 33 / 33 | maintainer-ci-security |
| reduce-module-coupling | 47 / 47 | maintainer-module-coupling |
| maintainer-advisories-zero | 1 / 1 | maintainer-advisories |
| maintainer-openssf-ten | 10 / 10 | maintainer-openssf |
| maintainer-python-zero | 184 / 184 | maintainer-python |

The package campaigns originally had no dates. Their first includes were
[Python](https://github.com/seikika/seikika/commit/2d8f8d1a) on November 21,
[OpenSSF](https://github.com/seikika/seikika/commit/9c51976e) on November 22
and [advisories](https://github.com/seikika/seikika/commit/839aabe1) on
November 24, 2026. Adding those dates can restart baseline progress. The
original snapshots had zero of 11 Python files short, five of 11 OpenSSF
checks short and zero of one lockfile short. The local OpenSSF selection
[excludes Vulnerabilities](../../docs/design/openssf-template.md) because
an unavailable service could produce a misleading ten. The advisory result
uses the pinned offline snapshot and documented exceptions.

The five remaining goals keep their original subjects and thresholds.
Review standard coverage now ends March 27, 2027, 120 days after its start.
Use the halfway checkpoints to inspect remaining gaps. No historical
milestone was added to an ended goal.

For review scope, apply the [project checklist](../../.opencodereview/rules/maintained-languages.md)
according to the file's use. The tokei edge for `language:pan` comes from
[a Helm template](../../examples/infrastructure/stacks/regional-edge/templates/configmap.tpl).
Review its rendered YAML under the template checklist. The missing language
edge remains a classification limitation. Do not count it as reviewed Pan code.

The [hearing policy](../../docs/design/standard-rebellion.md) separates
observed cases from confidential feedback. No case or survey was created.
