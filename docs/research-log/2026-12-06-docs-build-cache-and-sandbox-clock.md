---
date: 2026-12-06
---

# Docs build cache and sandbox clock

`pnpm --filter seikika-site build` took 69 s warm. It now takes 15 s when only pages or islands
change, and 25 s when the data checks rerun. Two changes did it. The connector sandbox's build
check runs the cards' long waits and the driver's timers at a time scale of 0.05. The two data
scripts also reuse their last result while the sha256 of their inputs is unchanged
(`npm/site/scripts/data-cache.mjs`). The verdicts are the same as in real time. One tour chapter
stays in real time.

## Timings

Measured on a 4-vCPU container, warm, with the wasm modules prebuilt
(`SEIKIKA_CONNECT_WASM`, `SEIKIKA_ORG_WASM` from current `main`).

| Step | Before | After, inputs changed | After, inputs unchanged |
|---|---|---|---|
| `node scripts/federation-data.mjs` | 1.5 s | 1.9 s | 0.06 s |
| `node scripts/connector-sandbox-data.mjs` | 53.4 s | 6.9 to 7.5 s (10 runs) | 0.04 s |
| Storybook build | 2.6 s | 2.6 s | 2.6 s |
| `astro build` | 12.7 s | 12.7 s | 12.7 s |
| Whole `pnpm --filter seikika-site build` | 69.1 s | 25.2 s (cache emptied) | 15.4 s; 15.6 s after a page edit; 15.1 s after a `Tour.vue` edit |
| `node extensions/connectors/sandbox/check-native.mjs` | 37.6 s | 2.5 s | (not cached) |

The brief for this change measured `federation-data.mjs` at 16 s. That time did not reproduce
with a prebuilt `SEIKIKA_ORG_WASM`, where evaluating the 16 scenarios and 9 evolution presets
takes 1.5 s. The difference is probably the `cargo build` of the wasm, which this run skipped.
Under four busy loops, one on each vCPU, the sandbox script took 7.9 to 8.1 s.

## The time scale

`SEIKIKA_SANDBOX_TIME_SCALE` (default 0.05 in both CI scripts, 1 in `stdio.mjs` and in the browser)
applies these rules:

- A card's waits over 100 ms are multiplied by the scale, but never drop below 100 ms. This
  covers `sleep` and upstream latency.
- The `Live` driver's hub tick and restart backoff follow the same rule (`scaledDelay`), and the
  engine's clock runs `1 / scale` times as fast.
- Deadlines are wall-clock times and are not scaled.

The 100 ms floor came from the first try, which scaled every wait. Across 15 runs it flipped one
detail once: `flaky`'s "a cancel ends a running command" reported "finished before the cancel
arrived". Its 5 to 25 ms upstream wait had dropped to a 1 ms timer, which raced the kit's `cancel`
line. Waits that short race pipes, process starts and the hub's 100 ms batching, none of which
scale, so they keep real time.

The `deadline` chapter stays in real time. Scaled, the hub times the command out on its own clock
before the card's runtime replies at the wall-clock deadline. The verdict keeps `timed_out` but
loses its `completed` event (4 lines instead of 5).

## Verdicts

The baseline was two runs of the `main` scripts. Each later run was diffed field by field against
it (`.generated/connector-sandbox.json`; `federation.json` and `evolution.json` compared byte for
byte).

| Comparison | Result |
|---|---|
| Final scale, 10 runs | Kit results, tour verdicts, event counts and replay hashes all identical, except the known `real` race (below) in 1 run |
| Final scale, 8 runs under four busy loops | Identical, except the `real` race in 4 runs |
| `runtime` field | Differs by the `timeScale` option added to `runtime.mjs`; the browser receives that source |
| Federation, cache on and off | `federation.json` and `evolution.json` byte-identical to `main` |
| Cache hit against the cold run that filled it | `connector-sandbox.json` byte-identical |
| `check-native.mjs` | Same `ok` lines for all ten cards as `main` in real time |
| `seikika connector test` on `slow`, `flaky` and `steady`, scale 1 against 0.05 | Full output byte-identical |

There are two existing races, and neither comes from the scale:

- `real`'s "a cancel ends a running command" detail also flips between two unmodified `main`
  runs. Its offline `fetch` rejects at once, so the resync can finish before the `cancel` arrives.
  The check passes either way.
- Under CPU load, the real-time `deadline` chapter lost its `completed` event once in 4 loaded
  runs: the hub's tick marked the command `timed_out` before the card's reply was read. An
  isolated probe of that chapter under the same load gave all 10 `completed` events on both
  `main` and this branch.

## Cache

Entries live in `npm/site/node_modules/.cache/seikika-site-data/<script>/`. The key covers the
inputs below and the Node version.

- **Sandbox:** the wasm bytes, `cards.json`, `cards/*.js`, `runtime.mjs`, `stdio.mjs`, the tour
  JSON, `sim.rs`, `engine.mjs`, `driver.mjs`, the script, the cache module and the scale.
- **Federation:** the wasm bytes, `orgs/*.yaml`, `changes.yaml`, the script, the cache module and
  the `yaml` version.

On a hit, the script still copies the wasm to `public/`. To rerun the checks, set
`SEIKIKA_SITE_CACHE=off` or pass `--no-cache`; `--print` also reruns the sandbox. CI sets `CI`,
which turns the cache off. Both CI paths start cold anyway: `ci.yml` and `pages.yml` run
`pnpm install` on a fresh checkout and do not cache `node_modules`.

An edit to `cards/steady.js` missed the cache as expected.
