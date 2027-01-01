# Repository onboarding

On Next, [Check repository onboarding](https://seikika.com/next/packages/repo-adoption/).
After release, [Check repository onboarding](https://seikika.com/packages/repo-adoption/) on Stable.
This advisory scorecard uses existing catalog and assessment records without an extra job or account.

**Start with the first unmet level.** Each rule has a repair in the report.
All rules through a level must pass. A large service cannot earn enough
points to cancel an unchecked worker.

| Level | Evidence | What to do next |
| --- | --- | --- |
| None | Inventory or a tested repository standard is missing | Run from the checkout root. Give a real concern a scorecard and an asserted fixture. |
| Bronze | At least one detected language and a tested non-model scorecard with fixture results | Address the programming file gaps, inspect connector fixtures, check the standards themselves and record a review. |
| Silver | The measured checks pass and a named reviewer has supplied current, quoted findings | Resolve each open review criterion. A recorded failure or uncertainty earns no credit for that decision. |
| Gold | All five review decisions pass and every enrolled subject has a known result on each assigned check | Recheck whenever the evidence changes. |

## Try it in a trusted repository

Use the Seikika CLI and its runner and assessments connectors from the
same source revision as this package. Keep the tools required by your
existing portal on PATH. Run from the root of a checkout with an existing
`.seikika/seikika.yaml`. The report runs the portal's configured jobs.

```sh
seikika vendor /path/to/seikika/packages/repo-adoption --portal .seikika
```

Merge these entries into the manifest. Keep existing profiles. Set
`portalName` to the exact `portal.name`, here `repo`. Language records
carry no portal key, so the package needs this association. A typo leaves
the local inventory step open. Omitting the languages section makes the
language mapping invalid. If your portal also describes other portals, set
`reviewScope` to a CEL predicate such as `entity.portal == 'repo'` so only
the local installation is assessed. This also scopes the assessment brief.
Run the checklist separately at the other roots.

```yaml
languages: {}
include:
  - package: packages/repo-adoption
    with: {portalName: repo, owner: group:maintainers}
```

```sh
seikika validate .seikika
seikika test .seikika
seikika report .seikika -o html --out onboarding.html
seikika report .seikika -o failures
seikika assess brief portal:repo --portal .seikika --rubric repo-adoption-review
```

Open **Repository onboarding** in the report. Follow the brief's file path
under `.seikika/assessments`. Quote repository evidence for each verdict. Repeating the same explanation
or the same single excerpt across every decision leaves the review incomplete.
Name the affected path and suggest a fix for each failure or uncertainty.
Run `seikika assess check .seikika` and repeat the report. Replace `repo`
in the brief command if your portal has another name.

## Read the evidence

- **Standards for standards.** Start with [meta-scoring](https://seikika.com/packages/meta-scoring/)
  and its matching `seikika-meta-signals` executable. The checklist accepts
  equivalent evidence. Both Rule and Scorecard need a card with a rule
  demonstrating pass and fail on fixtures. Check meta-scoring's own
  ratchets before adding it. This package's advisory setting applies only
  to `repo-adoption`.
- **Assigned files.** Follow the example path with
  `seikika resolve PATH --portal .seikika`. Assign an applicable scorecard
  through the language profile or dialect. The rule counts programming
  files in scope and flags unknown counts. A documentation-only checkout
  can pass with detected prose and a tested documentation standard.
- **Replayable inputs.** Inspect the named connector for unmapped records
  and missing examples. Retain a representative record for each declared
  kind. This checks declarations outside the injected core. It cannot
  establish that a remote job ran or that a mapping preserves meaning.
- **Execution coverage.** Enroll at least one scorecard. For example, add
  `expectedInventories: {hygiene: languages.json}` under `portal` for a
  scorecard named `hygiene`. In `languages.json` beside the manifest, list
  the IDs you expect, such as `{"subjects":["language:rust"]}`. Derive
  membership independently of the connector. Inspect `coverage` in the JSON
  report for missing and skipped subjects, unknown results or an unreadable
  inventory. A failing check ran. A waiver cannot replace an absent row.
  This step covers only the enrolled subjects. Keep reviewing scope across
  every component. Each test fixture set uses its own observed scores.
- **Current assessment.** The subject is the portal graph. The check reads
  the subject hash, rubric validation, attribution, quote and citation
  checks and suggestions. Another rubric's approval cannot substitute.
  The reviewer remains responsible for the truth of each claim.

## Review a monorepo

Compare tracked files, workspace members, independent portals and exclusions
before looking at the passing services. Run the checklist at each independent
portal's own root. Use component paths to distinguish identical portal names.
A parent report alone cannot certify its children. For a single shared
portal, cover all members in its one review. For example, a Rust service
and a TypeScript app might both have profiles while CI evaluates only Rust.
Record a scope failure until the app has a completed check.

| Review decision | Evidence to quote |
| --- | --- |
| Component coverage | For each maintained language in each component, link resolved assignments to evaluated paths at the same revision. Use [capability coverage](https://seikika.com/packages/capability-coverage/) or equivalent job results. Explain exclusions. |
| Connector reuse | Trace the facts needed by the decisions to their producers. Compare local scripts against built-ins, packages and existing SARIF, JUnit or NDJSON outputs. |
| Connector gaps | Where a fact is unavailable, extend or add a producer with a standalone command, owner, record contract, replay and missing-input test. If existing sources suffice, cite the mapping and pass. |
| Shared policy | Trace a shared threshold and invocation to their maintained sources. Consolidate copies. Explain intentional deviations. |
| Regression feedback | Replay a defect and healthy control, follow the finding to its owner, and show what happens when evidence disappears. A demonstrable advisory response is sufficient. |

Reopen on changes to membership, files, tooling, connector behavior,
exclusions, CI or policy. The graph hash omits many of these. A current
review establishes what the assessor observed at review time. Gold is
neither a continuous execution guarantee nor an assessment of cloud assets.

## Compatibility and verification

Pin this package and the CLI together. Version 0.1.0 uses the 0.17 reserved
records. Older readers may reject the extensions or lack evidence fields.
Treat changes to rule meaning, rubric criteria or required inputs as a new
review boundary. Revalidate, rerun the fixtures and inspect the score
difference before adopting an update.

From the Seikika source root run `seikika test packages/repo-adoption/tests`
and `python3 -B scripts/repo-adoption-trial.py`. The latter uses Git, Python
3.11+, the matching CLI and connectors, `seikika-facts` and
`seikika-meta-signals` on PATH. It writes temporary checkouts and synthetic
reviews. Never import those judgments into a real portal.

## Verify the ladder

Use the CLI built from this checkout with support for named fixture sets.
Older builds can silently read only the default fixtures. From the source root run

```sh
seikika validate packages/repo-adoption/tests
seikika test packages/repo-adoption/tests
seikika describe scorecards packages/repo-adoption/tests
```

Look for one bronze, one silver and one gold result in `fixtureLevels`.
All three use `portal:healthy`. The default inventory has a passing review.
The bronze set omits the assessment and reports Go instead of the expected Rust subject.
The silver set records uncertainty about
shared policy. Each has its own language records. The test suite selects its
directory with `fixtureSet: silver` or `fixtureSet: bronze`.

## Assurance for Gold

The assurance rule checks each declared inventory against Git and lists
rules missing adjacent fixture assertions. For a file scorecard, keep
the reviewed subjects and add a tracked scope in the same JSON file.

```json
{
  "subjects": ["file-size:src/main.rs"],
  "tracked": {
    "prefix": "file-size:",
    "include": ["src/**/*.rs"],
    "exclude": ["src/generated/**"]
  }
}
```

Choose the scope independently of the connector. Patterns use Git glob
syntax relative to the portal directory (its parent for a directory
named `.seikika`). Git must be available with a nonempty matching index.
The report automatically enrolls newly tracked paths. It retains old
IDs until you review the change. Inspect `added` and `removed` under
`coverage` in local JSON. Review renames and retirements before updating
`subjects`. A scored addition still needs reconciliation before Gold.
A fixed list can establish execution coverage but cannot demonstrate
refresh. The current discovery option supports path-based subjects only.

For each listed numeric rule, inspect `boundary-fixtures` on the meta-rule
scorecard. Pin both adjacent decisions in passing tests. For example,
a limit of 500 lines needs a pass at 500 and a failure at 501. Re-run
`seikika test` and the local report with matching CLI and packages.

## Check an upgrade

Use Seikika 0.22.0 as the reference for this include.
Before changing the pin, compare `portalName` and which portal owns adoption.
Treat a change in accepted values, defaults or result meaning as a migration.
Keep the prior pin until you update the portal and verify the same inputs on both versions.

Run `seikika test packages/repo-adoption/tests` and inspect the 22 fixture checks.
This check covers Seikika portal names. Verify other provider versions separately.
Registration does not establish routine use. Verify the current repository and review evidence.
