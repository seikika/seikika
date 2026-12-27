# Replacing an engine

This inventory covers the consumer's decisions and the repository's release gates.
Run `mise run test:portable` at the repository root. Its first check resolves
the contract inventory against this checkout. A path proves traceability only.
Each entry names a behavior that a replacement must preserve, a current
implementation, a check to repeat and an unresolved boundary.

Start with evaluation. Python, JavaScript and Rust can consume identical raw
inputs without contacting a producer. Compare signed rosters separately because
an evaluator can agree on every fact yet accept the wrong evidence. For actions,
replay observations in isolation. Never duplicate a deployment to test parity.

Before switching, freeze the profile, corpus and old binary revision. Require
agreement on all mandatory cases, record approved differences against the
previous policy, rehearse restoration from a snapshot and keep the original
reader available until rollback succeeds. Recheck cost and latency on the same
workload. A model theorem alone cannot qualify a replacement.

## Check the current checkout

After `mise run test:portable`, put Lean 4.19.0 on PATH and install the
Rust target with `rustup target add wasm32-unknown-unknown`. Run
`mise run test:assurance` from the root to build the simulator and score
the checkout. The verification portal consumes both Git packages under
`packages/` here. Pin the reviewed commit when copying a package into
another portal. Each README describes its command and record format.

The gate runs ten fixture controls before scoring live commands. It requires
all three expected results. A missing connector or an unknown score blocks
the check. The formal verification command rebuilds the models, checks the
committed decisions and queries Lean for each named theorem's dependencies.
Only propositional extensionality, classical choice and quotient soundness
are allowed. Review the statement and the assumptions on its inputs separately.

The rewrite readiness command compares Python and JavaScript against both
corpora. Each reader owes one answer per input. The portable suite checks Rust
separately. The fixtures cover empty and truncated results, exceptions and
missing counts. Review changes to the theorem list and case inventory as
policy changes. This gate cannot establish the truth of a producer's claims,
the quality of an oracle, production throughput or readiness for cutover.

## Review changes to the gates

The consumer pins each ordered inventory by count and SHA-256 in `check.py`.
The digest covers clause text, raw observations and expected outcomes, including
exceptional reasons. Review both the added and removed cases before changing a
pin. A count alone would miss substitutions. The Rust test caches only contract
metadata for identical clauses. It checks every outcome and process exit.

CI passes a fresh empty directory in `OPENCLAUSE_REPLAY_DIR`. The portable
suite writes each successful comparison once. The portal requires both reports
and checks their profile, digest, count and disagreements before scoring. Leave
the variable unset for a fresh local run. Never reuse a previous run's directory.

Lean checks each theorem against the proposition in `openclausespec/Statements.lean`.
The same check must reject a proof of `True` for every obligation. The portal pins
the reviewed file, sorted theorem names and model in `score.py`. The model
digest covers the types and definitions reachable from both the reviewed
obligations and the theorem types, including constructors. It excludes proof
bodies and trusts the pinned Lean standard library. Review the definitions
before updating the pin. A digest change calls for inspection even when the
new definition has the same meaning.

The portal also pins the operations in [the contract inventory](../contracts.json).
When a binding changes, review each theorem against the behavior and limits,
then inspect the named implementation and evidence. Only then copy the
reported digest to `APPROVED_OPERATIONS`. This detects a change to the review
decision. It cannot determine whether the reviewer chose a relevant theorem.

## Check the implementation against Lean

Run `python3 -B verification/assurance/score.py proof` from the root to
compare fresh Lean outputs with four committed tables. Review changes to
`Correspondence.lean` before using `score.py vectors` to regenerate them.
Review the table diffs too. Each consumer checks its own examples.

- The offline Rust rollup checks all 85 rosters of length zero through three
  over exempt, pass, unknown and fail, in that order.
- The rollback simulator replays 16 histories. Each step checks the WebAssembly
  host against the JavaScript model. The final phase must match Lean.
- The peer tests replay nine pairs of relayed heartbeats around a dropped
  member's last observation. They check the latest heartbeat and membership
  in a reader's mutual federation. A separate check covers all 64 directed
  graphs on three peers without self links. After two rounds, the reader
  must see exactly the peers it can reach along mutual links. Lean checks
  that the two-hop calculation agrees with `History.Path` for these graphs.

These bounded comparisons leave longer histories, network timing and real
deployments outside their scope. Run `mise run test:portable`,
`mise run test:assurance` and `cargo test --locked -p seikika-org --lib`
to exercise all three.

## Shadow policy amendments

Python owns the amendment report and prior-policy decision. On pull requests,
the root `check:amendments` task runs the trial on that report, including
rejected proposals. The trial consumes only data from the report. It builds the local Rust example and sends the same
UTF-8 batch to separate Python and Rust processes. Both must agree on the
relation, conflicts, reachable changes and minimum fact counts. Every
witness must reproduce its decisions. A mismatch fails the check. Neither
process can approve a proposal.

Read `shadow` in the archived `amendments.json`. It counts comparable
editions separately from the suite threshold and exact endpoint controls. Additions and
removals appear under `unpaired`. Zero amendments means the trial exercised
only the controls. Each process reports elapsed nanoseconds, output bytes
and child CPU microseconds where available. These single debug-build runs
include startup and I/O. They cannot predict production throughput.

To replay a report, run
`mise run verification:shadow -- /absolute/path/amendments.json` from the root.
To rehearse rollback, append `--python-only` to that command. It skips
the Rust build and process, checks the original report, and records zero
matches with a null Rust measurement. Compare the input digest across both
runs. Removing `--shadow` from the root task leaves the original Python gate
in place. The standalone amendment command defaults to Python.

## Which checks find which comparison faults?

Run `mise run test:mutation:lean` with the tools for `mise run test:assurance`.
The mutation workflow runs it weekly and on manual dispatch. Download
`lean-comparison-results` for the JSON observations. Pull requests keep
the Lean proofs, the differential comparisons and a quick check that the
control receipt matches the grader.

Read `first` for the earliest rejection in the registered order. The
[proposal](../../experiments/lean-assurance/proposals.json) names the two
Python tests. They use their own inputs. Witness replay, the reference
conflict check, Rust and Lean then use the same generated pairs. A separate
scratch copy of the Lean model gives a gap priority over a failure. Its
precedence proof must reject the change. The original model must compile.

On the initial 393 pairs, removing secondary conflicts from both readers
changed 60 reports. Only Lean caught that shared error in the original
experiment. The reference evaluator now checks for overlap independently
on every common key. It can detect missing conflicts even when both readers
agree. These public examples measure specific output changes. They cannot
estimate field defect rates or establish that one engine is generally better.
