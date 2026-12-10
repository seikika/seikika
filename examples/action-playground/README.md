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

A synchronous command holds a lease while it works. The HTTP read may still show the admitted state until the worker saves. The replay checks the available prefix immediately, then compares those intermediate transitions against the persisted journal for that run. A negative deadline case holds the target incomplete until a failed verification is visible. Role switching in the browser supplies fixture identities. The native server owns authentication, leases, storage and external I/O.
