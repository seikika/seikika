---
id: D01M8WVY9E7G9NKSNS232FAKY7T
decided: 2026-12-03T14:00:00Z
---

# Federation reads publications, whatever each layer stores

## Decision Outcome

Each layer of a federation keeps its inputs where its team chooses: memory, Postgres, an
adapter process that speaks the store protocol (protocol 1, JSON lines over stdio), or no
server at all, with a committed report. Federation depends only on the **report publication**,
which now carries a `publication` block: portal, snapshot, input version, store epoch, store
kind and `asOf`, the oldest observation below it.

A parent reads each child in `federation.reportSources` by one of four transports: `path`, `git`
(a file at a ref, local or remote, whose commits must descend from the accepted one), `url` (a
served child's report, read with a bearer token from a named variable and `If-None-Match`) or
`command` (standard output, cleared environment plus declared `env`). Sources refresh on their
own interval and carry `maxStaleness`.

Visibility is the intersection of two owners' decisions. The child shapes its report for the
principal behind the parent's token (the ceiling). The parent's `audience` per source (`public`,
`members`, `group:<id>` in the parent's own model, or `admins`, the default) decides which of
its viewers see it. A 401 or 403 from the child withdraws the publication; any other failure
keeps the last good one. A lower input version in the same epoch, or a non-descending commit,
is refused as a rewind; a new epoch is a counted reset.

Delegated permission checks at read time and a shared OpenFGA store are rejected: they couple
every parent read to its children at runtime and force one identity space. Exporting tuples
upward is deferred.

Extends [report composition](./D01M8FRFDEKE0F5XHG7ZSNEJ9S8.md), whose staged sources were read
once per start, and keeps D68's rule that no portal queries another's store. See
[federated storage](../design/federated-storage.md).
