---
title: Reuse test results and connector records
description: Turn saved LCOV and SARIF files into inputs for CI, reuse a local inventory and decide which sources still need to run.
availability:
  requires: [distributed-inputs]
---

Five reports need the same query result. Run the query once on this machine, then let each report map the records and evaluate its own rules. A **pin** identifies the file you approved by its SHA-256 digest.

| What you have | How to reuse it |
| --- | --- |
| Saved coverage and lint files | [Prepare observation packets](#score-saved-coverage-and-lint-files-in-ci). A missing packet stops the report. |
| A local connector | [Cache its records](#reuse-a-local-inventory-across-reports). With `prefer-existing`, Seikika runs the connector if the entry is absent and the plan specifies no digest. |
| A database query | [Bind a worker](/data/workers/) to run the query where it has access. |
| All the inputs for another job | [Share a dataset](/data/share/) with an independent pin and age limit. Missing inputs stop replay. |

Use one path per report. In particular, `--collection` sets the policy for
[observation files](/operators/observations/). It can't control the private
[input planner](/data/plan/). Even with `prefer-existing` neither path
silently replaces a broken pinned input.

## Before you start

Start each recipe in Bash at the root of a trusted
[Seikika checkout](https://github.com/seikika/seikika) on Linux. Use Python 3.11
or later and a [source build](/start/install/#build-from-source) on your path.
For the second recipe, check that `seikika report --help` lists `--input-plan`
and install the matching Runner connector beside `seikika`. Keep its absolute
directory on `PATH` when you change directories. Stop on any command error.

Both examples skip the two reserved connectors `seikika` and
`seikika-assessments` to isolate the job. Check your dependencies before
copying those flags. Skipping a connector can leave rules unknown.

## Score saved coverage and lint files in CI

From the [checkout root](#before-you-start), use the [example controller](https://github.com/seikika/seikika/tree/main/examples/portable-observations)
to convert line coverage for `app.py` and a Ruff scan of that same file.
Only this rehearsal simulates the revision, attempt, times and exit codes.

```bash
repo=$PWD
cd examples/portable-observations &&
work=$(mktemp -d) &&
printf '%s\n' "$work" &&
now=$(date +%s) &&
job=(--revision demo --attempt "demo-$now") &&
job+=(--coverage-time "$((now - 30))" --coverage-exit 0) &&
job+=(--ruff-time "$now" --ruff-exit 0 --ruff-target app.py) &&
pin=$(python3 -B prepare.py . "$work/export" "${job[@]}")
```

The controller writes two observation packets and `plan.json`. The shell
saves the plan's SHA-256 digest in `pin`. Here one shell controls both ends.
In CI, send the export directory to the reader. Deliver the approved pin and
revision separately through a protected channel. Run trusted code at both ends.

```bash
packets=(--observations "$work/export/plan.json" --observations-sha256 "$pin")
packets+=(--observation-state tree:demo --collection require-existing)
seikika report . --skip seikika,seikika-assessments -o json "${packets[@]}" >"$work/scores.json" &&
python3 -c 'import json,sys; print(json.load(sys.stdin)["scores"])' <"$work/scores.json"
```

Look for two `reused` events on standard error. Both rules contribute to
one `gold` score for `file:app.py` in `scores.quality`.
The one-hour age limit still starts at each original measurement.

| Saved measurement | Packet and rule |
| --- | --- |
| `coverage.lcov.txt` shows three hits on three executable lines | `coverage` supplies the count. `covered` passes. |
| `ruff.sarif` shows no findings for the verified scan | `lint` supplies the count. `clean` passes. |

Run `python3 -B smoke.py -v` to check the failure paths. All five tests should
pass. A missed line or a Ruff finding gives a report with a failing rule.
A changed packet stops the report with exit 2. Check both the exit status
and the rules before accepting a build.

For your own job, verify the original tool versions, options, targets, exit
codes and times. Use a unique attempt and a revision covering every effective
input. Check the executable lines against an independent list. An empty SARIF
result alone can't prove that Ruff scanned a file. Adapt the controller to
your inventory before using it on other files. Keep raw results private.

Return to the checkout with `cd "$repo"` and remove the private directory
printed at setup after you inspect the scores.

## Reuse a local inventory across reports

Use the [payments example](https://github.com/seikika/seikika/tree/main/examples/mixed-software-inventory)
to cache five kinds of records from one Runner job. Start at the
[checkout root](#before-you-start). Keep this shell in
`examples/mixed-software-inventory` after changing directories.

```bash
repo=$PWD
cd examples/mixed-software-inventory &&
work=$(mktemp -d) &&
mkdir "$work/cache" &&
echo "$work"
```

Save the plan as `$work/plan.json`. List the external IDs
that the job must return, including records that no rule scores directly.

```bash
cat >"$work/plan.json" <<'JSON'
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
JSON
```

Here Runner reads just one fixed file. Use its digest for the state and
preview each report before running it.

```bash
(
  set -eo pipefail
  state=$(sha256sum fixtures/inventory.ndjson | cut -d' ' -f1)
  args=(--input-state "tree:$state" --input-plan "$work/plan.json")
  args+=(--input-cache "$work/cache" --skip seikika,seikika-assessments)
  seikika report . "${args[@]}" --plan-inputs
  seikika report . "${args[@]}" -o json >"$work/first.json"
  seikika report . "${args[@]}" --plan-inputs
  seikika report . "${args[@]}" -o json >"$work/second.json"
  python3 - "$work/second.json" <<'CHECK'
import json, sys
with open(sys.argv[1]) as report:
    service = json.load(report)["scores"]["source-location"]["service:payments-api"]
print(service)
assert service["level"] == "bronze" and service["rules"]["source-declared"] == "pass"
CHECK
  cmp "$work/first.json" "$work/second.json"
)
```

1. The first preview shows `run`. Runner reads `fixtures/inventory.ndjson`.
   Look for the cache digest in `input-stored` on standard error.
2. Within five minutes the second preview shows `reuse`. Check the
   `source-location` score for `service:payments-api`. Expect `bronze`
   with `source-declared` passing, then a silent `cmp`.

If the preview blocks, check `$work/plan.json` and the cache directory.
For an expired entry, confirm the intended state before using the
[`refresh` policy](/data/plan/#policies). Return with `cd "$repo"` and
remove the printed temporary directory when finished.

## Split work across a portal tree

1. Preview your own tree with `seikika report . --tree --plan-inputs`.
   Use the component paths and names of [eligible connectors](/data/plan/#plan-document).
   The preview also lists work outside the plan. For example, the Payments
   preview without skips includes `inventory`, `seikika` and `seikika-assessments`.
   List only `inventory` in the plan. The two reserved connectors still run
   unless you skip them. Listing either one blocks the plan.
2. List every eligible source exactly once even when it uses the default policy.
   Set `policy` on a source to override that default. For example, use `live` for a root inventory,
   `require-existing` for a costly test job in `./api` and `prefer-existing`
   for a [SQL worker](/data/workers/) in `./ops`. Run the test job once
   with `refresh` to create the cache entry.
3. Compute a new [input state](/data/plan/#choose-the-state) whenever an
   effective input changes. Preview again with the same flags you will use
   for the report, including `--tree`, the plan, state, cache and any worker
   bindings. Check each action and reason before dropping `--plan-inputs`.
4. If a source unexpectedly runs, compare the two task IDs. A different ID
   means a different cache entry. Check the state, manifest, procedure and worker
   binding. For a blocked preview, check the [policy and pin](/data/plan/)
   before refreshing. Preserve the old digest for investigation.

For a tree with entire components in a store, follow
[private capture and replay](/data/snapshots/). To move results to an
independent reader, [export a dataset](/data/share/) instead of copying the
local cache. See the [format reference](/data/formats/) for each handoff.
