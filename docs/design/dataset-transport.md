# Read a dataset from a trusted origin

**Status — Opt-in retrieval in builds with `--dataset-origin`.** The box uses
[dataset v1](portable-datasets.md) for interchange. Origin settings
and cache layout are [local to the build](data-maintenance.md).

One inventory job can run SQL once and share a private export with local
reports and CI. Publish the flat directory under a unique prefix and upload
`dataset.json` last. The producer may use the existing
[store adapters](evidence-contract.md#choose-the-store-for-each-component)
with `--input-stores` at capture time. A reader needs no database access.

## Authorize a read

Approve the entire dataset, including all children and restricted fields.
Deliver its root digest, expected state and age limit through a trusted
channel. The job that approves access must check current grants before
**each** read. Never accept the digest, settings, executable or credentials
from a dataset or an untrusted pull request.

For example, put these settings in a protected file outside the checkout.

```json
{"kind":"http","base":"https://inventory.example/exports/42","tokenEnv":"INVENTORY_READER"}
```

Give the reporting job a short-lived read token in `INVENTORY_READER`.
Set `APPROVED_SHA256` to the approved lowercase SHA-256 of `dataset.json`.
For a portal that consumes the export, run the following command.

```sh
seikika report . --dataset /private/inventory-cache \
  --dataset-origin /private/origin.json \
  --inputs-sha256 "$APPROVED_SHA256" --input-state sql:inventory-42 \
  --max-input-age 3600
```

Match the local portal, selection and profile to the approved export. For
a tree, include `--tree` and approve every component. For an ordinary local
export, omit `--dataset-origin` and pass its directory directly to `--dataset`.

## Choose an origin

Supply one regular JSON file up to 64 KiB. Relative paths start in the
invocation directory. Keep credentials out of settings, paths and arguments.
Control the working directory, installed tools, `PATH` and environment.

| Kind | Example settings | Requirements |
| --- | --- | --- |
| Directory | `{"kind":"directory","path":"/mnt/exports/42"}` | Stable, separate, private directory of regular files. |
| HTTP | `{"kind":"http","base":"https://inventory.example/42"}` | Direct GET, status 200. Optional `tokenEnv` selects a bearer token for HTTPS. |
| S3 | `{"kind":"s3","prefix":"s3://inventory/42","endpoint":"https://objects.example"}` | AWS CLI. Omit `endpoint` for AWS. Set the region and access keys with an optional session token, or use web identity and a role. |
| GitHub Actions | `{"kind":"github","repository":"team/repo","artifactId":24}` | GitHub CLI, `GH_TOKEN` or `GITHUB_TOKEN` with Actions read access, and Python 3. Use the numeric artifact ID on github.com. |
| Command | `{"kind":"command","argv":["/opt/bin/read-export","42"],"env":["READ_TOKEN"]}` | Trusted operator code. The executable receives one extra argument with the exact file name. Write only its bytes to standard output and exit zero. |

HTTP refuses redirects, embedded credentials, query strings and fragments.
It ignores proxy settings. Only numeric loopback addresses allow plain HTTP
for local tests, without credentials. S3 uses `aws s3 cp` and accepts HTTPS
endpoints. Use simple prefix segments with letters, digits, dots, underscores
and hyphens. CLI adapters get a restricted environment. A custom command gets
`PATH` and only the variables named in `env`. It runs directly without a
shell. **Isolate trusted commands externally.** They have the job's file
and network access.

For Actions, upload the directory contents at the archive root. Seikika
downloads one ZIP per read with cache misses. A single isolated Python
process opens its index once and looks up exact names without extracting
paths. Use a flat, single-disk ZIP with unique names,
stored or deflated files, no archive comment and no ZIP64. Limits are
128 MiB for the archive, 1 MiB for its index and 4,096 entries. Protect
temporary storage as carefully as the cache. Tests exercise a local CLI
double and generated ZIPs. Check your Actions uploader against these limits
before rollout.

## Manage the cache

With an origin, `--dataset` names a dedicated private cache. Keep its parent
stable and writable. Seikika creates the last directory if missing. Use a
separate cache per access boundary. Each missing object comes from the
configured origin. The reader verifies its digest before storing the bytes
and checks every cache hit again. A root uses its digest as the local name,
so several approved versions can share identical parts. The same state,
age, roster, profile and local policy checks apply every time.

A complete cache needs no requests. **Revoking remote access cannot revoke
local copies.** Enforce grants independently and erase cached files on
revocation or expiry. For an online permission check on each read, use a
fresh cache for each job. Set a disk quota and retention policy. Verified
objects can remain after a later failure. The cache holds raw data and can
grow across jobs.

Missing or corrupt objects, access denials and adapter errors stop the read.
There is no fallback to live collection. Start with an empty cache after a
corruption. The reader counts repeated references toward the same limits
of 4,096 files and 128 MiB per read, with a 4 MiB root limit. Network and
process fetches have 30 seconds per missing object and share a five-minute
deadline. The deadlines are best effort. Host operations such as name
resolution and local filesystem access can take longer.

## Sources

- [Dataset admission and compatibility](portable-datasets.md)
- [Reader implementation](../../crates/seikika-cli/src/report/bundle/dataset/remote.rs)
- [CLI tests with local transport doubles](../../crates/seikika-cli/tests/dataset_remote.rs)
- [GitHub CLI API requests](https://cli.github.com/manual/gh_api)
- [Download an Actions artifact](https://docs.github.com/en/rest/actions/artifacts#download-an-artifact)
- [AWS CLI S3 copy](https://docs.aws.amazon.com/cli/latest/reference/s3/cp.html)
