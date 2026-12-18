---
title: Dataset origins and retrieval limits
description: Look up the settings, credentials, file limits and cache behavior for each supported dataset origin.
availability:
  requires: [distributed-inputs]
---

An origin is the operator's choice of where to fetch missing [dataset v1 files](/data/formats/). The origin settings and cache layout are specific to the CLI. Check `seikika report --help` for `--dataset-origin` in your build. See [Share one collection across jobs](/data/share/) for setup and [the reader implementation](https://github.com/seikika/seikika/blob/main/crates/seikika-cli/src/report/bundle/dataset/remote.rs) for the exact behavior.

## Reader options

`report`, `assess brief` and `assess check` accept these inputs. Assessment readers need a complete portal snapshot. Match the original fixture and skip selections. For a tree, add `--tree` to `report`. Assessment readers detect the tree automatically.

| Option | Meaning |
| --- | --- |
| `--dataset DIR` | Without an origin, the export directory containing `dataset.json`. With an origin, a private cache directory. |
| `--dataset-origin FILE` | Optional operator-controlled JSON settings for one origin. Requires `--dataset`. |
| `--inputs-sha256 PIN` | Required lowercase SHA-256 of the approved root manifest, 64 hex digits. |
| `--input-state STATE` | Required expected root state, such as `sql:inventory-42`. Dataset schemes are `git`, `tree`, `sql`, `image`, `window` and `publication`. |
| `--max-input-age SECONDS` | Required positive integer. Reject future captures and captures older than this limit. Check original source freshness separately. |
| `--dataset-grants FILE` | Require [publisher signatures and local grants](/data/grants/). Without this option a single operator approves the entire tree by its pin. |

For a dataset of observation packets, `report` also requires `--dataset-plan FILE` with the trusted local observation plan. Keep it outside the dataset. A report preview with `--plan-inputs` rejects an origin even if the cache is complete. A read never falls back to live collection.

Use a regular UTF-8 JSON file up to 64 KiB with a single settings object. Unknown or duplicate keys fail. Avoid links. Keep the file and grants outside the dataset, cache and published paths. Relative paths start in the current working directory.

## Directory

```json
{"kind":"directory","path":"/mnt/exports/42"}
```

`path` is a stable, private directory of regular files. The source and cache must be separate. Neither can contain the other. The source directory must still exist when every required object is cached.

## HTTP

```json
{"kind":"http","base":"https://inventory.example/exports/42","tokenEnv":"INVENTORY_TOKEN"}
```

The reader appends each file name to `base` and sends a direct GET. Only status 200 succeeds. The client ignores proxy settings and refuses redirects. URLs cannot include credentials, queries or fragments.

Optional `tokenEnv` names an environment variable containing a nonempty bearer token for HTTPS. The reader looks it up when fetching a file. Plain HTTP works only on a numeric loopback address such as `127.0.0.1`, with no token.

## S3

```json
{"kind":"s3","prefix":"s3://inventory/42","endpoint":"https://objects.example"}
```

The adapter runs `aws s3 cp` with an object under `prefix`. Use ASCII letters, digits, dots, underscores and hyphens in path segments. Avoid empty segments, `.` and `..`. The reader strips trailing slashes. Omit the optional HTTPS `endpoint` for AWS. A custom endpoint has the same URL restrictions as HTTP.

The AWS CLI receives only the following credential and region variables when set.

| Purpose | Variables |
| --- | --- |
| Access keys | `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_SESSION_TOKEN` |
| Web identity | `AWS_WEB_IDENTITY_TOKEN_FILE`, `AWS_ROLE_ARN` |
| Region | `AWS_REGION`, `AWS_DEFAULT_REGION` |

The adapter isolates the AWS configuration and shared credentials files and disables EC2 instance metadata. Grant the reader access to the approved objects only.

## GitHub Actions

```json
{"kind":"github","repository":"team/repo","artifactId":24}
```

Use an `owner/repository` pair on github.com and a positive numeric artifact ID. The adapter runs `gh api` with an isolated configuration and prompts disabled. Supply `GH_TOKEN` or `GITHUB_TOKEN` with Actions read access. It downloads one ZIP on the first cache miss in a read. A single isolated Python 3 process reads the members without extracting paths.

Use a flat, single-disk classic ZIP with `dataset.json` and all parts at the archive root. Use unique names, regular files and stored or deflated contents. Directories, archive comments and ZIP64 fail. The archive limit is 128 MiB, its central directory limit is 1 MiB and the entry limit is 4,096. Protect the temporary storage. For other archive layouts, use a trusted [download step](/data/share/#pass-an-artifact-between-github-actions-jobs) and read the resulting export locally.

## Command

```json
{"kind":"command","argv":["/opt/bin/read-export","42"],"env":["READ_TOKEN"]}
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

A miss fetches one object and verifies its digest before storing it. The reader checks the stored bytes again on every read. A complete cache needs no remote requests. Revoking remote access cannot withdraw local copies. Use fresh caches for jobs that need a remote permission check. Set a quota and retention policy.

A missing source object, timeout, corrupt hit or failed authorization stops the import with exit 2. Earlier verified objects can remain. The reader never repairs corrupt entries automatically. Quarantine the cache, verify the source and [retry with a clean directory](/data/diagnose/) under current authorization. A successful report emits a dataset event with `outcome` set to `reused`, the root `sha256` and the number of `portals` on standard error.
