---
title: Share one collection across jobs
description: Send a pinned dataset to a second GitHub Actions job, an S3 reader, a disconnected site or a federated portal.
availability:
  requires: [distributed-inputs]
---

One trusted job has database access. The jobs that produce reports only need the results. Run the query in the trusted job and send the [same dataset](/data/formats/) to the others.

Send the approved SHA-256 digest of the exact `dataset.json` bytes separately. This **pin** lets each reader check which export it received.

The reader needs three inputs. A storage account alone must never
authorize a new dataset.

| Delivery | Reader check |
| --- | --- |
| Files from private storage | Verify `dataset.json` and the parts it lists. |
| Pin from a protected job output | Match the root digest against `PIN`. |
| State from trusted job settings | Match the source revision. For the fixture use `tree:$GITHUB_SHA`. |

One operator approves every part in these examples. For independent publishers,
[check each publisher's signature against your local grant](/data/trust/)
on every read. To try the transfer locally without deploying a workflow,
[start with SQLite](#adapt-the-jobs-to-a-private-sqlite-query).

## Pass an artifact between GitHub Actions jobs

Deploy this workflow in a private, trusted checkout of the
[Seikika repository](https://github.com/seikika/seikika) with its reference
portal. The sample records need no database credentials. Prepare isolated,
disposable self-hosted Linux x64 runners with Bash, `sha256sum` and the
same trusted CLI build on `PATH`. Check that `seikika report --help` lists
`--export-dataset`.

Restrict artifact and log access to people who may see the entire export
and report, including raw fields and assessments. Never run untrusted pull
request code on these runners.

Save the workflow as `.github/workflows/share.yml`. Review it and the
fixtures before merging. A push to the protected `main` branch starts
both jobs in sequence.

```yaml
name: Share a portal snapshot
on:
  push:
    branches: [main]
permissions:
  contents: read
jobs:
  collect:
    runs-on: [self-hosted, linux, x64]
    timeout-minutes: 15
    outputs:
      pin: ${{ steps.export.outputs.pin }}
      artifact: ${{ steps.export.outputs.artifact }}
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1
        with:
          persist-credentials: false
      - id: export
        shell: bash
        run: |
          dst="$RUNNER_TEMP/export"
          run_id="$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT"
          base=(examples/reference-portal --fixtures --input-state "tree:$GITHUB_SHA")
          seikika report "${base[@]}" --export-dataset "$dst" \
            --dataset-issuer ci --dataset-scope portal --dataset-id "$run_id"
          pin=$(sha256sum "$dst/dataset.json" | cut -d ' ' -f1)
          echo "pin=$pin" >> "$GITHUB_OUTPUT"
          echo "artifact=inventory-$run_id" >> "$GITHUB_OUTPUT"
      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9
        with:
          name: ${{ steps.export.outputs.artifact }}
          path: ${{ runner.temp }}/export/
          if-no-files-found: error
          retention-days: 1
  score:
    needs: collect
    runs-on: [self-hosted, linux, x64]
    timeout-minutes: 15
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1
        with:
          persist-credentials: false
      - uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333
        with:
          name: ${{ needs.collect.outputs.artifact }}
          path: ${{ runner.temp }}/input/
      - shell: bash
        env:
          PIN: ${{ needs.collect.outputs.pin }}
        run: |
          base=(examples/reference-portal --fixtures --input-state "tree:$GITHUB_SHA")
          seikika report "${base[@]}" --dataset "$RUNNER_TEMP/input" \
            --inputs-sha256 "$PIN" --max-input-age 3600
```

Check both job logs.

1. In `collect`, look for the dataset event with `outcome` set to `exported`.
   The job output `pin` carries the digest of `dataset.json`. GitHub's
   archive digest covers different bytes.
2. In `score`, the job reads the approved digest from `PIN`. Look for
   `reused` and the same `sha256` as in `collect`.
3. Both reports should give `repository:checkout-web` bronze under
   **ownership** in **Acme developer portal**. Its
   [GitHub record](https://github.com/seikika/seikika/blob/main/examples/reference-portal/fixtures/github.ndjson)
   has `default_branch_protected` set to false, so `branch-protected`
   fails. Keep your [CI gate](/operators/ci/) while comparing results.

For your own live sources, change the portal path in both jobs and remove `--fixtures` from both. Use a [collection plan](/data/collect/) in the producer to control where work runs. For remote push sources, supply a [worker](/data/workers/) or capture the [component store](/data/snapshots/).

A commit identifies the example fixtures. For external inputs, supply an approved state that covers the actual snapshot, tool configuration and revisions. Check inventory, freshness and sharing permissions before releasing the pin.

To read an existing artifact by numeric ID, use the [GitHub origin](/data/origins/#github-actions) if its ZIP layout qualifies. The workflow above uses GitHub's download action and gives Seikika the extracted directory.

## Adapt the jobs to a private SQLite query

Start at the beginning of [Run a query on a worker](/data/workers/).
Complete the second cached report. Stay in `$work` in the same Bash shell.
The `args` array still holds the plan, worker, state, skip and cache options.

Export from the producer before the rows expire. Use a fresh directory
and export ID for each attempt. Stop on any command error.

```bash
seikika report . "${args[@]}" --export-dataset export --dataset-id w1 \
  --dataset-scope portal --dataset-issuer ci -o json >producer.json &&
pin=$(sha256sum export/dataset.json) &&
pin=${pin%% *} &&
printf '%s\n' "$pin"
```

Expect `reuse` for the inventory and `exported` for the dataset. Compare
the printed pin with the dataset event's `sha256`.

Here one trusted operator controls both workspaces. Set the reader's `PIN`
from the approved producer value. Copy the trusted portal definition and
the export only. Leave the database, worker, plan and private cache behind.

```bash
PIN=$pin
mkdir reader &&
cp seikika.yaml reader/ &&
cp -R export reader/input &&
cd reader
```

For separate jobs, supply `PIN` through a protected job output and provision
the same `seikika.yaml` from a trusted checkout. Put the export in `input`.
Run the reader beside `seikika.yaml` with the original skip list and state.

```bash
read_args=(--dataset input --inputs-sha256 "$PIN" --max-input-age 3600)
seikika report . --skip seikika,seikika-assessments --input-state sql:inventory-17 \
  "${read_args[@]}" -o json >reader.json
```

Expect a `reused` event. For the local rehearsal, compare `scores.quality`
from both jobs and check the digest that replay adds to the reader's JSON.

```bash
python3 - "$PIN" <<'CHECK'
import json, sys
from pathlib import Path
producer = json.loads(Path("../producer.json").read_text())
reader = json.loads(Path("reader.json").read_text())
assert reader["inputBundleSha256"] == sys.argv[1]
scores = reader["scores"]["quality"]
assert scores == producer["scores"]["quality"]
print(scores)
CHECK
```

Expect gold for `project:api` and a failed `critical` rule for `project:web`.
Return to the checkout with `cd "$repo"` and remove the private `$work`
directory after inspection.

## Transfer through S3

Start from the [GitHub Actions workflow](#pass-an-artifact-between-github-actions-jobs).
Use a private bucket and separate write and read roles. Install the AWS CLI
on both runners. Remove the artifact upload step. In the producer's export
step, set `PREFIX` to a new immutable prefix such as `s3://team-private/inventory/42`.

Insert these commands immediately after export, before writing the job
outputs. Upload the parts first. Publish `dataset.json` only after all
uploads succeed. Then write the job outputs to release the pin.

```bash
aws s3 cp "$dst/" "$PREFIX/" --recursive --exclude dataset.json || exit 1
aws s3 cp "$dst/dataset.json" "$PREFIX/dataset.json" || exit 1
```

In the reader, keep the checkout, `base` array and `PIN` from the workflow. Replace the download action and local report command with a protected origin file and a cached read. Set `PREFIX` independently to the approved location and [configure S3 credentials](/data/origins/#s3).

```bash
umask 077
origin="$RUNNER_TEMP/origin.json"
printf '{"kind":"s3","prefix":"%s"}\n' "$PREFIX" > "$origin"
remote=(--dataset "$RUNNER_TEMP/cache" --dataset-origin "$origin")
seikika report "${base[@]}" "${remote[@]}" --inputs-sha256 "$PIN" --max-input-age 3600
```

Expect the same `reused` event. On an expired dataset, unexpected state or missing object, stop and verify the producer run. Collect again under a new prefix if necessary. Never derive a replacement pin from the download. Delete private copies when the retention period ends.

## Move inputs to a disconnected site

Transfer the complete export directory, including `dataset.json`, through approved encrypted storage. Transfer the trusted portal, packages and matching CLI as well. Provision the approved pin, state, age limit and any current grants separately. Check the reader's clock. If you cannot establish current authorization at the site, stop the import.

For the reference portal fixture, start at the trusted checkout root
with the export in `input`. Set `PIN` to the approved digest and `STATE`
to the approved `tree:` revision. Use Bash and the same CLI as the producer.

```bash
source_args=(--fixtures --input-state "$STATE" --dataset input)
seikika report examples/reference-portal "${source_args[@]}" \
  --inputs-sha256 "$PIN" --max-input-age 3600
```

Check for `reused`, the matching digest and bronze ownership for
`repository:checkout-web`. A [retrieval cache](/data/origins/#cache-behavior)
uses different names and cannot replace an export. Expired data needs a fresh
approved export. For a tree, use the [directory replay](/data/snapshots/).

<a id="combine-service-exports-across-a-federation"></a>

## Collect several services in one tree

Each read takes one root manifest and at most one origin. The CLI cannot
merge unrelated archives. Choose the route that fits the inputs you have.

### Collect from multiple services

1. Define separate connectors for each account or service. One worker can
   read issue counts and another can read incident counts. Map both to a
   stable service ID. Reject missing pages and incomplete time windows
   in each [worker](/data/workers/).
2. In one controller, bind each worker to its component path and connector.
   Include account, window, completion marker and source revisions in the
   approved state. Preview the [input plan](/data/plan/) with `--tree --plan-inputs`.
   Verify both paths and worker selections.
3. [Export the complete tree](/data/snapshots/) and use `--tree` on the reader.
   Check each component's original row times and the resulting service
   relations before sharing scores.

### Accept independently produced components

Use a producer that understands the [tree format](/data/formats/#complete-snapshot).
Have the publishers sign [detached attestations](/data/grants/#signature-bytes)
for the agreed reader and path, children first. The parent producer includes
each child's manifest digest under its component key before signing the
parent. Place the digest-named manifests and all referenced parts beside
`dataset.json`. The reader approves the final root independently and
[checks local grants and signatures](/data/trust/#enroll-publishers-and-approve-inputs).

The [signing example](https://github.com/seikika/seikika/blob/main/examples/input-workers/sign.py)
builds a child and parent from one controlled fixture. If the teams supply
only public reports, [compose those reports](/concepts/federation/#share-a-standard-across-reports).

These are deployment recipes. The [local exercise](/data/learn/) and [transport tests](https://github.com/seikika/seikika/blob/main/crates/seikika-cli/tests/dataset_remote.rs) use local processes and stand-ins. Test your actual uploader, access policy and storage endpoint with sample data before moving restricted inputs.
