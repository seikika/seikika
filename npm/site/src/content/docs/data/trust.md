---
title: Verify independent dataset publishers
description: Check a signed sales inventory against a local grant, test denial on a warm cache and rotate a publisher key.
availability:
  requires: [distributed-inputs]
---

Use this guide when another team publishes part of your portal tree.
Give Sales permission to report the tier of `project:api` while keeping the
project name under your control. Require a [local grant](/data/grants/)
for every component, including the root.

You need a protected reporting job that controls its command line, portal
definitions and policy. A user who can drop `--dataset-grants` can request
ordinary dataset reads without verifying signatures. Those reads require
a uniform publisher identity and still reject this mixed-identity example. Keep the grants flag mandatory
when a job accepts independent publishers.

## Check the handoff locally

Use a trusted checkout of Seikika on Linux with Python 3.11 or later, OpenSSL 3
with Ed25519 support and the matching CLI on your path. From the repository
root, check that `seikika report --help` lists `--dataset-grants`. Run the
[signing example](https://github.com/seikika/seikika/blob/main/examples/input-workers/sign.py).

```sh
python3 -B examples/input-workers/sign.py
```

The example creates two temporary keys, a parent portal and its sales
component. Both publishers sign for `declared:example.org/reader`. The
reader verifies both signatures before scoring the tree.

| Who hands off data | What the next party checks |
| --- | --- |
| Sales → parent | Sales signs the manifest at `./sales` for state `sql:sales-15`. The parent includes its exact digest. |
| Parent → reader | The parent signs the root at `.` for state `tree:inventory-17`. The reader checks the approved root digest and both grants. |

Expect one passing test. After the first read the example empties the
source directory. All later checks use cached bytes and current grants.

| Change after the first accepted read | Expected result |
| --- | --- |
| Change the reader ID | Exit 2. The signatures name a different reader. |
| Let Sales sign without naming the parent | Exit 2. The route omits an intermediary. |
| Require `name` to equal `other` | Exit 2. The signed row still says `api`. |
| Revoke the sales key | Exit 2, even with the files cached. |
| Enroll a new sales key and sign again | Both scorecards match the original export. |

If the CLI accepts a forbidden read, stop deployment. Check that the reader
loads the intended grants file and uses the correct CLI. The example controls both
sides in a temporary directory and removes it on exit. It needs no network
or permanent credentials.

## Enroll publishers and approve inputs

1. Authenticate the reader in your job runner. Assign stable reader and
   publisher IDs. Each publisher generates an Ed25519 key pair in its
   protected signing environment. In the example, OpenSSL writes each
   private key directly to a file in a private temporary directory. Keep
   private keys with publishers. Verify ownership and register the raw
   public key through an authenticated channel independent of the dataset.
2. Prepare your local grants from the expected inventory. Audit how fields
   map to identities, relations, permissions and scores. The example builds
   project IDs from `record.name`, so it fixes `name` even though the raw
   ID is already `project:api`. Pin complete parts if other fields could
   redirect access. Compare source times with your freshness requirement.
3. Have each publisher approve its own manifest, audience and forwarding
   path. Sign children first. Include each child digest in its parent before
   signing the parent. Copy only the detached
   [attestations](/data/grants/#signature-bytes) from publishers into your
   protected file. Set grants, revocations and local deadlines yourself.
4. Approve the complete tree. Deliver its expected root digest and source
   state to the reader separately from the download. In the example the
   test computes both locally because it creates every input.

## Run the protected read

In Bash, start beside your trusted `portal` directory. Set `PIN` to the
approved root SHA-256, `STATE` to its expected state and `POLICY` to the
private grants file. Put the [complete tree](/data/snapshots/) in `data`.
Match the original selection. Add `--fixtures` only for a fixture export.

```bash
approved=(--inputs-sha256 "$PIN" --input-state "$STATE" --max-input-age 3600)
seikika report portal --tree --dataset data --dataset-grants "$POLICY" "${approved[@]}"
```

Check the `reused` event on standard error and inspect the child scores.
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

For rotation, verify the replacement key, update every grant for that
publisher and obtain fresh signatures. Keep the old key revoked. Repeat
the acceptance and denial checks before resuming. Roll back a reader only
to a [compatible version](/data/compatibility/) that enforces the policy.
