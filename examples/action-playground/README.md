# Self-service action playground

This tests the box that admits, tracks and verifies self-service changes. Open the playground in the [action guide](https://seikika.com/users/actions/). Its clock, executor, reviewer and target are local simulation inputs. The server and browser use the same [Rust run record and lifecycle](../../crates/seikika-exec/src/machine.rs). The browser compiles it to WebAssembly. Each host supplies time, authenticated or simulated principals, executor responses and observations. The lifecycle records the journal, emits work, handles refusals and decides verification using the same CEL evaluator and immutable request inputs in both builds. The browser has no cloud credentials, network executors or authentication service.

| Example | Independent evidence to look for |
|---|---|
| Repository remediation | Opening the proposal finishes the job. Review happens on its branch. A fresh observation of the policy on main can clear the finding. To verify the proposal, its own commit must also be on main. |
| Development database | Creating the database alone leaves the workload without a usable binding. Provisioning and application access are observed separately. |
| Production rollback | Deployment and health must both refer to the reviewed release. Changing the requested release invalidates observations for the previous release. |

## Run locally

From the checkout root, use the pinned Rust toolchain with the wasm32-unknown-unknown target, and Node 24.

```sh
rustup target add wasm32-unknown-unknown
node npm/site/scripts/action-playground.mjs
python3 -m http.server 4327 --bind 127.0.0.1 --directory npm/site/public
```

Open http://127.0.0.1:4327/action-playground/. After the first build the test loop is `node examples/action-playground/scenarios.test.mjs`. Rebuild after changing Rust. The docs build runs the examples before packaging. To test whether defects in production decisions break the examples, run `node examples/action-playground/check-mutations.mjs`. It compiles six temporary source variants and requires the affected behavioral test to fail for each.

## Evidence and boundaries

The [action run design](../../docs/design/action-runs.md) defines the production rules for preview, approval, execution and postcondition verification.

- The hidden histories in [scenarios.test.mjs](scenarios.test.mjs) include rejected transitions, clock boundaries, old observations and event orderings. The histories run outside the website. The UI makes no requests to Seikika.
- [The Git and MCP suite](../../scripts/m5-acceptance.sh) drives real repositories, the CLI and a live server. It checks an independent fix and an unmerged proposal.
- [The PostgreSQL acceptance suite](../../scripts/action-durability-acceptance.py) starts a live portal, uses separate checkout and payments entities, reads a test table as a restricted PostgreSQL role, and checks the release and health returned by the payments workload. A missing grant or a deployment with old health must produce a failed verification at its deadline. A separate run must verify the completed target against its published snapshot. The local target is a test service. The suite also exercises two portal processes sharing Postgres for durable admission and recovery. Run it with the built binary, psql on PATH and a **fresh disposable database** as its second argument. The repository's M2 acceptance task creates one for CI.
- [The Chromium check](../../npm/report-ui/scripts/action-playground.mjs) exercises all three examples at two widths. The docs simulator task calls it against the embedded guide on both release channels.

## Compare the browser with a live server

From the checkout root, build the CLI and the playground, install Chromium as in the repository’s browser tests, then run the replay. The default suite uses disposable local services. The slow case ages a genuine confirmation token for 601 seconds.

```sh
cargo build --locked -p seikika-cli
node npm/site/scripts/action-playground.mjs
python3 examples/action-playground/live-replay.py
python3 examples/action-playground/live-replay.py --case rollback-expired --slow
```

[The histories](histories.json) drive both the ordinary HTTP endpoints and the WebAssembly host in real Chromium. The native side uses a local Git origin, a database connection restricted to reads and separate deployment and health observations. Each call to the executor produces a receipt carrying the actual run ID. The Git probe also reads the pushed branch from the bare origin and checks its parent, patch, file contents and run trailers. The comparison checks ordered journal events with actors and notes, refusals, receipts, approvals, target identity, postcondition, and the publication used for verification. It checks clock ordering and elapsed-time fields while allowing each host its own clock.

A synchronous command holds a lease while it works. The HTTP read may still show the admitted state until the worker saves. It saves when the command returns, and again when the check of its result ends. The replay checks the available prefix immediately, then compares those intermediate transitions against the persisted journal for that run. A negative deadline case holds the target incomplete until a failed verification is visible. Role switching in the browser supplies fixture identities. The native server owns authentication, leases, storage and external I/O.

## Replay approvals across a process crash

`python3 examples/action-playground/live-replay.py --recovery-only --record /tmp/action-recovery.json` runs the bounded recovery matrix. The normal replay includes it too. Use `--postgres postgresql://postgres@127.0.0.1:5432/postgres` with a local test instance and `psql` on PATH to replay the same schedules against PostgreSQL. The harness creates a fresh database for each history and removes it after the server exits.

Each generated payments request needs two independent approvals. The generator varies the crash boundary, the placement of a retry of the original confirmation, and which reviewer client is launched first. Each HTTP client sends a partial request body. A barrier releases the rest after both requests are in flight. Either can acquire the lease first.

The harness kills the disposable server process group and starts a new server on the same file-backed state. The workload and its executor receipts survive. For the in-flight case, the workload holds the final approver’s re-preparation open while the first reviewer receives an acknowledgment. The harness observes the durable partial grant before killing the server. After restart it checks which request lost its connection, which grant survived, and whether the retried reviews dispatch exactly once. A kill after a dispatch receipt leaves an unknown-effect failure. A kill after the command has returned leaves the run `verifying`, and the next check decides it. A fresh request uses a different release and run ID. A separate case deploys the release before the crash and publishes that observation afterward. Reusing the confirmation then returns `preview-stale`.

Chromium tries both serial orders of each concurrent pair. One ordering must respect the measured request intervals and explain every caller’s response, the journal at every checkpoint, the dispatch receipts, and the eventual verification. A client retries a transient busy lease only while its grant is still needed. The comparison checks that each such refusal overlapped the competing request and left the journal unchanged. The generator also asserts the expected grant count, state and receipt count at recovery, independently of the browser. The schedules and oracle are in [recovery_histories.py](recovery_histories.py).

## Check the rollback rules independently

Run `node examples/action-playground/check-rollback-model.mjs` after building the playground. A separate JavaScript model predicts which approvals, dispatches and observations a two-reviewer rollback permits. The checker explores bounded histories and tests deliberately corrupted results. Run `python3 examples/action-playground/live-replay.py --model-only` to compare selected histories with a live server and Chromium. For example, the following history interrupts the worker after dispatch, retries the original confirmation and restarts the portal a second time. Pass the same JSON to the fast checker or the native replay.

```sh
node examples/action-playground/check-rollback-model.mjs --replay '["preview","submit","approve","carol","crash","duplicate","crash"]'
python3 examples/action-playground/live-replay.py --model-history '["preview","submit","approve","carol","crash","duplicate","crash"]'
```

See [the independent model](rollback-model.mjs) and [its explorer](check-rollback-model.mjs) for the commands and bounds.

## Investigate a lost executor response

The [staging payments exercise](operator-recovery.md) kills a disposable portal after a real transfer has committed and before the executor receives its reply. Use the public run and receiver records to decide whether the transfer needs another attempt. The facilitator can repeat the exercise with and without receiver-side idempotency.

## First-use exercise

Give the participant the short brief below and a fresh [action guide](https://seikika.com/users/actions/). Ask them to think aloud. Allow five minutes before offering help.

> You’re on call for payments. The team has decided to roll back production to v41. Use the playground to carry out that request. When the rollback job finishes, your teammate reports a passing health check for v41. What would you tell the incident channel at that moment? Continue until you can decide whether to close the incident. Show what supports your decision.

**For the facilitator, after the attempt.** Ask “What changed your mind?” Record the first control that needed explanation, the status they reported after the health sample, and the evidence they cited at closure. An unaided completion means they identified who approved, distinguished job completion from observed recovery, and showed a deployment and passing health for v41 in a fresh observation. Record any hint and the point at which it was needed.
