---
title: Share one collection across jobs
description: Send a pinned dataset to a second GitHub Actions job, an S3 reader, a disconnected site or a federated portal.
availability:
  requires: [distributed-inputs]
---

Run the expensive query or check in one trusted job. Let other jobs score the [same dataset](/data/formats/) without access to its original database. A **pin** is the approved SHA-256 digest of the exact `dataset.json` bytes. Send it separately from the files.

```text
Trusted producer                    Reader
  export ──► private storage ─────► verify files ───┐
  pin ─────► protected job output ► check digest ───┼─► score
  state ───► job configuration ───► check revision ─┘
```

The reader needs all three inputs. A storage account alone must never authorize a new dataset. The following steps assume one operator approves every part of the export. For independent publishers, [require signed grants](/data/trust/) on every read.

## Pass an artifact between GitHub Actions jobs

Use a private, trusted checkout of the [Seikika repository](https://github.com/seikika/seikika) with the reference portal. Start with its sample records so the first run needs no database credentials. Use isolated, disposable Linux runners with Bash, `sha256sum` and the same trusted CLI build on both runners. Check that `seikika report --help` lists `--export-dataset`.

The example trusts the protected `main` branch and both jobs. Run it only where everyone with artifact and log access may see the entire export and report, including raw fields and assessments. Never run untrusted pull request code on these runners.

1. Save the following workflow in `.github/workflows/share.yml` in your private checkout. Review the workflow and fixtures before merging.
2. Check the producer log for a dataset event with `outcome` set to `exported`. The `pin` job output carries the digest of the root file. GitHub's archive digest covers different bytes.
3. Check the reader log for `reused`, the same `sha256` and the **Acme developer portal** ownership scores. Both jobs should give `repository:checkout-web` bronze for ownership. Its [GitHub record](https://github.com/seikika/seikika/blob/main/examples/reference-portal/fixtures/github.ndjson) has `default_branch_protected` set to false, so `branch-protected` fails. Keep your [CI gate](/operators/ci/) while you compare results.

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

For your own live sources, change the portal path in both jobs and remove `--fixtures` from both. Use a [collection plan](/data/collect/) in the producer to control where work runs. For remote push sources, supply a [worker](/data/workers/) or capture the [component store](/data/snapshots/).

A commit identifies the example fixtures. For external inputs, supply an approved state that covers the actual snapshot, tool configuration and revisions. Check inventory, freshness and sharing permissions before releasing the pin.

To read an existing artifact by numeric ID, use the [GitHub origin](/data/origins/#github-actions) if its ZIP layout qualifies. The workflow above uses GitHub's download action and gives Seikika the extracted directory.

## Adapt the jobs to a private SQLite query

Use the [SQLite worker example](/data/workers/#check-the-snapshot-and-the-scores) through the second cached report. Stay in its working directory. In the producer, add the export options to the planned report. Use a fresh directory and export ID for each attempt.

```bash
seikika report . "${args[@]}" --export-dataset export --dataset-id w1 \
  --dataset-scope portal --dataset-issuer ci -o json >producer.json
pin=$(sha256sum export/dataset.json | cut -d' ' -f1)
```

Expect `reuse` for the inventory and `exported` for the dataset. Send the `export` directory and the approved pin through the separate channels above. Start the reader beside a trusted copy of the same `seikika.yaml`. Set `PIN` from the protected job output and put the export in `input`. Leave the database, worker, plan and private cache on the producer.

```bash
read_args=(--dataset input --inputs-sha256 "$PIN" --max-input-age 3600)
seikika report . --skip seikika,seikika-assessments --input-state sql:inventory-17 \
  "${read_args[@]}" -o json >reader.json
```

Keep both skips from the example. Compare `scores.quality` in the two reports. Expect gold for `project:api` and a failed rule for `project:web`. The reader adds `inputBundleSha256` with the approved pin, so the full JSON files differ.

## Transfer through S3

Use a private bucket and separate write and read roles. Install the AWS CLI on both runners. Remove the artifact upload step. In the GitHub Actions producer's export step, set `PREFIX` to a new immutable prefix such as `s3://team-private/inventory/42`. Immediately after export, before writing job outputs, upload the parts first. Publish the root only after the first command succeeds. Stop on any error.

```bash
aws s3 cp "$dst/" "$PREFIX/" --recursive --exclude dataset.json
aws s3 cp "$dst/dataset.json" "$PREFIX/dataset.json"
```

Only then release the approved pin. In the reader, keep the checkout, `base` array and `PIN` from the workflow. Replace the download action and local report command with a protected origin file and a cached read. Set `PREFIX` independently to the approved location and [configure S3 credentials](/data/origins/#s3).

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

Use the workflow's local read command with the directory on the reader. Omit `--dataset-origin`. A [retrieval cache](/data/origins/#cache-behavior) uses different names and cannot replace an export. Expired data needs a fresh approved export.

## Combine service exports across a federation

1. Define separate connectors for each account or service. For example, one worker can read issue counts and another can read incident counts. Map both to a stable service ID in the local portal. Reject missing pages and incomplete time windows in each [worker](/data/workers/).
2. In a single controller, bind each worker to its component path and connector. Include account, window, completion marker and source revisions in the approved state. Preview the [input plan](/data/plan/) with `--tree --plan-inputs`. Verify both component paths and worker selections.
3. [Export the complete tree](/data/snapshots/) and use `--tree` on the reader too. Keep one root and one origin per read. For independently produced child manifests, approve the final tree and [verify each publisher](/data/trust/). Check each component's original row times and the resulting service relations before sharing scores.

These are deployment recipes. The [local exercise](/data/learn/) and [transport tests](https://github.com/seikika/seikika/blob/main/crates/seikika-cli/tests/dataset_remote.rs) use local processes and stand-ins. Test your actual uploader, access policy and storage endpoint with sample data before moving restricted inputs.
