# Connector sandbox cards

These are the JavaScript connectors the docs site's [connector workbench](https://seikika.com/connector-sandbox/),
[protocol tour](https://seikika.com/connector-sandbox/tour/) and fault lab run in the browser. This directory is a
tool: a small protocol v1 runtime and ten test cards that run under any Seikika host. The box's side, Seikika's
connector rules compiled to WebAssembly, is [`crates/seikika-connect-wasm`](../../../crates/seikika-connect-wasm/README.md).

| File | What it is |
| --- | --- |
| `runtime.mjs` | The connector runtime: registers with protocol `v1`, acknowledges on arrival, runs one command at a time, stops at a deadline or on `cancel`. No I/O of its own. |
| `stdio.mjs` | Runs a card as a stdio connector process with Node 22. |
| `cards/*.js` | One connector per behaviour: steady, acting (reads and acts), slow, liar, crasher, flaky, forgetful, hostile, a first draft, and real data from dummyjson.com with an offline fallback. |
| `cards.json` | Each card's title and story, and the conformance checks it must fail. |
| `portal/` | A manifest declaring the cards' two connectors, for `seikika connector test`. |
| `check-native.mjs` | Runs every card through `seikika connector test` and compares the failures with `cards.json`. |

Run one card through the kit, from the repository root:

```sh
target/debug/seikika connector test --name status-api --portal extensions/connectors/sandbox/portal -- \
  node extensions/connectors/sandbox/stdio.mjs extensions/connectors/sandbox/cards/steady.js
```

It prints 17 `PASS` lines and `status-api: 17 passed, 0 failed`. `SEIKIKA_SANDBOX_SESSION=N` starts a card as its
Nth restart, which several cards use to misbehave differently on each run. `SEIKIKA_SANDBOX_OFFLINE=1` makes a
card's `fetch` reject, so `real` uses its bundled sample; both CI scripts set it. `SEIKIKA_SANDBOX_TIME_SCALE=0.05`
shortens a card's waits over 100 ms twentyfold, to no less than 100 ms, so `slow`'s 9 s stalls take 450 ms. Both CI
scripts default to 0.05 and keep the verdicts of real time; set it to 1 to watch the stalls. The browser always runs
in real time.

CI runs `node extensions/connectors/sandbox/check-native.mjs target/debug/seikika`, then
`node npm/site/scripts/connector-sandbox-data.mjs`, which runs the same cards through the WebAssembly engine, plays
the tour and checks the simulation's replay hashes. Both must agree with `cards.json`.
