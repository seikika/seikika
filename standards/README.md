# Who can rely on this standard?

A clause is short enough to share unchanged. A teammate inheriting the work needs to know **what someone could get wrong**. Start with the decision at risk. For example, a green backup job can coexist with an unusable restore. Ask the next on-call engineer to recover yesterday’s bytes. A link to a runbook cannot answer that question.

The goal is to turn professional judgment into executable knowledge. Keep the failed restore
as a test case. Try it beside a successful restore, check the recovered bytes and record the
conditions you tested. Ask the owner which other failures matter. Apply the same discipline
to the clause itself if a team can satisfy its wording while losing data.

We maintain professional standards as a small, versioned handbook in the repository. People can read the source in a review. A local reader and an agent get the same obligations, examples, limits, owners and related decisions. No portal account, remote service or generated website is required. The linked edition also includes the current maintainer portals. The [portable definition](../openclausespec/README.md) stays usable without the handbook.

For a bounded inspection plan, see [how we inspect changes and releases](../docs/design/assurance.md#how-to-inspect-the-work).
Run `python3 -B verification/guide inspect --phase sample` to see this week's work and its owners.

## Before changing the product

From the checkout root with Python 3.11+ and the project's PyYAML installed, use the affected path, including planned files. Read every match. Overlap is deliberate. When no guide matches, check the parent's instructions and ask the owner about applicability. Related reading carries no automatic obligation.

```sh
python3 -B verification/guide list coverage
python3 -B verification/guide find npm/report-ui/scripts/product.mjs --brief
python3 -B verification/guide show provisional
python3 -B verification/guide show provisional --json
python3 -B verification/guide check
python3 -B verification/guide build --out /tmp/standards.html
```

For a product change, start with [UX design](design-panel.guide.yaml). The [review walkthrough](../verification/product/design/README.md) connects the four observed report behaviors, Storybook readiness and the independent usability and delight ratings. Apply the same standard to this reader.

## Inventory before deep review

For any [broad review](broad-review.guide.yaml), give the reader a way to check what you considered **before** choosing the first deep dive. This includes reviews of crates, components, documents, connectors, benchmarks, screens and standards themselves.

1. **Show the population.** Cite an existing catalog, query at a pinned revision or report section. Name the unit, boundary, total, exclusions and gaps. Reuse the source of truth.
2. **Make one shallow pass.** For every item, record comparable observations relevant to the question. Examples include user impact, frequency of use, recent failures, stale evidence or missing examples. Show unknowns explicitly. A cheap indicator helps select work. It cannot settle the quality judgment.
3. **Explain the order.** Point to the evidence for the first choice, compare it with a plausible alternative and name what remains. Preserve this decision in the review before starting deeper investigation. If the data cannot support a choice, investigate the gap first.
4. **Keep conclusions in scope.** Distinguish items screened from those examined in depth. For a request about one known defect, start with the defect. Build the inventory before extending conclusions to the wider population.

For example, a [page inventory](../docs/design/page-inventory.md) gives each destination the same five checks. A group with no direct examples might warrant the first walkthrough, even if another group has more screens. Look for other browser coverage before deciding which task is actually untested.

## Where metadata belongs

Apply the [metadata placement standard](metadata-placement.guide.yaml) to **every format** whenever you add, change or move a fact, even if the path has no matching guide. Start with the file a maintainer already edits. Ask what would happen if they copied, renamed or removed it.

1. **Derive what already exists.** Read a version from the package manifest or a path from the router. Generate indexes from those facts.
2. **Reuse familiar syntax.** Consider existing Markdown frontmatter, JSDoc in TypeScript or a Vue script block, language attributes and native manifest fields. Confirm the actual parser and publishing pipeline preserve the value.
3. **Fill a real gap.** When existing fields cannot express the intent, propose a small extension with an example and a way to read it. The [page inventory](../docs/design/page-inventory.md) derives routes and uses JSDoc for the audience and task.
4. **Justify a separate source.** An immutable upstream project still owns its labels. Read them from the source. A federation may need to store its own distinct classification externally. Explain the constraint in the existing review, choose one authority for each fact and show what happens when the target moves or disappears. Keep independent review evidence tied to the revision it evaluated.

This standard applies to itself. The [portable clause](metadata-placement.yaml) must remain readable by a parser that accepts exactly six fields. The [contract](metadata-placement.contract.yaml) defines versioned observations and the handbook supplies local routing and examples. The handbook checks their references and exercises the examples. No extra per-file index needs manual maintenance.

## Which decision are you making?

A crate reports 90 executed lines out of 100. The [report guide](rust-line-report.guide.yaml) asks whether the measurement covers the expected files. A complete report passes that check. The [execution guide](rust-line-coverage.guide.yaml) asks whether any lines were missed. Ten missed lines fail that target. Both use the [same evidence contract](rust-coverage.contract.yaml). If one file was missing from the export, first reconcile the source roster. An incomplete report cannot establish either result.

| To decide | Start here | Who decides |
| --- | --- | --- |
| What the shared obligation means | Read the clause, then the companion and the contract. Try the near miss. | The clause defines the comparison. Its owner reviews intent and disputed cases. |
| What this checkout enforces | Check [maintainer policy](../.seikika/STANDARD.md) and the relevant portal at the revision you will change. | The portal configuration and the operator’s selected gates govern that run. |
| Which requirements were explored earlier | Use the [foundation inventory](../verification/standards/inventory.tsv). Each trial guide identifies a proposed gate, reporting target or independent review. | The trial records an earlier design. Verify commands and thresholds against current policy before applying them. |
| Whether a particular subject meets the standard | Collect evidence for that revision, inspect the receipt and verify it. | Keep outstanding objections and independent assessments alongside the mechanical decision. |

### Reviewing a PostgreSQL change

Start with the [executable DBA and query review](../.seikika/postgres/README.md).
It covers the release history, mixed-version behavior, lock contention, workload
budgets and recovery drill. The two scorecards are local and advisory. An
unmeasured release remains unknown.

### Read the linked edition offline

From this trusted checkout, put the built `seikika` CLI and connectors on PATH as for the product checks. Use a new output directory.

```sh
python3 -B verification/guide portal --out /tmp/standards-library
```

Open `index.html` there. Choose **Where does branching become excessive?**, follow the crate scorecard under **Current portal rules**, then follow the related reading back to the guide. `policy.html` also lists the professional review questions, example decisions and campaign targets. For a machine reader, join each scorecard’s `reading` slugs in `policy.json` to the `slug` entries in `catalog.json`. Keep the portal name when citing a rule. A scoped portal can reuse a scorecard from the main one.

The [reading map](portal-links.yaml) links related topics. It grants no authority to enforce a trial clause or to reuse a score from a different subject. The compiler asks Seikika for fixture reports and preserves both the actual expressions and the fixture verdict. The main fixture can have an incomplete roster. The [release ledger](../docs/RELEASING.md#review-each-release) is verified separately against its release roster. Read their examples only as demonstrations. For current results run the [maintainer report](../.seikika/README.md). The standalone `build`, `find` and `show` commands need no portal.

## How we write and govern a standard

1. **Capture a decision where it first hurts.** Give the smallest portable obligation a stable identifier. Record why someone would choose differently, what breaks and how to recover. Keep local routing, tooling and review separate. Reuse an existing clause by path. Promote it intact when a second team needs the same meaning.
2. **Teach the judgment.** Write a worked success, a convincing near miss and an unresolved boundary. State the observations, decision and reason for each. Include the cheapest misleading substitute you would expect a rushed engineer to try. Ask a fresh reader to decide a changed case before telling them your answer. A filled template cannot prove clarity.
3. **Define what counts before choosing a tool.** Give the evidence its own versioned identifier. Define every field, unit, subject, collection procedure, insufficient proxy and condition for withholding an observation. Changing a field’s meaning needs a new identifier. Changing the required threshold changes the clause edition. A new producer has to survive the same counterexamples, even when its JSON is valid.
4. **Make the obligation findable before work begins.** Test a planned path, a neighboring path that must stay out and a path under multiple obligations. Let readers move from a decision to the original sources and the next owner. Test the actual generated page with a keyboard, at phone and desktop widths, and in print. Verify parity with machine output. Treat a reader's misinterpretation as evidence even with a clean build.
5. **Separate demonstrations, observations and professional judgment.** Keep the observed subject, contract, procedure, date and result together. Show missing or stale evidence. A launch checklist, a worked pass or an author note cannot grant approval. Use the [independent review process](../verification/product/review/README.md) when judgment matters. Keep dissent and the next action visible.
6. **Test durability.** Reopen when scope, ownership, access needs, provider, evidence meaning, reviewers or exceptions change. Recheck the new subject, retire obsolete guidance and record why a decision changed. Give a successor only the artifacts the team actually kept. Follow the [experience standard](../docs/design/benchmark-authoring.md) before claiming a preference. Report losses, ties and missing use.

## Apply this here first

The [publication clause](publication.yaml) governs its [own companion](publication.guide.yaml). The handbook check measures the completeness and executable examples of each adopted guide, including this one. A structural pass leaves professional usefulness open. Reviewers should use the six steps above on changes to this workflow itself. Keep the standards, implementation, examples and evidence together in the same change. Never silently convert a case that failed into a success by editing its expected result.

Start locally with the smallest useful subset. An unadopted six-field clause remains valid. Record the adoption boundary explicitly, so omission of a required guide cannot improve the result.

## Author and inspect

Start with the portable source. For a new standard in this checkout run `python3 -B verification/guide init my-rule path/to/clause.yaml`. The command creates drafts without overwriting work. Complete the two files and append the slug to [adopted.yaml](adopted.yaml). Drafts intentionally block publication. The adoption list must match all top-level `*.guide.yaml` files. The repository test independently checks the original pilots, the entire foundation inventory and every current product clause. Add a chapter and place the slug beside its peers. Reuse a contract when its evidence ID and meaning match. The reader shows only the fields the clause compares and hashes the full contract. A conflicting definition or field type blocks publication.

When adding a portal scorecard, update [portal-links.yaml](portal-links.yaml) and exercise the linked edition. Link the closest decision and describe any scope differences. For new concepts, write the companion first. The full product check builds the linked edition and rejects missing rule explanations, obsolete mappings, duplicate anchors and broken local links.

Paths are checkout-relative, exact or directory prefixes ending in a slash. The implementation, guide, contract and clause are always discoverable by their own path. A matched path suggests review. It does not authorize enforcement.

Inspect [the export contract](recovery.contract.yaml) independently of [the threshold](recovery.yaml). A field’s boolean or unsigned count type follows its comparison. Counts can use minimum or maximum bounds. Omit a fact when it is unknown. The reference reader checks the examples. The Rust verifier checks receipts. No content file may name a command to execute. The installed reader supplies the publication policy for other checkouts with `--root`.

For a working example, run the following from the repository root. Use fresh output paths. The subject contains a small trusted original and the selected backup. The demonstration adapters are for controlled local fixtures only.

```sh
mise -C verification run build
cli="$PWD/target/verification/debug/seikika-verify"
python3 -B verification/guide/test_guide.py "$cli"
dir=$(mktemp -d)
mkdir "$dir/export"
printf 'edition 2' > "$dir/export/original"
printf 'edition 1' > "$dir/export/backup"
"$cli" measure "$dir/export" --profile standards/recovery.contract.yaml --save "$dir/run.json" -- python3 -B verification/guide/recover.py copy
python3 -B - "$dir" <<'PY'
import datetime, hashlib, json, pathlib, sys
digest = hashlib.sha256(pathlib.Path('standards/recovery.yaml').read_bytes()).hexdigest()
row = dict(slug='recovery', date=datetime.date.today().isoformat(), subject='export', receipt='run.json', edition=digest)
(pathlib.Path(sys.argv[1]) / 'history.json').write_text(json.dumps([row]))
PY
VERIFY="$cli" python3 -B verification/guide build --history "$dir/history.json" --out "$dir/index.html"
```

The recovery page should show a failure. Change the backup and rebuild to a new output file without measuring again. The old observation becomes unknown. Collect a new receipt to decide the new case. A ledger is an explicit local trust choice. Paths are relative to its directory. Keep immutable snapshots and append observations to preserve history. Dates are operator notes. A profile here pins the field definitions and procedure, leaving tool identity and execution environment to the operator. A stale edition, subject or profile cannot supply a pass. For remote evidence use the [signed verification workflow](../verification/README.md) separately.

The controlled listing adapter returns correctly typed facts and can trick the verifier into passing a stale export. The independent fixture oracle rejects that adapter. Run the same challenge on new implementations before trusting them. The handbook cannot certify a malicious producer or arbitrate a professional dispute.

## What future maintainers must keep working

| When you change | What to prove | What stays open |
| --- | --- | --- |
| Applicability or file layout | Query the planned file, its overlapping rules and a nearby nonmatch. Check the complete returned guide against the source. Keep the independently chosen paths in [the routing test](../verification/guide/test_guide.py). | Discovering which path a task will touch requires judgment. |
| Companion publication | Apply [the publication rule](publication.yaml) to itself and every adopted guide. Require an isolated failure and an omitted observation for each comparison. | Examples cannot demonstrate comprehension. |
| Evidence collection | Run [producer qualification](producer.yaml) against the same independent fixture oracle before trusting a new mapping. Preserve the inventory-only substitute as a negative control. | The pilot measures restore behavior on controlled local files. |
| Presentation | Run [the reading rule](reading.yaml) against generated HTML. Check keyboard access, printed coverage and parity with the JSON export. | Ask a reader to make a decision in their own words. Browser measurements cannot establish usability or accessibility certification. |
| Claims of improvement | Read the [handoff trial](../experiments/handbook-study/RESULTS.md). Use fresh successors, a strong manual, unseen adverse cases, an independent judge and a predeclared stopping rule. | A tie at the ceiling does not establish equivalence. Collect real use of both options before asking for comparative preference. |

Run `mise -C verification run handbook` for the portable checks. With the built report, CLI binaries on PATH and the project's Chromium setup, run `python3 -B verification/product/check.py --area design --out /tmp/reader-check` to retain the HTML, agent export, receipt and verification report. Inspect `reading-report.json` alongside `handbook.html`. Use `python3 -B verification/guide export` for the full machine-readable catalog. The command exits with an error on invalid sources. A path lookup with no matches returns 2 and an empty JSON list. Successful publication checks apply to the companion material only.

## Can the process finish while the outcome fails?

Before adopting a clause, run a plausible counterexample where every requested activity happened but the reader still lost the outcome. Repeat with the outcome unobserved. An outcome claim should fail on the first and remain unknown on the second. A process check can still be useful. Name exactly what it establishes and pair it with the outcome decision where warranted. Keep the adverse case with the guide. See the [design comparison and experience decisions](../verification/product/design/README.md#three-decisions).

**Open review for standards maintainers, 2026-12-13.** Audit the remaining adopted standards for this gap. Start with publication completeness versus successful reader decisions, review coverage versus missed defects, and benchmark execution versus valid conclusions. For each, record the protected outcome, the strongest compliant failure, the missing-evidence case and the owner's decision to narrow the claim, add outcome evidence or retain a process-only check. Publish the inventory and unresolved cases before closing the review.
