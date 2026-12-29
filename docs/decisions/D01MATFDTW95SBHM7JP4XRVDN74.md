---
id: D01MATFDTW95SBHM7JP4XRVDN74
decided: 2026-12-27T00:50:00Z
---

# A catalog file that cannot be read keeps what it declared

## Context and Problem Statement

This is operator work, top-down, about a tool: the Git files connector's `backstage` setting. It replaces point 2 of
[D01MAP68YNBTJ933PX2Z8JJNF41](D01MAP68YNBTJ933PX2Z8JJNF41.md) in part. It was decided in a coding session and awaits
the owner's review in the pull request.

**Problem.** Two agents moved public catalogs to their files, stopped Backstage and lived with the portal for a week of
edits. Both decided not to keep it, for one reason. A typo in a component's file made its entities disappear, with
HTTP 404 and no failed read. A typo in the repository that holds the groups stopped every entity that a person owns.
Backstage keeps the last good version of a broken file.

## Decision Outcome

**Decision.**

1. A file or an entry that cannot be read keeps the entities it declared before, until it is repaired. So do the
   entities of files that a broken `Location` file named. Another repository cannot declare them meanwhile.
2. All other files go on: new entities, edits and removals arrive.
3. The connector sends the last good version again and reports the error, so the read is `partial`. The log and
   `failed_reads` in `GET /v1/connectors` name the file, and the next read comes no later than after a good one.
4. A problem with groups or users in an `orgFrom` repository keeps all groups and users as they were, as before. Other
   kinds go on, and find a person's email in the last good read. A file that declared no group or user, and named no
   other file, is no such problem. So a typo in a component does not delay the removal of a person beside it.
5. After a restart the connector does not know what a broken file declared. Until the file is repaired it does not
   report the read as complete, so the portal removes nothing of the kinds that the file can hold.

The cost: after a restart, removed entities stay until the broken file is repaired. Such a read counts as failed, and
the wait before the next one grows to at most 10 minutes. Removals of groups and users wait only for the files that
may define them. A person removed from a group still keeps access until the file with the error is fixed.

## Considered Options

**Alternatives.** Leaving the read incomplete, with explicit deletes, was built first. The portal counts such a read as
failed and waits longer after each, so one typo would have slowed every repository that is read from GitHub. Failing the whole read keeps everything and lets one file stop all updates. Storing the files'
last good text would remove the cost after a restart, and adds a store to a connector that has none. A warning alone
leaves clients without the entity.

Point 4 first held for every broken file in an `orgFrom` repository. An agent whose catalog is one repository found
that a typo in a component kept a removed person's token working.

## Confirmation

**Evidence.** The connector's tests cover each point. On a served portal with a public catalog of 80 entities, two
files were broken, one component was edited and another removed, and the portal was restarted. No other entity was lost
and the edits arrived within 3 seconds. [Method and results](../../experiments/backstage-answer-key/README.md)

**Reopen** when a portal needs removals to arrive after a restart while a file is broken, or when a file that stays
broken for long hides a removal that mattered.
