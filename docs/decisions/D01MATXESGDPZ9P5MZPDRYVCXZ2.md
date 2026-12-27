---
id: D01MATXESGDPZ9P5MZPDRYVCXZ2
decided: 2026-12-27T05:10:00Z
---

# A campaign reminds the owners of what falls short, once for each owner and day

## Context and Problem Statement

This is operator work, top-down, about the box: the inbox tells people about a campaign. It adds to
[D01M7Y11G0YZT23W26Z9D3XW68Y](D01M7Y11G0YZT23W26Z9D3XW68Y.md) and [D01MAP58HX5Q514SG6C4QXXJR30](D01MAP58HX5Q514SG6C4QXXJR30.md).
It was decided in a coding session and awaits the owner's review in the pull request.

**Problem.** A campaign has a goal and a date, and only people who open it learn of them. Teams that come from
Soundcheck expect the owners to be told.

## Decision Outcome

**Decision.** `campaigns[].reminders` names days: the start, and days before the end. Without it nobody is told. On each
day the portal puts one notification in the inbox of each owner of something that falls short. The stored row holds the
campaign, the owner and the day. What is still to do is worked out for the reader at each read.

## Considered Options

**Alternatives.** A notification for each entity would send an owner of forty services forty messages. A stored count
would be wrong as soon as a service improves, and correcting it would make the message new again. Reminders on by
default would message a whole organization when an operator upgrades.

## Confirmation

**Evidence.** `a_campaign_reminds_the_owners_of_what_falls_short` serves the reference portal: two owners get their own
count and someone who owns nothing in the campaign gets nothing. The unit tests cover the days.

**Reopen** when owners ask for reminders between the days, or for one message about several campaigns.
