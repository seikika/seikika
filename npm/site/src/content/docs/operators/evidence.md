---
title: Reuse a measurement across reports
description: Load completed coverage and lint jobs into reports and assessment queues without rerunning those jobs.
sidebar:
  order: 11
---

If your CI job already measures coverage, keep its results and let several Seikika
commands read them. Each command applies the current scorecards. A completed test
run can still fail a rule.

Use a CLI whose `seikika report --help` lists `--evidence-plan`. To try this
without a CI service, follow [Score a coverage run twice](https://github.com/seikika/seikika/blob/main/examples/evidence-replay/story.md).
The example includes a publisher, a portal and two simulated Rust jobs. You can
remove one file to see how an incomplete run fails.

## Choose who runs the check

| Starting point | What to supply |
| --- | --- |
| Run a tool on this checkout | Leave the plan unset to use the portal's usual connectors. |
| Reuse selected CI jobs | Use a `mixed` plan. Other in-image connectors still run. |
| Evaluate on a machine without the tools | Use an `only` plan. Cover every selected connector, including built-in readers. Use pinned local files for any child publications. |
| Collect from another host or a SaaS provider | Have an authenticated exporter collect every page for one account and time window. Stage receipts or deliver an ordered snapshot with the Rust SDK. |
| Combine components | Use `--tree`. Name the root `.` and each child by its path, such as `./worker`. A parent can also consume a child's [published report](/operators/access/). |

## Publish the measurement

A **receipt** records what one job measured. An **evidence plan** tells the
reader which receipts it must receive and how old they may be. Keep the plan
under the control of the system that knows which jobs should have run.

1. Choose the portal, component, connector and expected IDs for each record kind
   from a trusted inventory. Include files with zero findings. An empty list
   declares that no subjects exist and can remove previous records.
2. Write a receipt for each completed job. Keep its original observation time,
   producer, attempt, subject and task. Include the revision or source window
   in the subject and the tool settings and job selection in the task.
   Stop if collection failed or a page is missing.
3. Put the receipts in a private directory. Write the plan last, beside the
   files. List each filename and its SHA-256 hash. Set `maxAgeSeconds` for each
   source. Set `checkout` on the plan to require a clean Git checkout at that
   commit. Ignored files still need separate controls.
4. Give each consumer the plan path and its lowercase SHA-256 digest. Pass
   the digest through a trusted job output or verify a signed publication.
   Anyone who can replace both a file and its hash can change the result.

The [format and examples](https://github.com/seikika/seikika/blob/main/docs/design/evidence-admission.md)
cover normalized records, native SARIF reports and delivery to a running portal.
For SARIF, list every evaluated file, resolve any URI base at collection time and
use relative paths. The reader decodes percent escapes once.

## Read the same inputs

From your repository root, set `plan` to the staged plan path and `pin` to
the trusted digest. These commands assume your portal lives in `.seikika`.
The parentheses limit the settings to this group of commands.

```bash
(
  export SEIKIKA_EVIDENCE_PLAN="$plan"
  export SEIKIKA_EVIDENCE_SHA256="$pin"
  export SEIKIKA_EVIDENCE_TRACE=1
  set -e
  seikika report .seikika -o json
  seikika assess check .seikika --queue
)
```

Look for `"outcome":"reused"` and a record count on stderr. The JSON report's
`evidence.planSha256` should match the trusted digest. Use `--evidence-plan PATH`
to set the path for one command. Keep fixtures, `--cache` and `--against` out
of these runs. A plan controls collection. The portal configuration and local
assessment files still need to be trusted.

If the reader rejects a receipt, restore the pinned file or publish a new
complete run. A required input never falls back to running the job. Use a
live connector to verify changes after an action.
