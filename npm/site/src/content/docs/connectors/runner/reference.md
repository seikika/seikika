---
title: Runner connector configuration
description: Settings, defaults, permissions and operating limits for the Runner connector.
sidebar:
  label: Configuration
  order: 2
---

Use these settings in the connector’s `config` object in `seikika.yaml`. [Connector overview](/connectors/runner/) · [Worked example](/connectors/runner/example/)

## Settings

| Setting | Default or requirement | How to use it |
| --- | --- | --- |
| `name` | `runner` | Set to the manifest name when publishing the connector under a different name. |
| `root` | `.` | Working directory for job commands. |
| `evidence` | Optional source object | Read a staged snapshot from `root`. Use the matching connector name and omit `jobs`. |
| `jobs` | Empty list | One entry per check to run. Use commands from a trusted manifest. |
| `jobs[].name` | Required string | Identifies the job and supplies the kind for the named parsers. |
| `jobs[].command` | Required nonempty argv | Each item is one argument. A whole `{files}` argument expands to matching paths. Use `{crate}` for per-crate jobs. |
| `jobs[].parse` | `ndjson` | Choose a parser from the table below. |
| `jobs[].kinds` | `[]` | Declare kinds that an NDJSON command emits, also listing them in manifest `records`. |
| `jobs[].per` | `once` | Use `crate` to run per Cargo workspace member. The exit parser requires a single command. |
| `jobs[].files` | `[]` | File globs for lint coverage and `{files}` expansion. An empty expansion skips that command. |
| `jobs[].output` | Read stdout | Relative file path for lint tools that write a report to disk. |
| `jobs[].optional` | `false` | Skip a missing executable. Dependent checks may have unknown evidence. |
| `jobs[].tracked` | `false` | Run in a temporary export of Git-tracked files including working-tree edits. |
| `jobs[].file` | Required for tally | NDJSON file written by the command. Runner removes the old file before running the job. |
| `jobs[].key` | Required for tally | Field to group tally records by. |

For a [staged measurement](/operators/evidence/), use `package: builtin:runner`
and `runtime: in-image`. Copy the root component entry from the plan's
`sources` into `config.evidence`. Choose a trusted directory for `config.root`.
The source must cover every declared record kind. The reader supports full resync
only. Use live jobs for refresh and verification after writes.

For SARIF jobs, supply a results array for each run and a file URI for each finding.
Use a fresh output path for each run. An unchanged report or a failed invocation stops collection. Exit code 1 requires findings and a command
without `--exit-zero` or `--no-exit-codes`. Other nonzero exits fail the job.

### Parsers

| Parser | Input and output |
| --- | --- |
| `ndjson` | Pass through connector records with the tool’s own kinds and external IDs. |
| `exit` | Single check with exit code and bounded failure evidence. |
| `sarif` | SARIF 2.1.0 results by file, with rule IDs, lines, severity and suppressions. |
| `zizmor`, `actionlint`, `semgrep` | Each tool’s native JSON format, per file. |
| `cargo-test`, `clippy` | Per-crate test totals or compiler diagnostics. |
| `tally` | Group the command’s output file by a key and count calls and errors. |
| `scorecard` | OpenSSF Scorecard JSON with check, score, reason, details and documentation. |

Technology references · [SARIF](https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html) · [zizmor](https://docs.zizmor.sh/) · [actionlint](https://github.com/rhysd/actionlint) · [Semgrep](https://semgrep.dev/docs/) · [Clippy](https://doc.rust-lang.org/clippy/) · [OpenSSF Scorecard](https://scorecard.dev/)

## Read the output of a command

You need the Seikika CLI and `seikika-connector-runner` at the same version. Use Bash and a disposable checkout that contains a portal manifest at its root. [Install a connector](/start/install/#install-a-connector)

From the checkout root, create a file with one connector record as newline-delimited JSON (NDJSON). Here it stands in for a tool that writes records to standard output.

```bash
cat > sample-check.ndjson <<'NDJSON'
{"type":"record","kind":"check","externalId":"check:sample","data":{"passed":true}}
NDJSON
```

Add this entry to the `connectors` list in `seikika.yaml`. The job reads the example file with `cat`. Each item in `command` is a separate program argument.

```yaml
connectors:
  - name: runner
    package: builtin:runner
    runtime: in-image
    config:
      root: .
      jobs:
        - name: sample
          command: [cat, sample-check.ndjson]
          parse: ndjson
          kinds: [check]
    records: [check]
```

From the same directory, read the records. Look for kind `check`, external ID `check:sample`, and `"passed":true` in its data.

```bash
seikika connector records --portal . --name runner
```

## Run a test or a linter

Declare the kinds your jobs emit under `records`. For a test or lint parser, the job name usually becomes the record kind. For `ndjson`, the tool supplies the kinds and external IDs. Runner supports a full resync and refresh by external ID. With `per: crate`, a refresh can rerun just the matching Cargo member's job.

For a linter that produces Static Analysis Results Interchange Format (SARIF), use the `sarif` parser. Set `files` to scope the results and set `output` if the tool writes to a file. For Cargo tests or Clippy, choose the corresponding parser. [Runner jobs and parser reference](https://github.com/seikika/seikika/blob/main/docs/reference/runner-connector.md) · [Reusable SARIF package](https://github.com/seikika/seikika/tree/main/packages/sarif)

## Troubleshoot a job

- If the program cannot start, check that it is installed where the connector runs. An `optional: true` job can skip a missing executable and leave rules that depend on it unknown.
- If no lint records appear, check the `files` patterns. If an argument is exactly `{files}` and no paths match, the connector skips the job.
- If parsing fails, run the command from the configured `root` and compare its output with the selected parser's format.

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-runner/src) · [Portal manifest](/operators/manifest/)
