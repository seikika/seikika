---
id: D01MAV6GHZAF839BX8D9PJWN113
decided: 2026-12-27T07:40:00Z
---

# An administrator accepts a held removal, and the portal reads the source again first

## Context and Problem Statement

This is operator work, bottom-up, about the box: the portal remembers what a read held and lets a person settle it.
It was decided in a coding session and awaits the owner's review in the pull request.

**Problem.** A full read that would remove 90% or more of a kind's records is held, because it usually means that the
source answered with the wrong thing. Until now only the log said so. When the source had really changed, the records
stayed until its connector sent a `delete` for each, and the Python, Node and Go SDKs have no call for that. Where the
records say who is in a group, people kept access that the source had taken away.

## Decision Outcome

**Decision.** The hub keeps what a read held, per connector and kind, until a later read settles it. Operations and
`/v1/connectors` show it, and `seikika_connector_held_removals` counts it for an alert. An administrator accepts it by
naming the number of records they saw. The portal then reads the kind again and lets that one read remove up to that
many. The threshold stays as it is.

## Considered Options

**Alternatives.** Deleting the records found missing earlier would act on an answer that may have been wrong and is
now old. An acceptance that stays valid until the next read would let a later empty answer through. A setting that
turns the threshold off for a connector would be left on. Counting only the records from before the read would hold a
source that renames all its ids and leave both sets in the catalog.

## Confirmation

**Evidence.** `an_accepted_removal_is_read_again_and_removes_no_more_than_was_seen` accepts 18 of 20, answers with
nothing, and keeps all 20 until the larger number is accepted. The hub's test moves an accepted read and a held removal
to another instance's hub.

**Reopen** when administrators need to look through the records before they accept, or when a source loses nearly all
its records so often that nobody checks them any more.
