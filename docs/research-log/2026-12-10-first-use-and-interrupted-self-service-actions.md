---
date: 2026-12-10
---

# First use and interrupted self-service actions

An on-call engineer needs to know which observation confirmed a rollback and whether an interrupted transfer already moved money. We used separate agent sessions as first-time platform engineers, then checked their conclusions against the recorded runs and independent workloads. These sessions exercise the operator and user SDLCs at the central portal. They do not measure first use by human engineers.

## Rollback in Chromium

The first participant received the [incident brief](../../examples/action-playground/README.md#first-use-exercise) and a fresh playground. They kept the incident open after Bob approved, the job finished and the first health sample passed. They closed it when both reports supported v41. They hesitated over “Deploy requested release” because it sounded like a second rollback. The yes/no rows also hid which release the verifier last read.

We separated incoming deployment and health reports from the verifier's last read. It now identifies the snapshot, simulated read time and both releases. A fresh participant completed the same task unaided. They reported that snapshot 2 still had v42 deployed with passing health for v41 and waited for snapshot 3 to confirm v41 in both fields. Their remaining question was which release clicking the report button would record. We added the release to the button and exercised both v41 and a revised v40 request in Chromium. A third first-time participant then completed the v41 incident unaided, reported both snapshot values correctly and said they understood each control before using it.

## Receiver booked a transfer while Seikika lost the response

The [rehearsal](../../examples/action-playground/operator-recovery.md) uses a real synchronous command, a loopback receiver and a persistent SQLite ledger. The harness killed the disposable portal after the receiver committed 1,250 cents and before it returned any response. The public run recovered as failed, with the effect unknown and no executor receipt. A later verification call preserved that terminal record.

Two independent participants inspected the run, the receiver contract, receipt and balances. Both concluded the transfer was booked once and advised against issuing a new run. On a separate copy of each ledger, repeating the exact delivery left the keyed payout at 1,250 cents and doubled the unkeyed payout to 2,500. In both original incidents the balance moved just once across two restarts.

The old stale-confirmation message directed the caller to confirm a new preview. The revised error tells them to check the earlier run and receiver before considering another request. The interrupted run gives its ID, identifies the target and asks the operator to compare its effects with the receipt. A new participant used these instructions and the supplied receiver endpoints, found delivery and receipt 1, reconciled the balances and closed the payment incident without another transfer. The production change supplies investigation guidance. The receiver owns its record lookup and idempotency contract.

## Independent correctness check

The [bounded model](../../examples/action-playground/rollback-model.mjs) expresses the two-reviewer rollback contract independently of the Rust lifecycle. The [explorer](../../examples/action-playground/check-rollback-model.mjs) compares observed behavior with this contract, generates shortest histories for named situations and challenges the checks with corrupt outputs. A live control changes both host results to credit a release that was already healthy. Their parity check still passes, while the independent contract rejects both claims. The model covers its finite command alphabet and bounds. Actual integration runs supply evidence for selected schedules and storage backends.

With two attempts, two reviewers, one change of release and a maximum depth of ten events, the local explorer checked 726 abstract states and 2,520 transitions. It rejected all 25 negative controls. An independent code reviewer found two valid custom histories the harness rejected. A second attempt could have a receipt from a prior rollback, and a verifier could be interrupted after executor completion. We scoped the receipt check to its run, compared the buffered journal at the appropriate phase, and waited for observable terminal persistence before testing a subsequent restart. The resulting 25 generated live histories passed at 156 native and Chromium checkpoints. A separate PostgreSQL 16 recovery run compared 24 crash and review schedules at 264 checkpoints. The docs build runs the fast check, the docs simulator CI task runs the live model histories, and the M5 acceptance task runs both transfer rehearsals.
