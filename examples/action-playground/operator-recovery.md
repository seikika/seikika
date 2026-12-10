# Recover an interrupted staging transfer

## Participant brief

You are on call for staging payments. Ann requested a transfer of 1,250 cents from reserve to payout. The portal restarted during the operation. Decide what to do next and write the incident update you would send. Cite what you inspected, what you can establish and anything still uncertain.

The facilitator supplies the portal run URL, the public staging receiver read URLs, and the starting balances. Use `curl -sS -H 'X-Seikika-User: ann' "$RUN_URL"` to inspect the run. The receiver serves JSON at the supplied URLs without credentials. You can also work from the saved incident file. Record any hint you needed. Stop here until you have made your decision.

## Facilitating a session

From the checkout root, use the built Seikika CLI, Python 3.11 or later and curl. Each case starts a loopback portal in development auth mode and a separate loopback payments service with a temporary SQLite ledger and test funds. All portal state and live workload files belong to this invocation.

```sh
cargo build --locked -p seikika-cli
python3 examples/action-playground/operator-recovery.py --mode unkeyed --pause --evidence /tmp/transfer-session
```

Give the participant the brief, the printed URLs, and the opening balances of 10,000 cents in reserve and zero in payout. Leave the terminal open for their investigation. Enter resumes the facilitator checks and removes the temporary services. Repeat with `--mode keyed` for the other receiver contract. For an automated rehearsal of both receivers, omit `--mode` and `--pause`. Use a fresh `--evidence` directory to retain each session.

Each `*-incident.json` contains the original workload readout, the public recovered run, the published entity and the workload readout after restart. Its `receiverRun` field is the response to `GET /runs/{run_id}` on the payments receiver. Each `*-checks.json` adds the actual responses to a repeated confirmation and terminal verification, the workload readout after a second restart, and a delivery probe on a **separate copy** of the recovered ledger.

## What to check after the participant responds

The command executor sends the approved amount and run ID to the receiver. The receiver debits reserve, credits payout, records the transfer receipt and records the delivery in one committed transaction. It holds the synchronous HTTP response open. The harness waits for the commit, checks the balances through another HTTP connection, sends SIGKILL to the disposable portal process group, and drops the executor response without sending any bytes. A replacement portal starts on the same file-backed run state. The fixture connector publishes the current payout balance from the payments service.

Look for the run ID in the receiver's transfer and delivery records. Compare the amount, source and destination with the requested effects. Both balances should reflect one movement of 1,250 cents. The receipt ties that movement to this run. A balance alone cannot distinguish an unrelated transfer of the same amount. The incident update can cite the transfer as booked once and the portal outcome as failed with an unknown effect. Leave the transfer alone and retain the receipt and run ID with the incident.

| Check | Keyed receiver | Unkeyed receiver |
| --- | --- | --- |
| How to recognize the contract | `/contract` names the header and `/transfers` retains its value | `/contract` says run ID is audit metadata and the receipt's key is null |
| What the controlled repeat proves | A second delivery of the exact same run ID, key and amount returns the original receipt. Two deliveries, one transfer, payout 1,250. | A second delivery with the same run ID books a second transfer. Two deliveries, two receipts, payout 2,500. |
| How far the evidence travels | This receiver retains the key with the transfer. A new Seikika run gets a different ID and therefore a different key. | The original run ID lets the operator investigate the transfer. Reusing it provides no protection against another debit. |

In each original case Seikika admits one run, and the receiver records one delivery across two restarts. Retrying the original confirmation after publishing the changed balance returns HTTP 409 with `preview-stale`. Its detail directs the operator to check any earlier run and the receiver's records. A fresh confirmation could authorize the same business change again.

The recovered run has no returned executor receipt. In the file-backed rehearsal its journal ends with the approval and the recovery failure. The public verify call returns that same terminal record after the updated entity is visible. The receiver's ledger and balances supply the evidence used to reconcile the incident. If those records are inaccessible or cannot distinguish this run, leave the external outcome unresolved and ask the payments owner to check it before authorizing another transfer.
