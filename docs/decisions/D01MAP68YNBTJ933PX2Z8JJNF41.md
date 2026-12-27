---
id: D01MAP68YNBTJ933PX2Z8JJNF41
decided: 2026-12-25T08:36:00Z
---

# Catalog files grant membership only from repositories the operator names

## Context and Problem Statement

The git-files connector can now read Backstage's `Group` and `User` descriptors
([#836](https://github.com/seikika/seikika/issues/836)). The core turns group membership into
authorization tuples, and sign-in matches a person to a `User` by email. A repository's authors
must not gain access by writing a file.

Owner: the maintainers, for the operator SDLC layer.

## Decision Outcome

1. **Groups and users come from named repositories.** `backstage.orgFrom` lists them. There is no
   default and no pattern. Without it, a portal that asks for groups or users gets a failed read
   that says why. Nothing from another repository's group or user is used.
2. **A problem in those repositories fails the read.** Invalid YAML, a missing file or two
   declarations of one group would drop or change members, so Seikika keeps the last good
   membership and the failure names the file. The cost is that a person removed from a group keeps
   access until the file is fixed.
3. **A second repository cannot take an entity over.** An entity's file chooses its owner and tags,
   and a policy may grant access on both. When two repositories declare one entity, the one already
   read keeps it, and its documents. When none was, as after a restart, neither is used and the log
   says so.
4. **A repository speaks for itself.** `Location` targets outside the repository are not followed.

## Considered Options

Rejected:

- Reading groups from every repository, as `splitKinds` reads components. Any author could join an
  administrators' group.
- First repository in name order wins a conflict. Anybody can choose a name that sorts first.
- Failing the whole read on any conflict. One copied file would freeze every component.
- Leaving out both declarations always. One copied file would hide somebody else's component from a
  running portal.

## Consequences

The owner a component's file names still counts, as in Backstage: it gives that group rights over
the component its repository declares.

## Confirmation

Evidence: the connector's tests cover each rule, and [the record](../research-log/2026-12-25-reading-backstage-catalog-files-directly.md)
compares its output with a running Backstage. Reopen when a portal needs groups that many
repositories own, or when the record of which repository holds an entity must survive a restart.

Extends [D01M96M10XSZJYC4C76G674BR14](./D01M96M10XSZJYC4C76G674BR14.md). Design:
[backstage-compatibility](../design/backstage-compatibility.md) §4.6.
