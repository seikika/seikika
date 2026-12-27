---
id: D01MAVNCQGSTY446T2K4MYXCE2X
decided: 2026-12-27T11:55:00Z
---

# A change to catalog files is checked with the portal's own reader

## Context and Problem Statement

This is operator work, top-down, about a tool, `seikika catalog check`. It works without a portal, in any CI system. It
extends [D01MAV1A5M723MZV7TT1DCC5ERW](D01MAV1A5M723MZV7TT1DCC5ERW.md). It was decided in a coding session and awaits the
owner's review in the pull request.

Sixteen agents in a row would keep Backstage off with conditions, and the last six all named one: check the files
before they are merged. Several wrote such a check themselves, and each needed a list of what to ignore, a comparison
of the entities before and after, or both. `seikika connector records --strict` finds mistakes in files. It needs the
portal's manifest and every repository, says nothing of an entity that is gone, and fails on mistakes that a change
did not make.

## Considered Options

- A schema for `catalog-info.yaml`, as other checkers use. It does not know what was declared before, so a renamed or
  dropped entity passes, and its words differ from the portal's.
- More options for `connector records`. A repository with one component would need a copy of the portal's manifest.
- The portal's connector, run on the files before and after the change with the state that it keeps between two reads.

## Decision Outcome

The last one, as `seikika catalog check`, with an action for GitHub around it and the released image for GitLab.

1. The connector reads the commit before the change as a portal would for the first time, and then the change with what
   it kept. Each error that it sends to a portal, which is what raises the alert, is a mistake in the same words.
2. Only what the change adds fails. Older mistakes are notes.
3. An entity that is gone fails, unless a commit message of the change has `Catalog-Removes:` with its name. The
   message stays in the history and needs no list of exceptions.
4. A new owner is a note: it is the reviewer's decision, and nobody can tell it from a mistake. An owner that does not
   exist fails where the check can know it, from a running portal, or from a repository that
   declared every owner before.
5. A running portal is optional. It says which repository has an entity already. It names no file for groups and
   people, so the check leaves those to the connector.
6. A check that cannot tell exits with 2 and does not pass.

## Consequences

Groups outside `orgFrom` fail here and do not raise an alert, because a catalog may hold some on purpose for years,
while a change that adds one expects it to count. An entry without a kind now raises the alert too. A portal is told
how many mistakes are left out after the first 20.

The check cannot see two open changes that add one entity, and it does not check the portal's manifest.

## Confirmation

Tests in `crates/seikika-cli/tests/catalog_check.rs` run the real connector on repositories with each mistake, on a
shallow checkout as GitHub makes it and against a stand-in for the portal. A served portal gave the same words for two
repositories that declare one entity. On 13 public catalogs, unchanged files gave no mistake. Two more agents used the
check for a week of edits. It stopped every mistake, and both make it a required job, so the condition stays and costs
one setup. [Agents and results](../../experiments/backstage-answer-key/README.md)

Reopen when a mistake that the check let pass removes, freezes or hands over an entity, or when teams write
`Catalog-Removes` without reading it.
