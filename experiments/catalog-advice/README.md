# Catalog advice for a new operator

This experimental workflow assesses one package's standards together in an installed portal. Its first case is Seikika's own meta-scoring package. The result is a short advisory for the operator: what is working, one meaningful gap or uncertainty, and a small change or experiment worth trying. [Worked first read](FIRST-READ.md)

## Decision after two synthetic rounds

Keep the evidence collector and operator-led trial as an experiment. Defer a default catalog rating, automatic package recommendation, and new core graph model. The narrow benefit was a reviewer noticing that a present-day inventory no longer supported a reason in a previously passing assessment, then naming how the operator could check that gap. The study did not measure the cost or benefit of collecting the packet.

| Operator decision | First matched trial | After repairing the advice |
| --- | --- | --- |
| Preserve an installed semantic review | The evidence-only and advised operators both gave sound decisions. | No retest. |
| Address a removed semantic review | Both noticed the old pass. The advised answer overstated scope and focused on repairing one rule. | Revised advice led to a specific review obligation and a test of its use. The judge rated the first action higher than the reused baseline. |
| Decide whether teams can attain a scorecard level | The evidence-only operator checked permissions and whether the rule consumed the output. The advised operator stopped at collecting it. | The advised answer recovered both checks and tied the baseline. |

The first trial used three fresh assessors, six fresh decision makers and a separate blind judge. The second used new assessors, decision makers and a different blind judge on two cases that had exposed errors. Each condition had one synthetic decision maker per case. The checkout navigation pair found genuine but different opportunities, and neither chose the planted gap first. There is no demonstrated general advantage to adding an advisory to a well-prepared evidence packet. The comparison does not tell us whether a real newcomer would find that evidence unaided. [First matched trial](trial/RESULTS.md) · [Prompt repair](trial/round2/RESULTS.md) · [Checkout navigation](navigation/RESULTS.md)

The next decision requires a real first-time operator with their own portal and failure of concern. See whether they can locate relevant evidence, choose an improvement, and carry out a test that could change their mind. Record where they needed help, whether the result altered their decision, and the effort needed to prepare the evidence. Another round on these known synthetic cases would add little.

## Try it

From the consumer repository, use a Seikika CLI with `describe portal`, Python 3, PyYAML and jsonschema. Run the collector from its Seikika source checkout so it can load Seikika’s assessment schema; point `--repo` at the consumer checkout. The example paths below match the Seikika maintainer checkout at `7d94674c`.

```sh
pilot=experiments/catalog-advice
python3 "$pilot/pilot.py" --repo . --portal .seikika \
  --scope-package packages/meta-scoring \
  --reviews .seikika/assessments \
  --reviews .seikika/assessments/scorecard-quality/scorecard/seikika/meta-rule.yaml \
  --candidate packages/local-code-review \
  --output /tmp/catalog-evidence.json
```

Give the resulting JSON and [assessor instructions](assessor.md) to a reviewer. Start with a goal-free first read if necessary. When the operator names the failure they care about, add `--goal '...'` and rerun the collection and review. The example supplies one marketplace candidate from local package sources. Supply another directory via `--candidate` to compare it. Adoption advice should show why the candidate helps more than a local improvement and how to try it on the operator's own evidence.

The packet identifies current declarations from a single resolved portal. Scope comes from literal names in the selected package. A matching identifier does not establish which package supplied the effective definition. Candidate identifiers are also checked outside the selected slice; parameterized names may be unresolved. A directory of saved reviews includes findings and pass labels. Pass an individual review file to include the reasons for its passes, or an individual second review to inspect how someone else judged the first. Read its source before relying on an old claim about a different part of the catalog. Package presence, use in a real workflow, and evidence that a standard catches the intended failure are three separate observations. An empty live-data section calls for a trial when an operational claim matters.

## Reproduce the calibrations

```sh
SEIKIKA_CLI="$(command -v seikika)" python3 -m unittest discover -s experiments/catalog-advice -p test_pilot.py -v
python3 experiments/catalog-advice/calibration/field_trial.py --repo . > /tmp/catalog-field-trial.json
diff -u experiments/catalog-advice/calibration/field-results.json /tmp/catalog-field-trial.json
seikika test packages/local-code-review/tests
python3 -m unittest discover -s packages/local-code-review/tests -p test_review.py
```

The field trial copies a public file-size fixture into a temporary directory. Its string/int pair tests the first assessor's recommendation before suggesting the operator add a new check. The package control checks a separate adoption question: whether an existing review receipt matches the Git diff being committed. The local-code-review fixture suite and helper test passed on this revision. Those outcomes support trying the package for the matching goal; they do not demonstrate that a reviewed standard measures its intent.

## Recreate the missing-rubric case

The real maintainer inventory described 946 records at `7d94674c`. Removing just the `rule-quality` declaration left 945. The `meta-rule` scorecard hash remained `c06955540199`, exactly matching its saved passing judgment. That finding depends on comparing the old review's reason with the installed rubric inventory. A passing scorecard row alone cannot establish that the companion capability still exists.

Use a full Seikika checkout with the experiment files in your current directory. The following creates temporary, isolated worktrees. It removes the declaration only in the disposable copy, then verifies all three packets against the frozen study inputs without rewriting them.

```sh
study="$PWD/experiments/catalog-advice/trial"
scratch=$(mktemp -d)
git worktree add --detach "$scratch/intact" 7d94674c
git worktree add --detach "$scratch/removed" 7d94674c
python3 - "$scratch/removed/packages/meta-scoring/fragments/catalog.yaml" <<'PY'
from pathlib import Path
import sys
path = Path(sys.argv[1])
text = path.read_text()
start = text.index("  - name: rule-quality\n")
stop = text.index("  - name: scorecard-quality\n", start)
path.write_text(text[:start] + text[stop:])
PY
python3 "$study/round2/verify_inputs.py" "$scratch/intact" "$scratch/removed" "$(command -v seikika)"
git worktree remove "$scratch/intact"
git worktree remove --force "$scratch/removed"
rmdir "$scratch"
```
