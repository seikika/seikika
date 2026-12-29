---
id: D01MAVBKXR0FX4RNFQEKM00JR34
decided: 2026-12-27T09:00:00Z
---

# A personal access token belongs to a person, not to a name

## Context and Problem Statement

This is operator work, top-down, and about the box. It was decided in a coding session and awaits the owner's review in
the pull request.

**Problem.** Removing a person at the identity provider should end everything they can open. A stored token carries only
a name. The portal cannot tell a login that is no longer in the catalog from the name of a program, such as
`deploy-script`, which never was in it.

## Considered Options

**Alternatives.** Revoking the tokens when a person disappears cannot be undone, so one faulty read of the directory
would cost everyone their tokens. Refusing every name that is not in the catalog would stop the tokens of programs.
Asking for the kind of name in `token create` leaves the tokens that exist as they are, and depends on the answer.

## Decision Outcome

**Decision.**

1. While a token's name is the login or email of a catalog `User`, the portal records that person as its holder: the
   user's ID and `externalIds`. The first holder stays.
2. A token with a holder acts as that person, whatever they are called now. While they are not in the catalog, the
   answer is 403 `identity-unmapped`.
3. A user is the holder if they have one of the external IDs that were recorded. If none was recorded, the user's ID
   decides.
4. A token whose name was never a person's keeps working without the catalog.
5. The portal records holders before it serves a new snapshot. If it cannot, it keeps serving the one it has.

## Consequences

A person who is reactivated has their tokens again. Somebody new with the same login does not get them. Where users have
no external ID, they do. The tokens of people who left before the upgrade have no holder, so operators revoke them first.
Nor has a token that is issued in the instant its owner leaves.
If a new identity provider replaces every external ID, tokens must be issued again. Tokens in `SEIKIKA_PATS` have no
place to record a holder and follow the name. While the database cannot be written, removals wait, as they
do for connector batches.

## Confirmation

**Evidence.** `a_token_belongs_to_the_person_and_not_to_the_name` covers leaving, returning, a new login and a reused
one, and fails without point 5. `tokens_end_with_the_person` in `scripts/scim-acceptance.py` does the same through the
SCIM connector, two portal instances and Postgres.

**Owner and reopening.** The authentication maintainers own this. Reopen it when a directory changes external IDs of
people who stay, or when static tokens need the same rule.
