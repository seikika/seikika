---
title: Reuse measurements in reports
description: Score existing coverage and lint results, check them against a live run and stop unsafe imports.
availability:
  requires: [portable-observations]
---

CI already ran the linter and collected coverage. You want to try a stricter rule against the same results. A report can load those measurements into memory and evaluate them against the current rules. You can repeat the comparison without rerunning the tools or changing the deployed portal.

You need an operator who controls the portal, the measurement jobs and the reader. Use [Seikika](/start/install/) with matching connector versions. Version 0.13.0 added observation files. Version 0.14.0 added private bundles for jobs that share a CLI build and portable datasets for other readers. Ordinary reports continue to collect live data. A release before 0.13.0 can still run the original command without observation options.

## Score two existing files

In a trusted checkout of the [Seikika repository](https://github.com/seikika/seikika), start at the root with Python 3.11 or later and `seikika` on your path. Run the [worked example](https://github.com/seikika/seikika/tree/v0.23.0/examples/portable-observations) on Linux.

```bash
python3 -B examples/portable-observations/smoke.py
```

All five tests should pass. The example reads an LCOV file and a Ruff SARIF file with no measurement connectors installed in the test directory. It checks that a missed line fails the coverage rule and a lint finding fails the clean code rule. A successful report can contain failing rules.

Follow the example's handoff to inspect the files. A trusted script checks the job results and writes one observation file per connector. The plan lists which files the reader may use, which subjects to expect and how old each measurement may be.

## Choose who runs the tools

| Your situation | Select with `--collection` | What happens |
| --- | --- | --- |
| A job already measured every source | `require-existing` | The reader checks every file. This is the default with a plan. |
| Some measurements must run here | `prefer-existing` | Only sources without pins run. A missing or damaged pinned file stops the report. |
| You want to compare against live data | `observe-only` | The reader compares pinned facts with a live run and scores live data on agreement. |
| Several reports need one new run | `live` | Start with an unpinned request and capture the results once. |

For live capture, prepare a [request](https://github.com/seikika/seikika/blob/v0.23.0/experiments/evidence-contract/compatibility/profile.md#use-the-report-plan) for your own portal. Run from the repository root in Bash. Set `STATE` from the inputs you expect to measure, such as `tree:` followed by a digest of the effective source tree. Set `DEST` to a new directory under a private parent for this attempt. Check the installed tool versions before capture.

For a Runner job that parses SARIF, use this argument order with `.py` or `.pyi` files. Runner replaces `{files}` with the explicit paths. You can insert `--select` and a list of rule codes immediately after `--isolated`.

```yaml
command: [ruff, check, --isolated, --no-cache, --exit-zero, --output-format, sarif, --, "{files}"]
```

Verify the file list independently and test a file with a known finding. Directory scans can silently skip excluded files. Capture rejects paths starting with `@`, unsupported arguments and warnings on standard error. Isolation ignores project configuration. If you need that configuration or a different linter, use a checked NDJSON adapter. Never change lint policy just to enable reuse.

```bash
skip=seikika,seikika-assessments
seikika report .seikika --skip "$skip" -o json \
  --observations request.json --observation-state "$STATE" \
  --collection live --capture-observations "$DEST"
```

Use the resulting `plan.json` and its neighboring files. For a private local capture you control, you can omit `--observations-sha256 "$PIN"`. If a job transfers the files, obtain the plan's SHA-256 digest in `PIN` from a protected channel independent of the download. Verify the job, portal and expected state separately. Never run a downloaded script or accept the digest and state supplied by an untrusted build.

```bash
skip=seikika,seikika-assessments
seikika report .seikika --skip "$skip" -o json \
  --observations "$DEST/plan.json" --observations-sha256 "$PIN" \
  --observation-state "$STATE"
```

Look for a `reused` event on standard error for each selected connector. Check the expected subjects and rules in the JSON output. The report leaves `sourceRevision` empty. Retain the verified state, plan digest and rule revision with your decision.

## Review the same measurements

Choose a portal with a rubric on a subject in the plan. Use the same variables and skipped connectors as the report above. Both commands require the independent plan digest even for local files.

```bash
plan="$DEST/plan.json"
seikika assess check .seikika --queue --with-briefs -o json --skip "$skip" \
  --observations "$plan" --observations-sha256 "$PIN" \
  --observation-state "$STATE"
```

Choose a queue row with a `brief`. Set `ENTITY` and `RUBRIC` to its `entity` and
`rubric` values. To read that brief alone, replace `check .seikika --queue --with-briefs`
with `brief "$ENTITY" --rubric "$RUBRIC" --portal .seikika`. Naming the rubric
also works when several rubrics assess the same kind.

In the brief, compare `observationTrace.planSha256` with your pin. Check the direct record IDs, field
sources and criterion inputs. Keep additional sources for computed values and quoted files
with the review. A missing or changed packet stops the command. Rerun the trusted producer
to replace it. Replay never starts measurement jobs. Use a clean checkout. The offline
reader scans local assessment directories directly, including Git-ignored files.

The queue checks every local assessment. A skipped connector can leave a subject
missing and cause the check to fail. Use a brief to inspect one available subject and
run the ordinary live check to validate the full inventory. Rubrics with a lifecycle
track freshness for each criterion. For other rubrics, make sure the subject hash
covers the measurements the reviewer uses.

## Decide what to trust

- Include each selected user-defined in-image connector exactly once. Explicitly skip reserved connectors as in the example. Also skip `seikika-languages` when enabled and any remote connectors by name. Skipping a source can leave a rule unknown. Keep a separate live check for any required rule you cannot evaluate.
- Record the tool version, options, configuration, environment and platform in the task identity. Include ignored inputs that affect the result. Bind the expected subjects to an independent inventory, including files with no findings. Check how record fields map to identities in the portal.
- For a database, use a consistent snapshot and a state that identifies both the database and snapshot. For a service export, include the account, window and completion marker. Preserve original row times. Retain the current authorized revision and plan digest outside backups so restoring old data cannot restore access.
- Run the reader where you control access. Revoking a digest stops future authorized reads only if each reader checks the current grant. It cannot recall exported copies.

## Share a report with a parent portal

For the [three-level federation example](https://github.com/seikika/seikika/blob/v0.23.0/experiments/evidence-contract/operation.py), replace `-o json` in the replay command with `-o web --out out`. The child portal must have no identity configuration or federation report sources. Review the publication for its intended audience and share `out/report.json` through your approved channel. A parent can read this publication using its existing report source. Keep the private plan and observation files at the child.

Check authorization and original measurement age at every hop. For a source with `timestamped: false`, the row times do not contribute to `publication.asOf`. A recent confirmation or a timestamp from another source can hide old data. Withhold the report from a gate if the parent cannot verify the age of every required source.

## Switch one check at a time

Keep your [existing gate](/operators/ci/) while you compare the same subjects, times, rule outcomes and unknowns. For connectors you can run locally, try `observe-only` against a pinned plan. A changed explicit row timestamp also counts as drift. For import-only sources, compare with an independent job on the same snapshot. Count actual tool starts, retries, bytes transferred and elapsed time.

Switch one job to `require-existing` after the results agree and reuse saves work. Keep original inputs through rollback. Exit 2 signals an input or execution problem, including expired data or an unsupported requirement. On drift, a missing subject or an unexpected unknown, stop the rollout. Withdraw the pin, isolate the files and rerun the original live gate on trusted inputs. Use ordinary reports to update baselines.

The [version 1 profile](https://github.com/seikika/seikika/blob/v0.23.0/experiments/evidence-contract/compatibility/profile.md) defines file limits and compatibility. Keep original bytes when forwarding optional metadata. If a reader lacks a required feature, upgrade it or use an independently valid older export. Never remove a requirement to make the file load.

<a id="reuse-a-whole-portal-tree-in-a-development-build"></a>

## Reuse a whole portal tree across jobs

If one team runs all the jobs, collect the inputs once and reuse the private
bundle for reports and reviews. Use the same Seikika build on both workers.
Run `seikika report --help` and look for `--capture-inputs`. If it is missing,
[install Seikika 0.23.0](/start/versions/#build-a-tagged-example) on both workers.

For the [three-level example](https://github.com/seikika/seikika/blob/v0.23.0/examples/portable-observations/federation.py),
start at the root of a trusted checkout of the `v0.23.0` tag on Linux with
Python 3.11 or later and that release of `seikika` on your path.

```bash
python3 -B examples/portable-observations/federation.py
```

Expect one test to pass. A second checkout rebuilds a service relation and
a native field after the example removes the fixtures. The child report
command runs once. The private file includes a restricted field that the
public report omits.

For your own portal, start in a trusted checkout. Use a private directory
outside all web roots. Set `STATE` to a value such as `tree:` followed by
the digest of all effective inputs. Set `FILE` to a new file in that
directory. Capture runs connectors and reads public child sources, including
commands. It also collects assessment documents. Check every source first.

```bash
seikika report .seikika --tree --capture-inputs "$FILE" --input-state "$STATE"
```

Verify the result and the capture event on standard error. Give the reader
the expected `STATE` and the file's SHA-256 in `PIN` through a separate
trusted channel. Use the same manifests and packages. In Bash, run the
following commands to allow a capture up to one hour old.

```bash
inputs=(--replay-inputs "$FILE" --inputs-sha256 "$PIN")
inputs+=(--input-state "$STATE" --max-input-age 3600)
seikika report .seikika --tree "${inputs[@]}"
seikika assess check .seikika --queue --with-briefs "${inputs[@]}"
```

Look for a `reused` event from the report. The queue reviews the root.
Each command checks the entire tree. A changed component or an expired file
stops replay. Discard the pin and rerun trusted collection. Check the age of
the original rows separately. Replay reads local policy and uses the captured
review documents. Keep the bundle private even if the resulting report is public.

The [store adapter guide](https://github.com/seikika/seikika/blob/v0.23.0/docs/design/evidence-contract.md#choose-the-store-for-each-component)
covers remote records and native revisions. Keep identity verification and
writes on the live path.

## Exchange records with Python and SQL

Use a portable dataset when another program needs to read the inputs to a
report. A dataset is a directory of data files and a list of their hashes in
`dataset.json`. The format is public. **Keep the directory private.** It can
contain restricted fields and assessment documents.

Run `seikika report --help` and look for `--dataset` and `--export-dataset`.
If either is missing, [install Seikika 0.23.0](/start/versions/#build-a-tagged-example).

For the [worked example](https://github.com/seikika/seikika/tree/v0.23.0/examples/portable-datasets),
start at the root of a trusted checkout of the `v0.23.0` tag on Linux with
Python 3.11 or later, SQLite JSON functions and that release of `seikika`
on your path.

```bash
python3 -B examples/portable-datasets/demo.py
```

Expect six passing tests. A Python job supplies two services. SQLite and
Seikika agree that the API passes and the worker fails. The Python reader
also checks a CLI export. If a reader encounters an unknown requirement,
it stops. Keep the original files and use a reader that supports the requirement.

### Move a complete tree between jobs

For a portal you control, start in Bash at the repository root with the
connectors and packages installed. Set `DIR` to a new directory outside
all published paths. Set `STATE` to the verified source state and `RUN`
to a unique export ID. Replace the example scope and issuer with your own.

```bash
export_args=(--export-dataset "$DIR" --dataset-id "$RUN")
export_args+=(--dataset-scope payments --dataset-issuer ci)
seikika report .seikika --tree --input-state "$STATE" "${export_args[@]}"
```

Check the `exported` event. Verify the job, the expected inventory and
the ages of the original records. Approve the whole tree before sending
the digest to the reader. Transfer the directory through private storage.
Send the approved digest as `PIN` and the expected state separately through
a trusted channel.

In the second checkout, use the same declarations and packages. Set `DIR`
to the transferred directory. This example allows a capture up to one hour old.

```bash
read_args=(--dataset "$DIR" --inputs-sha256 "$PIN")
read_args+=(--input-state "$STATE" --max-input-age 3600)
seikika report .seikika --tree "${read_args[@]}"
seikika assess check .seikika --queue --with-briefs "${read_args[@]}"
```

Look for a `reused` event from the report and a queue for the root portal.
A changed child or a digest mismatch stops the read. Withdraw the pin
and collect again. Delete the private directory when its retention period ends.

The [dataset format](https://github.com/seikika/seikika/blob/v0.23.0/docs/design/portable-datasets.md)
also covers independent connector records and carrying existing observation
packets with a trusted plan. A packet keeps its original measurement time.
Use the existing observation commands with older readers.
