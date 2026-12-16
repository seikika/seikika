---
id: D01M9ZWZK2XX72EYER1X4DBZCXS
decided: 2026-12-16T17:04:00Z
---

# Reuse complete observations across independent evaluations

The connector and CLI maintainers own the boundary between measurement and evaluation.
**A consumer can require a complete, pinned connector snapshot. If admission fails, the
operation fails before live collection.** Re-evaluate policy, assessments and ratchets each
time. Live collection remains the default.

Each self-portal report used to start all six instrumented Cargo suites. Staging a report,
composing the tree, inspecting the assessment queue and enforcing the baseline can share
those observations on the same checkout. They need different outputs and can read different
side inputs. A rendered tree is unsuitable as a root ratchet input. Reusing the local
[report cache](./D01M94KN8R42HC18AW9MQAXDDP3.md) would admit ignored inputs and tool changes
outside its key. Running a central scheduling service would impose infrastructure on offline
users. Instead, the caller selects producers, authenticates a plan and supplies the bytes.

Keep the acquisition contract independent of storage and execution. A staged local file, a
remote connector and a sharded CI export can share validation. Admission conveys no authority
to run commands, refresh actions, change identity, or publish private data. Each portal keeps
its permissions and policies. The self-portal uses only same-job evidence.

Reopen if an admitted snapshot can silently rerun a producer, delete subjects after an
incomplete read, or change an otherwise identical verdict. Revisit durable multi-job imports
when a consumer needs them and has an authenticated generation and retention policy.

See [evidence admission](../design/evidence-admission.md), the
[CLI tests](../../crates/seikika-cli/tests/evidence.rs) and the
[admission tests](../../crates/seikika-connect/tests/evidence.rs).
