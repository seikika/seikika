---
id: D01MAV06R7TGJ01ZZ9BJKTCR2Y2
decided: 2026-12-27T05:40:00Z
---

# The portal keeps what the catalog files last declared

## Context and Problem Statement

This is operator work, top-down, about a tool: the Git files connector's `backstage` setting. It replaces point 5 of
[D01MATFDTW95SBHM7JP4XRVDN74](D01MATFDTW95SBHM7JP4XRVDN74.md), whose reopen condition was met. It was decided in a
coding session and awaits the owner's review in the pull request.

**Problem.** The connector remembered only in memory what each file declared and which repository held each entity.
After a restart while a file was broken, removals in every other file waited for its repair. In a repository that
holds groups beside components, that included the removal of a person. Each of ten agents that ran a public catalog
with Backstage off met some form of this. The connector also could not tell whose the entities of the broken file were.

## Decision Outcome

**Decision.**

1. The connector sends what it last read as its connector-wide cursor, which the portal already stores for every
   connector and returns at the next start. It holds the entities with their files, the repository of each, and
   whether groups and users were known. It is compressed.
2. A restart with a broken file then behaves like no restart: the file keeps its entities and their repository, other
   files go on, and removals arrive.
3. The cursor is sent with every command that succeeds, in full. An older one could return people who were removed.
4. A cursor over 4 MiB keeps only which repository holds each entity. A broken file then holds up removals until it
   is repaired, as before.
5. A cursor made under other settings also gives only the repositories. One that cannot be read counts as none.
6. With no cursor nothing changes: a broken file holds up removals, and two repositories that declare one entity are
   both left out.

## Consequences

**Limits.** The portal discards a connector's cursor when that connector's settings or Seikika's version change. So
repair broken files before an upgrade or a change of settings. An entity that its repository no longer declares can be
taken by another one, as before.

## Considered Options

**Alternatives.** Accepting no new holder in a first read that has a broken file would hold back everybody while one
file is broken. Asking the portal for its records needs a new message. A file beside the connector is lost with its
container, and a second instance would not have it. Keeping only the repositories fixes ownership and leaves removals
waiting.

## Confirmation

**Evidence.** Connector tests cover a restart with a broken component, broken groups, changed settings, an unreadable
and an overlong cursor, an entity that moves, and a start with nothing kept. On a served portal with Postgres and a
public catalog, a person and a component were removed after a restart with a broken file. Before this change both were
still there after 24 seconds. With it both were gone within 1.5 seconds, and the broken file kept its component.

**Reopen** when an operator needs a file to be broken across an upgrade, or when a catalog's cursor passes 4 MiB.
