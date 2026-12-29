---
date: 2026-12-27
---

# SCIM from Entra and Okta

Operator work, top-down. The question: can a company that manages people and groups in Entra ID or Okta run Seikika
without workarounds, and does removed access go away? [Decision](../decisions/D01MATYYW1A7YJRTFMZZMD6BPJF.md)

**No tenant of either provider was used.** What they send was read in their documentation and in two write-ups of
recorded requests. The pages were read through a web reader that summarizes.

## What the providers send

| Subject | Entra ID | Okta |
|---|---|---|
| Changes | PATCH, with `op` capitalized | PATCH, or PUT with the full object, depending on the kind of integration |
| Someone leaves | `active` as the text `"False"`, or as a boolean with a compatibility flag. `DELETE` 30 days later | `active: false` without a path. Users are not deleted |
| A member leaves | `Remove` on `members` with a list. The standard says this empties the group | `members[value eq "…"]`, or the full list |
| Lookups | `eq`, joined with `and`. The connection test looks for a user that does not exist | `userName eq` and `displayName eq`, pages of 100 |
| Failures | Tried again in later cycles, less and less often | Listed as a failed task. A person has to retry it |
| Nested groups | Direct members of an assigned group only | Not sent |

Backstage reads both directories on a schedule instead. Its Microsoft Graph module can include subgroups and
filter users and groups. Its community module for Okta builds a hierarchy from a group attribute. Both show a removal at the next read.

## What was run

| Check | Result |
|---|---|
| The connector's tests, over the real in-memory store | 28 passed |
| The store contract, on memory and PostgreSQL 16 | Passed |
| `scim2-tester`, an independent client | 145 checks passed, 9 warnings, 5 failed. Four need `/.search` across all resource types, which neither provider uses. One removes `active`, which is refused on purpose because it would let a deactivated person back in |
| `scripts/scim-acceptance.py`, 400 random changes through two connectors and two portal instances, with kills, lost answers and late batches | Everyone could open exactly what the provider's groups give them. 827 requests had to be sent again. 40 batches arrived late, and 15 of them were refused |
| The same script with a connector that does not name `if_version` | Failed: a confirmed group was gone |
| Sign-in by a permanent ID, with a local OpenID Connect provider | Follows a rename. Refuses an old login, a removed person and two people with one ID |

In that script, 20 removals of five kinds took 0.71 s in the middle and 0.72 s at most, from the provider's request
until both instances refused the person. Half a second of that is the portal's wait for more changes.

One instance with a release build on a machine with four processors, shared with the client and PostgreSQL:

| People, all in one group | Creating them, 8 requests at a time | One member leaves | Connector restart | Connector memory |
|---|---|---|---|---|
| 2,000 | 18 s | 0.6 s | 0.1 s | 19 MB |
| 10,000 | 79 s | 0.7 s | 0.3 s | 49 MB |

With two instances, a batch that reaches the one that does not lead waits about 0.1 s for the leader.

## Limits

- Someone removed by the provider keeps their access until the provider says so. Entra ID's cycle is about 40 minutes.
- A personal access token stops with its owner and returns with them. Without `externalIds`, somebody new with the same
  login gets it. Tokens in `SEIKIKA_PATS` follow the name.
- While the portal is down, a change is tried for 20 seconds and then refused with 503. Okta does not repeat it.

## Sources

- Microsoft: [SCIM endpoint](https://learn.microsoft.com/en-us/entra/identity/app-provisioning/use-scim-to-provision-users-and-groups),
  [compatibility flag](https://learn.microsoft.com/en-us/entra/identity/app-provisioning/application-provisioning-config-problem-scim-compatibility),
  [known issues](https://learn.microsoft.com/en-us/entra/identity/app-provisioning/known-issues),
  [how provisioning works](https://learn.microsoft.com/en-us/entra/identity/app-provisioning/how-provisioning-works)
- Okta: [SCIM 2.0 protocol reference](https://developer.okta.com/docs/api/openapi/okta-scim/guides/scim-20/)
- Recorded requests, secondary: [WorkOS](https://workos.com/blog/okta-entra-id-scim-requests), [SSOJet](https://ssojet.com/blog/scim-patch-okta-vs-entra)
- Backstage: [Microsoft Entra ID org data](https://backstage.io/docs/integrations/azure/org),
  [Okta module](https://www.npmjs.com/package/@roadiehq/catalog-backend-module-okta)
- [scim2-tester](https://github.com/python-scim/scim2-tester)
