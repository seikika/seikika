---
title: Dataset origins and retrieval limits
description: Look up the settings, credentials, file limits and cache behavior for each supported dataset origin.
availability:
  requires: [distributed-inputs]
---

With `--dataset DIR`, the reader expects an export that already contains `dataset.json`. Add `--dataset-origin FILE` and the same directory serves a different purpose. It's now a private [retrieval cache](#cache-behavior). An existing `dataset.json` there stops the read.

The origin file tells the reader where to fetch missing [dataset v1 files](/data/formats/).

The origin settings and cache layout are specific to the CLI. Check
`seikika report --help` for `--dataset-origin` in your build.

## Reader options

`report`, `assess brief` and `assess check` accept these inputs. Assessment readers need a complete portal snapshot. Match the original fixture and skip selections. For a tree, add `--tree` to `report`. Assessment readers detect the tree automatically.

| Option | Meaning |
| --- | --- |
| `--dataset DIR` | The export directory or, with an origin, the retrieval cache. |
| `--dataset-origin FILE` | Optional operator-controlled JSON settings for one origin. Requires `--dataset`. |
| `--inputs-sha256 PIN` | Required lowercase SHA-256 of the approved root manifest, 64 hex digits. |
| `--input-state STATE` | Required. The operator's expected revision for the root inputs, such as `sql:inventory-42`. Dataset schemes are `git`, `tree`, `sql`, `image`, `window` and `publication`. |
| `--max-input-age SECONDS` | Required positive integer. Reject future captures and captures older than this limit. Check original source freshness separately. |
| `--dataset-grants FILE` | Require [publisher signatures and local grants](/data/grants/). Without this option a single operator approves the entire tree by its pin. |

For setup, see [Share one collection across jobs](/data/share/).
The [reader implementation](https://github.com/seikika/seikika/blob/main/crates/seikika-cli/src/report/bundle/dataset/remote.rs)
defines the settings and limits.

For a dataset of observation packets, `report` also requires `--dataset-plan FILE` with the trusted local observation plan. Keep it outside the dataset. A report preview with `--plan-inputs` rejects an origin even if the cache is complete. A read never falls back to live collection.

The origin file contains one UTF-8 JSON object and can be at most 64 KiB.
Unknown or duplicate keys fail. Use a regular file without symbolic or
hard links. Keep the file and grants outside the dataset, cache and
published paths. Relative paths start in the current working directory.

## Directory

```json
{
  "kind": "directory",
  "path": "data"
}
```

The [Sales exercise](https://github.com/seikika/seikika/blob/main/examples/input-workers/sign.py#L162-L165)
uses this `origin.json` beside a private export named `data`. Compare the
directory options for the same approved tree. Both reads require the
same root digest, state, age limit and publisher checks.

| Directory options | Root manifest on disk |
| --- | --- |
| `--dataset data` | Read `data/dataset.json` directly. |
| `--dataset cache` with `--dataset-origin origin.json` | Fetch `data/dataset.json` on a miss. Store it as `cache/<sha256>.json`. |

Here `<sha256>` stands for the approved digest of the root manifest.
Start with an empty cache. Use a stable, private directory of regular
files for `path`. Neither directory can contain the other. The source
directory must still exist even when the cache holds every required file.

## HTTP

```json
{
  "kind": "http",
  "base": "https://ci.example/42",
  "tokenEnv": "INVENTORY_TOKEN"
}
```

The reader appends each file name to `base` and sends a direct GET. Only status 200 succeeds. The client ignores proxy settings and refuses redirects. URLs cannot include credentials, queries or fragments.

Optional `tokenEnv` names an environment variable containing a nonempty bearer token for HTTPS. The reader looks it up when fetching a file. Plain HTTP works only on a numeric loopback address such as `127.0.0.1`, with no token.

## S3

```json
{
  "kind": "s3",
  "prefix": "s3://inventory/42",
  "endpoint": "https://s3.example"
}
```

The adapter runs `aws s3 cp` with an object under `prefix`. Use ASCII letters, digits, dots, underscores and hyphens in path segments. Avoid empty segments, `.` and `..`. The reader strips trailing slashes. Omit the optional HTTPS `endpoint` for AWS. A custom endpoint has the same URL restrictions as HTTP.

The AWS CLI receives only the following credential and region variables when set.

- Access keys use `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` and `AWS_SESSION_TOKEN`.
- Web identity uses `AWS_WEB_IDENTITY_TOKEN_FILE` and `AWS_ROLE_ARN`.
- Region settings use `AWS_REGION` and `AWS_DEFAULT_REGION`.

The adapter isolates the AWS configuration and shared credentials files and disables EC2 instance metadata. Grant the reader access to the approved objects only.

## GitHub Actions

```json
{
  "kind": "github",
  "repository": "team/repo",
  "artifactId": 24
}
```

Use an `owner/repository` pair on github.com and a positive numeric artifact
ID. Supply `GH_TOKEN` or `GITHUB_TOKEN` with Actions read access. The adapter
runs `gh api` with an isolated configuration and prompts disabled.

When GitHub's API refuses the download, the error gives the HTTP status it reports and names
a rate limit, an expired artifact or an access problem. Most other failures say only
`dataset adapter failed`. The error never repeats the rest of a response.

On the first cache miss in a read, the adapter downloads one ZIP. A single
isolated Python 3 process reads the members without extracting paths.
Protect the temporary storage.

- Use a single-disk classic ZIP with `dataset.json` and all parts at the
  archive root. Directories, archive comments and ZIP64 fail.
- Give regular files unique names. Use stored or deflated contents.
- Limit the archive to 128 MiB, the central directory to 1 MiB and the
  entry count to 4,096.

For other layouts, use a trusted [download step](/data/share/#pass-an-artifact-between-github-actions-jobs)
and read the resulting export locally.

## Command

```json
{
  "kind": "command",
  "argv": [
    "/opt/bin/read-export",
    "42"
  ],
  "env": [
    "READ_TOKEN"
  ]
}
```

`argv` is a nonempty list of strings. The adapter runs the program directly with one extra argument, either `dataset.json` or a digest file name. The program receives no input on stdin. Write only the exact object bytes to standard output and exit zero. The CLI discards standard error.

Optional `env` lists variable names to pass through and defaults to an empty list. Names here and in `tokenEnv` match `[A-Za-z_][A-Za-z0-9_]*`. Keep secrets out of arguments. All subprocess adapters inherit `PATH` when set. Control the executable, working directory and environment. The program has access to the job's files and network.

## Cache behavior

Use a dedicated directory per access boundary with a writable parent. The reader creates the last directory if missing. An existing `dataset.json` in that directory stops the read. The cached root uses its digest and a `.json` suffix so several exports can share parts.

| Limit | Scope |
| --- | --- |
| 4 MiB | Each manifest |
| 128 MiB and 4,096 file reads | One dataset, including its root, cache hits and repeated references |
| 30 seconds | Each HTTP or subprocess fetch, including the first GitHub archive fetch |
| 300 seconds | Shared download window. A directory read checks the window before starting. |

On a miss the reader fetches one object, except for the
[GitHub archive](#github-actions). It verifies each object's digest
before storing it and checks the bytes again on every read.
A complete cache needs no remote requests. Revoking remote access cannot
withdraw local copies. Use fresh caches for jobs that need a remote
permission check. Set a quota and retention policy.

### Results and failures

A successful report emits a dataset event on standard error. In the
[Sales example](/data/trust/#check-the-handoff-locally), the underlying
report emits `"outcome":"reused"` and `"portals":2` even on the first
download. Compare `sha256` with the approved root digest.
The script captures the event internally.

A missing source object, timeout, corrupt cache entry or failed authorization
stops the import with exit 2. For example, changing a cached root file
produces `dataset digest mismatch`. The reader leaves the damaged entry
in place. Earlier verified objects can remain too. Quarantine the cache,
verify the source and [retry with a clean directory](/data/diagnose/#recover-a-rejected-read)
under current authorization. Keep the independently approved digest.
