---
id: D01MAV1A5M723MZV7TT1DCC5ERW
decided: 2026-12-27T05:59:25Z
---

# What a team needs after it leaves Backstage for its files

This is operator work, top-down, about a tool, the Git files connector's `backstage` setting, and about the box, which
hands a connector its earlier cursor. It extends [D01MATFDTW95SBHM7JP4XRVDN74](D01MATFDTW95SBHM7JP4XRVDN74.md) and
replaces the first limit of [D01MAV06R7TGJ01ZZ9BJKTCR2Y2](D01MAV06R7TGJ01ZZ9BJKTCR2Y2.md). It was decided in a coding
session and awaits the owner's review in the pull request.

**Problem.** Ten agents each moved a public catalog to its files, switched Backstage off and lived with the portal for a
week of edits. All ten would keep Backstage off, with conditions. The conditions and complaints that several shared:

| Complaint | Agents |
|---|---|
| An entity does not say which file declares it | 6 |
| Two declarations in one file: the portal used the first, Backstage the last | 2 |
| A `Location` that names a missing file shows only in the log | 2 |
| A broken `Location` freezes the healthy files it names | 1 |

**Decision.**

1. Each entity carries `backstage.io/managed-by-location` with its file, as in Backstage.
2. The last of several declarations in one file counts. Between files of one repository the first path still does.
3. A name without a file makes the read `partial`. The alert for incomplete reads fires, and removals go on.
4. When a file that named others is broken, the connector reads the files that were known through it.
5. After a change of a connector's settings or of Seikika's version, `welcome` has the earlier connector-wide cursor as
   `previous_state`, until the connector reports a new one. Every read is still a full one, so the connector must not
   resume there. The Git files connector takes from it which repository holds each entity, and under the same settings
   what the files declared.

**Alternatives.** Keeping `state` over a change would have other connectors resume from a cursor that no longer fits.
Using neither of two declarations in one file is safe and leaves clients without an entity that Backstage had. A
warning alone is what the agents did not see.

**Evidence.** Connector and hub tests cover each point. The connector before and after read 13 public catalogs, as
published and after the week. Apart from the new annotation, records differ only where one file declares an entity
twice. Writing the kept text as a stream took 0.2 seconds and 3 MiB of memory for 50,000 made-up components, where a
copy took 0.6 seconds and 370 MiB. [Agents and results](../../experiments/backstage-answer-key/README.md)

**Reopen** when a connector resumes from `previous_state`, or when a name without a file is left on purpose and its
alert is noise.
