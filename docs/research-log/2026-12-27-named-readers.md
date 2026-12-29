---
date: 2026-12-27
---

# Named readers

For D01MAVGR827VKDRDBAX04BYE6CC. First we confirmed the gap on `aebf7fd1`: a facet maps to `can_view`,
`can_view_details` or the portal's `admin`, and nothing else. An owner-only field opens to another group through
`can_view_details` in the model, together with every other owner-only field, all rule outcomes and the details of
runs. An `operator` field opens only to administrators.

| Run | Result |
|---|---|
| `cargo test -p seikika-api --test named_readers`, with OpenFGA 1.22.1 | 5 passed. 37 reads were compared between two portals that differ only in the grant, for an administrator, an owner, a member and someone else |
| `cargo test -p seikika-surface-backstage --test catalog` | 6 passed. Filters, `totalItems` and `entity-facets` count a restricted value only for those who may read it |
| The same tests with a check removed: membership, `can_view`, the scorecard part, the explanation of an owner | At least one test failed each time |
| `seikika serve` on a copy of `examples/backstage-permissions`, with `apiSuppliers` granted to `group:acme/payments` | A member reads the field and gets 403 from `/v1/views/ops` and `/v1/connectors`. A person outside the group sees the marker. An administrator reads all three |
| The same with a model whose groups have no `member` | The server refuses to start and names the model file |

`explain?field=` of an ownership field follows the same rule for the claim and the code owners that it quotes.

Backstage's guide to policies was read on 2026-12-27. Its conditions apply to whole catalog entities, and it
describes no restriction of a field.
