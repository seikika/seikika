# Criterion freshness replay with PR #282

Four archived testing contracts each have three criteria. This replay uses the real
`seikika` CLI and `seikika-connector-workspace` at
`ada6aa35f44a963a2fa9e8ee0bb95ed2d9de35da`. In a temporary directory it
copies the declarations, all their linked file bytes, the rubric, scorecard and
saved verdicts from `8b906edfcd096f42a8731dd3ae0fd0c96f55b8bc`. It limits
the portal to those subjects and their incoming assessment records. The
aggregate check below is the original `review-testing/current-review` rule,
run via `report -o failures`. Other portal rules, campaigns and the full CI
ratchet are outside this replay.

| Controlled change | Due criterion rows / 12 | `assess check --require-fresh` exit | Subjects failing `current-review` / 4 |
| --- | ---: | ---: | ---: |
| Assign historical rubric to draft, keep legacy verdicts | 12 | 1 | 0 |
| Pin all rows using the default subject hash | 0 | 0 | 0 |
| Add a file outside the four contracts | 0 | 0 | 0 |
| Replace only the shared test file with its preceding bytes | 9 | 1 | 3 |
| Renew meaningful-oracles on those three subjects | 6 | 1 | 3 |
| Renew every affected row, retain previous aggregate headers | 0 | 0 | 3 |
| Also renew aggregate headers after reviewing all rows | 0 | 0 | 0 |
| Independently edit only the meaningful-oracles guidance | 4 | 1 | 4 |
| Renew those four rows, retain previous aggregate headers | 0 | 0 | 4 |
| Remove one expected HTTP status assertion, default subject hash | 9 | 1 | 3 |
| Same removal, pin meaningful-oracles only to test path names | 6 | 1 | 3 |

**Where partial renewal helps.** A change to a single criterion's guidance
preserved eight independently current rows. New row pins satisfied the local
freshness checker while the production scorecard continued to consult the
aggregate receipt. An opt-in also had a one-time cost of 12 unpinned rows.
The draft stage is advisory; exit code 0 for the draft planner alone does
not establish a passing assessment.

**What survived the actual shared-file change.** The connector-isolation
contract stayed current. All three criteria reopened on action admission,
deployment defaults and shared publication. The deployment hash went from
`374e923320b3` back to `2259fb81e6b3` when the preceding test bytes were
restored. A narrower declaration that trusted test *names* preserved every
meaningful-oracles judgment even after one of the expected status assertions
was removed. The removal here is a controlled evidence change; this run did
not execute the historical security tests or assert the resulting system was
vulnerable. Synthetic pin updates only exercise the review machinery.

**Evidence field decision.** Each existing criterion calls for judgment on test
behavior or its execution. A command and workflow digest alone can miss an
ignored test or changed helper, and a test-only digest can miss a changed risk
in a declared implementation. One cannot infer a sound smaller input set for
these broad judgments from path lists, `notInCi`, or `missingPaths`. The replay
uses the existing aggregate content digest as the conservative baseline.
A proposal for narrower coverage needs a declared relation from a particular
claim to its test assertions, helpers, fixtures and execution dependencies,
and controls for omitted dependencies. No new digest is approved by this run.

## Reproduce

Build both packages at the pinned PR revision after normal frontend dependency
setup, then pass the absolute paths to its binaries. The report backend in this
run used already-built embedded UI assets; the experiment exercises JSON and
no browser or UI assets are part of its measured behavior.

```sh
cargo build --locked -p seikika-cli -p seikika-connector-workspace
SEIKIKA_CONNECTORS_DIR="$PWD/target/debug" python3 /path/to/pilot.py \
  --repo "$PWD" --cli "$PWD/target/debug/seikika" --raw /tmp/assessment-275-raw
```

PyYAML and Git history containing the two integrated PR commits are required.
The script reconstructs the intermediate file from those reachable commits
and checks its Git blob ID. `pilot-results.json` records every due row and
scorecard failure. Each entry in `pilot-raw.jsonl.gz` contains the arguments,
exit code, and unchanged stdout and stderr of one CLI invocation in order.
