---
date: 2026-12-18
---

# Data recovery

Revoking storage access alone left a warm cache readable. The controller
rejected the same cached bytes after revoking a publisher key. Keep current
[grants](../design/dataset-trust.md) outside the recovered data. Erase
cached copies when access ends.

These maintainer checks used synthetic data on Linux with Python 3.12.14
and OpenSSL 3.5.7. I ran them on `8b2e3459` with these changes and a
development CLI with worker, origin and grant support. That CLI reported
0.14.0 and included changes after the 0.14.0 release. Run from a trusted
checkout with the source CLI and tools on PATH.

## Signed tree on local S3 storage

```sh
python3 -B examples/input-workers/s3.py -v
```

One [test](../../examples/input-workers/s3.py) passed. It created a
single Garage node on loopback and separate write and read keys. A
writer sent the parts over local HTTP. The [S3 reader](../../crates/seikika-cli/src/report/bundle/dataset/remote/adapters.rs)
invoked the AWS CLI against a test TLS endpoint that forwarded requests
to Garage. A private launcher added only the test CA to the AWS command.
The test passed only disposable AWS settings to the reader. The TLS
endpoint interrupted a download by closing a successful response
halfway through its body.

| Check | Observed result |
| --- | --- |
| Stop between uploading parts and publishing the manifest | Garage returned 404. The report stopped with exit 2 and an empty cache. |
| Finish publication and try to upload with the read key | Garage refused the write with `AccessDenied`. |
| Cut the manifest download short, then retry with the complete body | Exit 2 and an empty cache, then the original root and child scores. The cache directory mode was `0700`. |
| Remove storage read permission with a complete cache | The report succeeded without another storage request. |
| Revoke the child publisher key, then sign with the enrolled replacement | Exit 2, then the original scores. Both reads used only the cache. |
| Delete the cache, then restore bucket permission after a refused read | Garage returned 403 before restoration. A fresh download reproduced both scores. |

The fixture keeps the pin and grants separate from storage. It publishes
only parts referenced by the signed manifests. Cleanup stops the server
and removes the temporary directory containing its database, keys and
cache. It does not certify secure erasure or provider retention.

## Worker, federation and database failures

```sh
python3 -B examples/input-workers/lab.py all
python3 -B examples/input-workers/sign.py -v
python3 -B examples/portable-observations/federation.py -v
```

- The [SQL lab](../../examples/input-workers/lab.py) stopped with exit 2
  before any inventory query or published manifest when the worker command
  was missing. The restored worker read once. A second checkout replayed
  without the database and recovered from cache corruption in a new directory.
- The [signature exercise](../../examples/input-workers/sign.py) rejected
  a wrong reader, wrong forwarding route, disallowed field and revoked key.
  Rotation restored access.
- The [private checkpoint](../../examples/portable-observations/federation.py)
  contained the restricted value `private-case`. Neither public result
  contained it. Wrong state, expiry and altered bytes stopped replay.

Set `SEIKIKA_PREVIOUS_BIN` to the absolute path of the 0.12.1 release
CLI for the middle portal. Set `PGBIN` to the PostgreSQL 16 binary
directory. Use a non-root account and a disposable private socket.

```sh
python3 -B experiments/evidence-contract/operation.py
python3 -B experiments/evidence-contract/operation.py --postgres
```

Both [database trials](../../experiments/evidence-contract/operation.py)
passed with SQLite and PostgreSQL 16.16. An interrupted transaction left
the original rows. Restoring a backup recovered the original digest.
The later reader policy still rejected that generation. Advancing to a
fresh epoch restored evaluation. A three-level federation retained the
expected scores through the older portal reading a published report.

## Scope and permission

The recovery reviewer checked local execution of unmodified
[Garage 2.1.0](https://git.deuxfleurs.fr/Deuxfleurs/garage/src/tag/v2.1.0/LICENSE)
under AGPLv3 section 2 and [AWS CLI 1.46.3](https://pypi.org/project/awscli/1.46.3/)
under [Apache 2.0](https://www.apache.org/licenses/LICENSE-2.0) sections 2
and 4 before running the test. The tools ran locally with disposable
credentials. We distribute neither tool. Recheck terms before changing
that scope.

One operator controlled all roles. This test used no hosted AWS account,
external identity provider, remote scheduler or production backup.
Operators still need to verify IAM boundaries, key custody, cancellation
of abandoned jobs and deletion of cached and retained copies in their
own environment. These results apply to [read-only retrieval](../design/dataset-transport.md)
under the [pinned manifest decision](../decisions/D01MA3Z6KGVYKDSGGEX0YFN07RV.md).
