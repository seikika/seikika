---
id: D01MAT8Z8RVY6F89SCWBMM8ZHZX
decided: 2026-12-26T22:55:00Z
---

# Seikika publishes its own Helm chart, without a database in it

## Context and Problem Statement

This is maintainer work and about the box. The owner asked that deploying Seikika be proven and at least as
easy as deploying Backstage. The details were decided in a coding session and await the owner's review in the
pull request.

**Problem.** `plan.md` §6.2 promised a Helm chart. Only plain manifests existed, in
[`examples/high-availability`](../../examples/high-availability/README.md). A team had to copy and maintain them, and
Backstage has a chart.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Where is it? | `charts/seikika` in this repository. The image workflow pushes it to `oci://ghcr.io/<owner>/charts/seikika` and attests it |
| Which version? | The release's own. Chart X.Y.Z installs image X.Y.Z |
| Does it bring a database? | No. It needs a Secret with `DATABASE_URL` |
| Can credentials be values? | No. The chart refuses the known ones, because Helm stores values in the release |
| What does a misspelled value do? | It fails. The values have a closed schema |
| What proves it? | `tests/shell/chart.bats` renders it in CI. [`experiments/deployment`](../../experiments/deployment/README.md) installs, changes and breaks it on a cluster, by hand |

## Considered Options

**Alternatives.** A bundled Postgres, as in Backstage's chart, makes a first try shorter, but leaves a team with a
database that nobody backs up. Kustomize needs no publishing, but gives no versioned package to upgrade.
A chart repository of its own could be released separately, and could then fall behind the image.

## Consequences

**Limits.** The rehearsal uses k3s on one machine. No managed cluster was tried.

## Confirmation

**Reopen when** a team cannot install without a bundled database, or a chart fix has to ship without a release
of the server.
