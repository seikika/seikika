---
date: 2026-12-16
---

# Evidence admission and coverage replay

A completed measurement with a failing rule survived replay. A missing measurement
stopped the report. These checks concern the [evidence admission design](../design/evidence-admission.md)
and the source CLI for [PR 708](https://github.com/seikika/seikika/pull/708).

## Reproduction

Run from the checkout root on Linux with the debug binaries on PATH, Rust 1.97,
Node.js 24, Python 3.12, jq and the [self-portal tools](../../.seikika/README.md).

| Check | Observation |
| --- | --- |
| [Offline example](../../examples/evidence-replay/story.md), including the missing receipt | Two records reused in both reports. API passed, worker failed. Removing the worker file stopped publication. |
| [Six-team rehearsal](../../experiments/capability-coverage/README.md) | With the live input moved away, JSON and web score evidence agreed with the independent replay. Changed plan and missing shard both failed. |
| [Assessment intake experiment](../../experiments/assessment-improvement-ab/smoke.py) | The same mixed plan could issue and receive a packet. A different digest failed even with unchanged queue contents. |
| `cargo test --locked -p seikika-cli --test evidence` | Confirmed the mixed-checkout and unrelated remote-read failures before the fix. Both now pass. |
| `mise run test:coverage-records` | Producer drift, timeout, cancellation, roster checks and native coverage mapping passed. |
| `seikika skills check .seikika/writing-skill.json site-page:PATH` | All nine rules passed on the operator CI, assessment, evidence and ratchet pages and the runner reference. |
| Official 1.0.0 schemas and the `skills-ref` 0.1.1 validator | Both operator manifests passed. All 68 skills across the two bundles passed. |

## Scope of the savings

The initial local self-portal run invoked six instrumented Rust suites once.
The stage, federation comparison, assessment queue and report gate each reused
237 records from the same five sources. The separate live control passed too.
Four independent collections of the six Rust suites would require 24 invocations.
This counts those four consumers only. Standalone tests, shell checks and other
workflows can still run the same tools. The example counts are simulated.
The authenticated cross-organization transport and storage are deployment choices.

## Adversarial checks and downstream verification

- `mise run test:evidence-replay` runs the example against both report formats
  and checks exit 2, a diagnostic naming the missing worker and empty stdout.
- `cargo test --locked -p seikika-connect -p seikika-connector-runner` reproduced
  the lost second primary SARIF location before the correction. Checks now cover
  both primary files, malformed suppressions, failed invocations and unchanged
  output. A real failed lint process produced no receipt. Restoring Ruff produced
  180 records.
- `pnpm --silent verify:package sarif` with Chromium passed manifest validation,
  the four fixture expectations, the Astro build and the browser walkthrough.
  The site's data generators also exercised the action and rollback model,
  federation scenarios, connector fault profiles and standards playground.
- The coverage parser rejected a Rust trace with a source header but no counted
  lines. The publisher rejected all four tested Git environment redirects.

## Hosted check

The [initial PR job](https://github.com/seikika/seikika/actions/runs/49880972401/job/153716167979)
at `1aff24a6` recorded six Rust execution events and one capture for each of
the five sources. Staging, federation and the gate each reused 237 records.
The ordinary PR assessment check reused 48 shell records and skipped the other
four sources because its rubrics did not read them. The four-consumer local
comparison above uses a full assessment queue. For the ordinary PR path,
three full collections would run 18 Rust suites.
