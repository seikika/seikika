---
id: D01MAV1A5M723MZV7TT1DCC5ERW
decided: 2026-12-27T05:59:25Z
---

# What a team needs after it leaves Backstage for its files

## Context and Problem Statement

This is operator work, top-down, about a tool, the Git files connector's `backstage` setting, and about the box, which
hands a connector its earlier cursor. It extends [D01MATFDTW95SBHM7JP4XRVDN74](D01MATFDTW95SBHM7JP4XRVDN74.md) and
replaces the first limit of [D01MAV06R7TGJ01ZZ9BJKTCR2Y2](D01MAV06R7TGJ01ZZ9BJKTCR2Y2.md). It was decided in a coding
session and awaits the owner's review in the pull request.

Ten agents each moved a public catalog to its files, switched Backstage off and lived with the portal for a
week of edits. All ten would keep Backstage off, with conditions. The conditions and complaints that several shared:

| Complaint | Agents |
|---|---|
| An entity does not say which file declares it | 6 |
| Two declarations in one file: the portal used the first, Backstage the last | 2 |
| A `Location` that names a missing file shows only in the log | 2 |
| A broken `Location` freezes the healthy files it names | 1 |

## Considered Options

Keeping `state` over a change would have other connectors resume from a cursor that no longer fits.
Using neither of two declarations in one file is safe and leaves clients without an entity that Backstage had. A
warning alone is what the agents did not see.

The name without a file was first decided the other way: its entities were removed. Four more agents then tried a
build with these repairs. All four saw that a misspelled name removes entities. The three that then declared one of them in another
repository saw that it gets the entity, and keeps it after the correction. A real Backstage was asked too (catalog backend, files read
every 5 seconds). It kept the entity for 90 seconds, both when the name was misspelled and when the file was deleted.

## Decision Outcome

1. Each entity carries `backstage.io/managed-by-location` with its file, as in Backstage.
2. The last of several declarations in one file counts. Between files of one repository the first path still does.
3. A name without a file, or a `Location` without a usable name, makes the read `partial`, and the alert for incomplete reads fires. What the repository
   declared before in files that nothing names now stays, with its repository, until the name is corrected or removed.
   A name that led nowhere from the start, and took nothing with it, holds up no removal.
4. When a file that named others is broken, the connector reads the files that were known through it. It holds up
   groups and users only if one of them is gone with it.
5. After a change of a connector's settings or of Seikika's version, `welcome` has the earlier connector-wide cursor as
   `previous_state`, until the connector reports a new one. Every read is still a full one, so the connector must not
   resume there. The Git files connector takes from it which repository holds each entity, and under the same settings
   what the files declared.

## Consequences

An entity whose file was deleted stays, with an alert, until no `Location` names the file. Teams no longer need to
repair broken files before an upgrade.

## Confirmation

Connector and hub tests cover each point. The connector before and after read 13 public catalogs, as
published and after the week. Apart from the new annotation, records differ only where one file declares an entity
twice. Writing the kept text as a stream took 0.2 seconds and 3 MiB of memory for 50,000 made-up components, where a
copy took 0.6 seconds and 370 MiB. Six more
agents tried these builds, and all six would keep Backstage off, with conditions. [Agents and results](../../experiments/backstage-answer-key/README.md)

Reopen when a connector resumes from `previous_state`, or when a name without a file is left on purpose and its
alert is noise.
