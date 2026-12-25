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
