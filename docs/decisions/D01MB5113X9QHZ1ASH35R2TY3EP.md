---
id: D01MB5113X9QHZ1ASH35R2TY3EP
decided: 2026-12-31T03:07:00Z
---

# Any reader can check that a portal serves its sources

## Context and Problem Statement

This is operator work, top-down, about the box: whether a portal remembers what its sources say. It was decided in a
coding session and awaits the owner's review in the pull request.

Agents that set up a portal end by proving that it serves what their catalog files say. `seikika verify` counts
entities and needs an administrator's token, so they wrote scripts that parse the files and compare owners,
lifecycles and members. The scripts repeat rules of the connector, such as lowercase IDs, and most were wrong at first.
[Measurements](../research-log/2026-12-31-where-agents-spend-steps-when-they-set-up-a-portal.md)

## Considered Options

- Describe the rules in the guide, so that the scripts come out right.
- Compare the output of `seikika connector records` with the API. Records are not entities: the maps are in between.
- Run the portal's own connectors and derivation where `verify` runs, and compare the entities.

## Decision Outcome

The last one, as `seikika verify --sources`.

1. Every entity and field is compared, in both directions, and up to five differences are named.
2. A token that only reads is enough. The checks that need an administrator say that they were skipped, and `ok` is
   `null` for them in JSON. Without `--sources`, they still fail for such a token.
3. A field that the caller may not see is counted as hidden, and is no difference.
4. What the portal says about itself is not compared. A connector that only panels ask is not run, so its secret is
   not needed.
5. Refusing strangers now includes a made-up token and the headers in which proxies name a person.

## Consequences

The connectors and access to the sources must exist where the command runs. A mistake in the connector or in a map is
in both sides and is not found. A source that changes during the check can differ until the portal has read it, so the
command tries again until its time is up.

## Confirmation

`crates/seikika-cli/tests/verify_sources.rs` runs it against a served portal with the same files and with others.
Unit tests cover a missing, a changed and a surplus entity. Fresh agents used it in place of their scripts.

Reopen when a portal passes and still serves something other than its files, for a reason that is not in the list
above.
