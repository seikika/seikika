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
