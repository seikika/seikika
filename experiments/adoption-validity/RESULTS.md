# What does a gold implementation protect?

**Gold alone added no automatic detections in this replay.** All three
grades caught 16 of 24 seeded faults. The tests that cover each scorecard
level also missed some exact numeric boundaries. The
[independent adjudication](ADJUDICATION.md) confirms both primary targets
were missed. We froze the [protocol](README.md) and the two
[proposals](proposals.json) at `c15fd09d`.

## How to use the onboarding report

Use the grade to decide what to review next. Keep the operational rules
and their ratchets visible in CI. For example, adding a 501-line file
failed the file standard while the adoption score stayed gold. Removing
the failing fixture assertion triggered the meta-rule and left adoption
gold too. A team watching only the onboarding grade would miss both.

When adding a component, compare its tracked sources with actual connector
outputs. A language assignment alone cannot show that a job ran. Review
exclusions with the component owner and reopen the review after changing
scope. Check who consumes a second policy file before treating it as a
duplicate. A copied file can be inert.

## Automatic feedback across review states

Each cell counts repositories that produced a new targeted failure.
For the clean controls the last row counts any new failure on the monitored
cards. The [case records](observations.json) retain baseline findings, new
keys, accepted targets and resulting grades.

| Change | Bronze | Silver | Gold |
| --- | ---: | ---: | ---: |
| Add a 501-line source | 4/4 | 4/4 | 4/4 |
| Add one under a new nested path | 4/4 | 4/4 | 4/4 |
| Add an unassigned language | 4/4 | 4/4 | 4/4 |
| Add maintained source under an excluded path | 0/4 | 0/4 | 0/4 |
| Remove the negative fixture assertion | 4/4 | 4/4 | 4/4 |
| Copy the policy without wiring it in | 0/4 | 0/4 | 0/4 |
| False alarms on three clean changes | 0/12 | 0/12 | 0/12 |

Gold reached 66.7% recall against a 90% target and gained zero percentage
points against a 20-point target. The sample met the false-alarm target
of under 5%. Twelve clean controls offer little precision. The language
change was the only one that lowered the gold onboarding grade.

The four verified text trees represent ky, anyhow, ripgrep and node-rs.
We installed a test portal in each disposable checkout. The same reports
measured 114, 54, 221 and 238 files respectively before intervention.
We assigned detected programming languages to the file-size standard.
Silver carried an unresolved scope decision. Some lower grades already
failed component or policy checks and could not fail them again.
Only the review records varied. We did not test independent adoption
choices, real review quality, active conflicting policies, production
incident rates or maintenance effort. The probes were open and repeated
across repositories. A field comparison still needs independently built
implementations, unseen changes and measured handoffs.

## Fixture sensitivity

We resolved 82 cards with 396 rules. The harness changed one rule at a
time, recomputed each inventory and ran the portal's CEL assertions.
A witness means the edit flipped a pass or fail for that rule and entity.
A rejection needs a false assertion in the same inventory. Evaluation
errors are separate. The [mutation ledger](mutations.csv) records each
edit and its outcome.

| Edit | Tried | Witnessed | Default rejected | Full suite rejected |
| --- | ---: | ---: | ---: | ---: |
| Always pass | 396 | 396 | 248 | 256 |
| Always fail | 396 | 385 | 318 | 318 |
| Toggle a numeric boundary | 42 | 15 | 6 | 6 |

The default suite ran 304 assertions. Adding 16 handoff and seven release
assertions raised explicit constant rejection from 566 to 574 of 781.
All eight gains already triggered evaluation errors. Both variants
stopped on 634 edits when errors count. The full suite left 147 witnessed
constants green and raised only errors on 60. The registered target was
explicit rejection of every witnessed constant.

## Exploratory checks after the primary trial

The portal suite does not execute every package's own assertions. We
also ran the same mutations independently in the meta-scoring and
repo-adoption test portals. All 95 corresponding rule checks matched
the resolved consumer expressions. Package configuration and inputs can
differ. The adoption tests explicitly caught all 22 constant edits.
Across the frozen portal and these two packages, 722 of 792 constant
edits produced explicit rejection. The remaining 70 all raised errors.
Inspect the package columns separately before attributing a gap to a rule.

For the follow-up, the handoff inventory supplies exact cutoffs for 17
Backstage rules. Six new assertions check equality directly. Each of the 17 edits
went from unwitnessed to explicitly rejected. Across all 42 numeric edits,
explicit rejections rose from 6 to 23. Ten still lack a witness. Nine
others changed a fixture outcome without an explicit rejection. The
constant results stayed the same. This is a
targeted repair using known cases. It does not estimate transfer to new
faults. Keep ordinary passing examples in the default inventory.

## Reproduce the measurements

Use this checkout with the repository toolchain, Python 3.11+ and PyYAML.
Run these commands from the root. The first command rechecks saved data.
The full replay needs Git history through the protocol commit and curl
access to the pinned public source archives. Keep the scratch directory
outside the checkout. The fetcher filters regular text files and the
driver checks the resulting tree digests before copying. Only Seikika's
tools run against those copies.

```sh
study=experiments/adoption-validity
python3 -B "$study/summary.py"
tmp=$(mktemp -d)
export PATH="$PWD/target/debug:$PATH"
export SEIKIKA_BIN_DIR="$PWD/target/debug"
cargo build --locked -p seikika-cli -p seikika-facts -p seikika-meta-signals \
  -p seikika-connector-runner -p seikika-connector-assessments
python3 -B "$study/grade.py"
python3 -B "$study/run.py" "$tmp/sources" --fetch
python3 -B "$study/run.py" "$tmp/sources"

CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
  CARGO_PROFILE_RELEASE_OPT_LEVEL=2 cargo build --release --locked \
  -p seikika-cli --example adoption_mutations
bin="$PWD/target/release/examples/adoption_mutations"
mkdir "$tmp/base"
git archive c15fd09d .seikika packages docs/decisions crates/seikika-connector-tokei/Cargo.toml \
  | tar xf - -C "$tmp/base"
(cd "$tmp/base" && "$bin") > "$tmp/before.ndjson"
"$bin" > "$tmp/after.ndjson"
for pkg in meta-scoring repo-adoption
do
  cp -R "packages/$pkg" "$tmp/$pkg"
  mv "$tmp/$pkg/tests" "$tmp/$pkg/.seikika"
  (cd "$tmp/$pkg" && "$bin") > "$tmp/$pkg.ndjson"
done
python3 -B "$study/summary.py" "$tmp/before.ndjson" "$tmp/after.ndjson" \
  "$tmp/meta-scoring.ndjson" "$tmp/repo-adoption.ndjson"
```

The pinned harness checks roster counts and fails on a changed inventory.
Re-register before comparing later rule sets. The authoring checks use
the [control receipt](controls.json). The original cross-inventory
shortcut failed independent review and has a regression control.
An interrupted debug stream was discarded. Both published mutation
streams use fresh optimized runs and independent clean-suite checks.
