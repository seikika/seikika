---
id: D01MAP487Z3MHQY5PH9FQQFGGWF
decided: 2026-12-25T08:14:35Z
---

# An entity a person may not see is answered as one that does not exist

## Context and Problem Statement

This is about the box. It was made in a coding session and awaits the owner's review in the pull
request.

**Problem.** Entity reads already gave 404 for a hidden entity. Moving a Backstage permission policy
([example](../../examples/backstage-permissions/README.md)) and a security review of the change showed
routes that did not:

| Route | What it told someone who may not see the entity |
|---|---|
| `GET /v1/actions` | The id of every entity an action applies to |
| `POST /v1/actions/{name}/previews` and `/runs` | The same ids in the refusal of a wrong target, and the full records of the action's `context` lookups |
| The same two, for an action only a hidden child portal offers | 422 instead of 404, which confirms the action's name |
| `GET /v1/commands/{id}` | What any refresh was asked to read and by whom, under an id that can be guessed |
| `PUT /v1/entities/{id}/native/{field}` | 403 or 409 for a hidden entity and 404 for a missing one |
| `POST /v1/entities/{id}/refresh` | 403 for a hidden entity and 404 for a missing one |

## Decision Outcome

**Decision.** Each of them now answers for a hidden entity exactly as for a missing one, and names
only entities the caller may see. A preview's `related` holds the visible entities, with hidden
facets replaced by the usual markers. The executor still gets every match, because the operator
wrote the lookup and the action runs with the operator's authority.

A command shows its status, counts and snapshot to everyone, and the rest to administrators. A child
portal's own lookups are left out of the parent's preview, because the parent cannot tell who may see
them. An approver whose approval cannot start the run gets the failed run, not the refusal worded for
the requester.

## Consequences

**Consequences.** An action whose permission reaches a person who lacks `can_view` on the target is
no longer offered to them. A 403 with the missing relation now means "you can see this, and may not
do that". `GET /v1/actions?entity=` lists only that entity under `entities`, so opening an entity page
does not check every entity of its kind.

## Confirmation

**Evidence.** `crates/seikika-api/tests/backstage_permissions.rs` compares the answer for a hidden
entity with the answer for a missing one on the entity reads and the routes above. A unit test in
`crates/seikika-exec/src/federation.rs` covers hidden child portals.

**Owner and reopening.** The maintainers own this. Reopen it if an operator needs people to run
actions on entities they may not see.
