---
id: D01MAP987FEWP484WMBDM9Q7YC3
decided: 2026-12-25T09:55:00Z
---

# GitHub.com accounts sign in by account id

## Context and Problem Statement

This is about the box: how a served portal learns who is at the browser. It extends
[D01MAP487Y245V9DAXKZNEXCKNY](D01MAP487Y245V9DAXKZNEXCKNY.md), which accepted only OpenID Connect. It
was made in a coding session and awaits the owner's review in the pull request.

**Problem.** GitHub is a common way into Backstage, and GitHub.com sends a person no ID token. A team
whose only shared account is GitHub had to run a broker or a proxy to adopt Seikika.

## Decision Outcome

**Decision.** `SEIKIKA_AUTH_MODE=github` signs people in through an OAuth app the operator registers.
The person is the one catalog `User` whose `externalIds` hold `github-id:` and the account's
number, or `github-node-id:` and its GraphQL node id.

| Question | Answer |
|---|---|
| Why not the username, as many Backstage portals do? | Its owner can rename, and anyone can then claim the old name and be let in as them. Backstage deprecates its username resolver for this reason, and GitHub tells apps to use the id |
| Why not the email? | A work address is often not the account's primary one, and reading the others needs a scope |
| Why a mode of its own? | The other mode's settings, such as a subject claim, would do nothing. The server refuses them |
| Why no organization check? | It needs the `read:org` scope. The catalog already lists who may enter, and is checked on each request |
| Why two ids? | GitHub tells apps to use the number. Backstage's import and its resolver use the node id, so a moved catalog already holds that one |
| How do ids arrive from Backstage? | The Backstage package reads `github.com/user-id` from the one connector entry `githubIds` names. It reads none by default, because the annotation decides who signs in as whom |
| How is that entry known? | A map rule can read `connector`, the entry whose token delivered the record. `record.deployment` would not do: a remote connector writes it |

## Consequences

**Limits.** GitHub.com only. Leaving the GitHub organization does not end access; leaving the catalog
does. An operator has to collect the ids once.

## Confirmation

**Evidence.** `crates/seikika-api/tests/signin_github.rs` runs the flow against a GitHub that lies.
`packages/backstage/tests` covers the annotation. No run used GitHub.com itself: the coding session
could not reach its sign-in endpoints. The [design](../design/browser-sign-in.md) §4 lists the threats.

**Owner and reopening.** The maintainers own this. Reopen it when someone needs GitHub Enterprise
Server, organization membership as a condition, or a second provider in one portal.
