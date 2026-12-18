---
title: Verify independent dataset publishers
description: Check a signature from Sales against a local grant, test denial with cached data and rotate a publisher key.
availability:
  requires: [distributed-inputs]
---

As the portal operator, you can let Sales report the tier of `project:api`
while keeping the project name under your control. Each publisher signs
the digest of its dataset manifest and the terms for delivering it.
You decide which publishers, records and fields to accept in a
[local grant](/data/grants/) for each component, including the root.

Protect the reporting job's command line, portal definitions and policy.
Keep `--dataset-grants` mandatory on every read from independent publishers.
Without that flag the CLI can accept an unsigned tree whose components
share the root identity. The Sales example uses different identities,
so a read without the flag fails.

## Check the handoff locally

Use a trusted checkout of Seikika on Linux with Python 3.11 or later, OpenSSL 3
with Ed25519 support and a matching CLI. Put the absolute path to the CLI
directory on `PATH`. From the repository root, check that
`seikika report --help` lists `--dataset-grants`. If it doesn't, [build from source](/start/install/#build-from-source). Run the
[signing example](https://github.com/seikika/seikika/blob/main/examples/input-workers/sign.py).

```sh
python3 -B examples/input-workers/sign.py
```

Look for one passing test (`OK`) and this line.

```text
Accepted the rotated key with the same cached data.
```

The script creates a parent portal and a Sales component. Both publishers
sign for `declared:example.org/reader`. The reader verifies both signatures
and scores `project:api` in each portal. The `critical` rule requires tier 1.

| Signing order | Input revision and result |
| --- | --- |
| 1. Sales at `./sales` | At `sql:sales-15` the project has tier 2. The rule fails. |
| 2. Parent at `.` | At `tree:inventory-17` the project has tier 1. It earns gold. |

Sales signs first with its own key. Its signature lists the forwarding
route from the root to the immediate parent. The list here contains only
`["declared:example.org/ci"]`. The parent signs with a separate key
after including the Sales digest. Its own ancestor list is `[]`.

After the first read the script empties the source directory. It checks
each result below internally, using cached bytes and the current policy.

| Change after the first accepted read | Expected result |
| --- | --- |
| Change the reader ID | Exit 2. The signatures name a different reader. |
| Let Sales sign without naming the parent | Exit 2. The route omits an intermediary. |
| Require `name` to equal `other` | Exit 2. The signed row still says `api`. |
| Revoke the Sales key | Exit 2 with `revoked or conflicting dataset publisher key`. |
| Enroll a new Sales key and sign again | The parent still earns gold. The Sales rule still fails. |

If the CLI accepts a forbidden read, stop deployment. Check that the reader
loads the intended grants file and uses the correct CLI. This local test
needs no network or permanent credentials. It deletes its keys, policy
and data on exit.

## Enroll publishers and approve inputs

For deployment, supply your own signing environment, policy and dataset. Each read takes one root manifest. Your publishing process
assembles the tree before the CLI reads it. The
[Sales example](https://github.com/seikika/seikika/blob/main/examples/input-workers/sign.py#L176-L208)
builds a parent from a controlled fixture.

1. Authenticate the reader in your job runner. Assign stable IDs to the
   reader and each publisher. Each publisher generates an Ed25519 key pair
   and keeps the private key. Verify ownership and register the raw public
   key through an authenticated channel independent of the dataset.
2. Create one entry in `grants` per component path. In the example these
   paths are `.` and `./sales`. The portal declares the component key
   `sales` even though its directory is `service`. Set each publisher's
   permitted state, issuer, scope and deadline. Maintain your own revocation list.
3. Set [part permissions](/data/grants/#part-permissions) from the expected
   inventory. Check how fields affect identities, relations, access and scores.
   The example builds project IDs from `record.name`, so it fixes `name`
   to `api` even though the raw ID is already `project:api`. Pin the exact
   bytes of sensitive parts, including native fields, reviews and public receipts.
4. Have each child publisher sign for the intended reader and route.
   The parent includes each child's exact manifest digest in its own
   `parts` list before signing. Place the child manifest under
   `<sha256>.json` beside `dataset.json` with all referenced parts.
5. Put each publisher's detached [attestation](/data/grants/#signature-bytes)
   in `attestations` under the matching path. The Sales tree requires
   both `.` and `./sales` in each map. Verify the full inventory and original
   measurement times before approving the tree. Deliver the approved root
   digest and source state separately from the download.

## Run the protected read

In Bash, start beside your trusted `portal` directory after
[enrolling the publishers](#enroll-publishers-and-approve-inputs). Set `PIN` to the
approved root SHA-256, `STATE` to its expected state and `POLICY` to the
private grants file. Put the [complete tree](/data/snapshots/) in `data`.
Match the original selection. Add `--fixtures` only for a fixture export.

```bash
approved=(--inputs-sha256 "$PIN" --input-state "$STATE" --max-input-age 3600)
seikika report portal --tree --dataset data --dataset-grants "$POLICY" "${approved[@]}"
```

Check the dataset event on standard error. Its `outcome` should be `reused`
and its `sha256` should match `PIN`. Check the portal count and compare
the child scores with the approved export. A failing rule can still be
the expected result, as it was for Sales.

For [remote reads](/data/origins/), give `--dataset` a separate private
cache and add `--dataset-origin`. A cache hit still requires permission.
On exit 2, isolate the files and [check the refusal](/data/diagnose/).
Never retry without grants or remove a required portal identity check.
Restrict access to raw files and derived reports, including HTML and
job logs. A signature can authorize more than one read until expiry or
revocation. Obtain new signatures for a different reader or route.

## Rotate or withdraw access

Pause affected jobs. To revoke access, add the old public key to
`revokedKeys` and withdraw the approved root pin. Stop in-flight imports
because each reads policy once. Remove cached and derived copies according
to your retention policy. Revocation cannot recall shared plaintext.

For rotation, test the steps in an isolated job with the same approved bytes.

1. Add the old key to `revokedKeys` while the grant still names that key.
   Try the old attestation. Expect `revoked or conflicting dataset publisher key`.
2. Verify the replacement key, update every grant for that publisher and
   obtain fresh signatures. Keep the old key revoked.
3. Confirm the new signatures reproduce the expected scores. Repeat the
   other denial checks before resuming.

Roll back a reader only to a [compatible version](/data/compatibility/)
that enforces the policy.
