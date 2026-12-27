# Moving a public Backstage catalog to Seikika

**Result: a fresh agent moved the Backstage project's own catalog with only the published guide.** All
299 entities of the seven supported kinds arrived, as 298, because two guest users share one email.
Every difference was explained by the guide or by references that are already broken in Backstage.

This tests [Move from Backstage to Seikika](../../npm/site/src/content/docs/operators/migrate-from-backstage.md)
on December 25, 2026, with the released Seikika 0.17.0 programs, OpenFGA 1.22.1 and a Backstage 1.58.0
app from `@backstage/create-app` 0.9.5. The app served
[backstage/backstage](https://github.com/backstage/backstage/tree/7506439984100ecc42738081339800d00dcdd84f)
from a local checkout: the root, `packages/*` and `plugins/*` descriptors, and its sample catalog.

## What arrived

| Kind | Backstage | Seikika | Why they differ |
|---|---|---|---|
| Component | 260 | 260 | |
| API | 7 | 7 | |
| System | 3 | 3 | |
| Domain | 3 | 3 | |
| Resource | 1 | 1 | |
| Group | 8 | 8 | |
| User | 17 | 16 | `default/guest` and `development/guest` have the same email |
| Location, Template | 26 | 0 | Not imported, as the guide says |

[`reconcile.py`](reconcile.py) compares each entity's fields and relations through both APIs. It found no
missing or extra entity, and these losses:

| Lost | Count | Cause |
|---|---|---|
| `ownedBy` relations | 247 | 17 owner groups do not exist in this Backstage. The owner stays as text |
| Links between domains | 4 | `subdomainOf` is not imported. Two links, seen from both ends |
| API relations | 3 | They point to a missing API, or to a component |
| Group descriptions | 8 | The package has no field for them |

The merged guest user shows the relations of both. It does not compare `spec.type` of systems and domains, which is also lost.

## Two readers

Each reader was a fresh agent told to use only the guide file.

| | First reader | Second reader, on the corrected guide |
|---|---|---|
| Catalog moved | Yes | Yes |
| With only the guide | **No.** It restarted the portal to pick up a change, and opened two other pages for sign-in | **Yes** |
| Workaround outside the guide | The two above | The test Backstage's embedded Postgres does not start as root, so it used SQLite |
| Problems reported | 15. The worst was that `freshness` was missing | 8. The worst was a recommended filter that returns nothing for a missing owner group |

The second reader also ran the permission policy, a token sign-in on Postgres and the move of one API
client. We then corrected the guide again and checked the new parts by hand: the double owner filter
(64 entities on the portal, where the relation alone gives 0), the policy test (3 of 3 checks, and a
failure when an expectation is reversed), and a portal started while Backstage was down (0 components
until a restart, then 200 on the first page). No third reader has followed the final text.

## Limits

- One catalog, and one that is mostly components with missing owner groups.
- Readers were agents, not people, and their context held this repository's `AGENTS.md`. They were told not to
  use it.
- No sign-in proxy was run. We checked `oidc` mode with a locally signed token.
- Turning Backstage off (step 8) was a decision on paper for both readers. Reading the files directly
  came later and was [compared by its author](../../docs/research-log/2026-12-25-reading-backstage-catalog-files-directly.md),
  with [`compare-records.py`](compare-records.py).
- Catalogs larger than a few hundred entities were not tried.

## Run it again

Start a Backstage with a static token, and a portal as in steps 1 to 5 of the guide. Then:

```sh
export SEIKIKA_CATALOG_TOKEN=paste-the-token
python3 experiments/backstage-migration/reconcile.py --backstage http://127.0.0.1:7007 \
  --portal http://127.0.0.1:8080 --as-user admin@acme.example
```

It exits with status 1 when anything differs, which includes the losses above. The finished portal,
with recorded fixtures and tests that need no Backstage, is in
[examples/backstage-migration](../../examples/backstage-migration/README.md).
