---
title: Reuse test results and connector records
description: Turn saved LCOV and SARIF files into inputs for CI, reuse a local inventory and decide which sources still need to run.
availability:
  requires: [distributed-inputs]
---

Choose the handoff that matches the work you already did. Each report still
maps records and evaluates your rules.

| What you have | What to give `seikika report` | What happens on a miss |
| --- | --- | --- |
| A test or lint job with verified outputs | `--observations` and `--collection require-existing` | A missing packet stops the report. |
| A connector that you can run here or [on a worker](/data/workers/) | `--input-plan` with `prefer-existing` and `--input-cache` | An empty slot without a pin triggers collection. |
| All the inputs for a tree, ready to [share across jobs](/data/share/) | `--dataset` with an independent pin and age limit | Missing inputs stop replay. |

Use one path per report. In particular, `--collection` sets the policy for
[observation files](/operators/observations/). It can't control the private
[input planner](/data/plan/). Even with `prefer-existing` neither path
silently replaces a broken pinned input.

Start each recipe in Bash at the root of a trusted
[Seikika checkout](https://github.com/seikika/seikika) on Linux. Use Python 3.11
or later and a [source build](/start/install/#build-from-source) on your path.
For the second recipe, check that `seikika report --help` lists `--input-plan`
and install the matching Runner connector beside `seikika`.

## Score saved coverage and lint files in CI

Use the [example controller](https://github.com/seikika/seikika/tree/main/examples/portable-observations)
to convert line coverage for `app.py` and a Ruff scan of that same file.
Only this rehearsal simulates the revision, attempt, times and exit codes.

```bash
cd examples/portable-observations
work=$(mktemp -d)
now=$(date +%s)
job=(--revision demo --attempt "demo-$now")
job+=(--coverage-time "$((now - 30))" --coverage-exit 0)
job+=(--ruff-time "$now" --ruff-exit 0 --ruff-target app.py)
pin=$(python3 -B prepare.py . "$work/export" "${job[@]}")
```

```text
CI job                  Controller                  Report
test ──► LCOV ────────► coverage packet ──┐
                                          ├───────► file:app.py
Ruff ──► SARIF ───────► lint packet ──────┘            ├── covered
                        plan + approved pin            └── clean
```

The controller writes two packets and `plan.json`. It prints the SHA-256 of
the plan into `pin`. Here one shell controls both ends. In CI, send the export
directory to the reader. Deliver the authorized pin and revision independently
through a protected channel. Run trusted code at both ends.

```bash
packets=(--observations "$work/export/plan.json" --observations-sha256 "$pin")
packets+=(--observation-state tree:demo --collection require-existing)
seikika report . --skip seikika,seikika-assessments -o json "${packets[@]}" >"$work/scores.json"
python3 -c 'import json,sys; print(json.load(sys.stdin)["scores"])' <"$work/scores.json"
```

Look for two `reused` events on standard error and a `gold` score for
`file:app.py`. You can repeat the report without running tests or Ruff.
The one-hour age limit still starts at each original measurement.

| Before preparation | Packet | Result in `scores.quality` |
| --- | --- | --- |
| `coverage.lcov.txt` lists three hits on three executable lines | `coverage` | `covered` passes |
| `ruff.sarif` lists no findings for the verified scan | `lint` | `clean` passes |

Run `python3 -B smoke.py -v` to check the failure paths. All five tests should
pass. A missed line or a Ruff finding gives a report with a failing rule.
A changed packet stops the report with exit 2. Check both the exit status
and the rules before accepting a build.

For your own job, verify the original tool versions, options, targets, exit
codes and times. Use a unique attempt and a revision covering every effective
input. Check the executable lines against an independent list. An empty SARIF
result alone can't prove that Ruff scanned a file. Adapt the controller to
your inventory before using it on other files. Keep raw results private.

## Reuse a local inventory across reports

Use the [payments example](https://github.com/seikika/seikika/tree/main/examples/mixed-software-inventory)
to cache five kinds of records from one Runner job. Start a fresh shell at
the checkout root.

```bash
cd examples/mixed-software-inventory
work=$(mktemp -d)
mkdir "$work/cache"
echo "$work"
```

In that temporary directory, save this as `plan.json`. List the external IDs
that the job must return, including records that no rule scores directly.

```json
{
  "format": "seikika.inputs/1",
  "policy": "prefer-existing",
  "sources": [{
    "component": ".",
    "connector": "inventory",
    "procedure": "inventory.v1",
    "maxAgeSeconds": 300,
    "expected": {
      "service": ["service:payments-api"],
      "library": ["library:payments-client"],
      "workflow": ["workflow:release"],
      "datastore": ["datastore:ledger"],
      "registration": ["registration:prod-17"]
    }
  }]
}
```

Here Runner reads just one fixed file. Use its digest for the state and
preview each report before running it.

```bash
state=$(sha256sum fixtures/inventory.ndjson | cut -d' ' -f1)
args=(--input-state "tree:$state" --input-plan "$work/plan.json")
args+=(--input-cache "$work/cache" --skip seikika,seikika-assessments)
seikika report . "${args[@]}" --plan-inputs
seikika report . "${args[@]}" -o json >"$work/first.json"
seikika report . "${args[@]}" --plan-inputs
seikika report . "${args[@]}" -o json >"$work/second.json"
cmp "$work/first.json" "$work/second.json"
```

| Report | Preview action | What runs | What to check |
| --- | --- | --- | --- |
| First | `run` | Runner reads `fixtures/inventory.ndjson` | `input-stored` gives the digest |
| Second within five minutes | `reuse` | Seikika checks the local records | `cmp` prints nothing |

Both examples skip two built-in connectors to isolate the job. Skips can leave
rules unknown. Check your own dependencies before copying those flags.
Remove each private temporary directory after use.

## Split work across a portal tree

1. Preview your own tree with `seikika report . --tree --plan-inputs`.
   Use its component keys and connector names in your plan.
2. Give the plan a default policy. Set `policy` on individual sources to
   override it. For example, use `live` for a root inventory,
   `require-existing` for a costly test job in `./api` and `prefer-existing`
   for a [SQL worker](/data/workers/) in `./ops`. Populate the test slot
   with `refresh` before requiring it.
3. Compute a new [input state](/data/plan/#choose-the-state) whenever an
   effective input changes. Preview again with the same flags you will use
   for the report, including `--tree`, the plan, state, cache and any worker
   bindings. Check each action and reason before dropping `--plan-inputs`.
4. If a source unexpectedly runs, compare the two task IDs. A different ID
   means a different slot. Check the state, manifest, procedure and worker
   binding. For a blocked preview, check the [policy and pin](/data/plan/)
   before refreshing. Preserve the old digest for investigation.

For a tree with entire components in a store, follow
[private capture and replay](/data/snapshots/). To move results to an
independent reader, [export a dataset](/data/share/) instead of copying the
local cache. See the [format reference](/data/formats/) for each handoff.
