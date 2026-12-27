# Backstage as the answer key

**Result: on 18 public catalogs, Seikika gives Backstage's answer to 4,451 of 4,505 catalog requests. Of the rest, 50
have a named reason and 4 are one fault in the source files.** The build before this work gave 3,126, and 1,197
differed without a good reason.

This is about a tool: the [Backstage surface](../../crates/seikika-surface-backstage/README.md), with the connector and
package that feed it. It asks one question. If a team points its clients at Seikika, do they notice?

## Method

1. Each catalog is loaded into its own Backstage 1.58.0 backend, from a checkout on disk.
2. A Seikika portal reads that Backstage as step 2 of the
   [migration guide](../../npm/site/src/content/docs/operators/migrate-from-backstage.md) says.
3. [`compare.py`](compare.py) builds requests from the values that the catalog holds: every kind, filter, relation,
   facet, name lookup, text search and order that Backstage's client and common plugins ask for, up to 40 per
   template. It sends each to both and compares the entities or counts.
4. A difference counts as explained only if one of the reasons in the script applies to that request.
5. [`client.cjs`](client.cjs) reads the portal with Backstage's own `CatalogClient`, and holds every entity to
   Backstage's own validators.

The catalogs have 17 owners, and hold 862 entities of the seven kinds that Seikika imports. One spans 163
repositories. They are untrusted data and are not copied here. We name none of them, because a fault in a file is
its owner's to publish.

## Results

| | Same | Explained | Different |
|---|---|---|---|
| Before, effort branch at 762276a7 | 3,126 | 182 | 1,197 |
| First version, at 6d19ed6b | 4,421 | 80 | 4 |
| After missing APIs keep their consumers | 4,451 | 50 | 4 |

| Why an answer still differs | Requests |
|---|---|
| People share one email, so they are one person. One catalog, where six people become one | 36 |
| The relation is to an entity that is not in the catalog. It was 32 while missing APIs were dropped | 2 |
| Location and Template are not imported | 6 |
| `consumesApis` names something that is not an API | 5 |
| A group has two parents, and Seikika keeps one | 1 |
| Not explained: `system` written on a System, which has no such field | 4 |

`client.cjs` passes on all 18: paging is complete, all API definitions are identical, and no entity is invalid that is
valid in Backstage. These still get lost without a request noticing: annotations and labels of people, the letter
case of emails, and `spec.dependencyOf`, whose relation stays.

## Ten readers

Fresh agents migrated a catalog with only the guide. Each finished steps 1 to 7. The last two had catalogs that no
earlier reader had seen.

| Round | Readers | Would switch their clients | What decided it |
|---|---|---|---|
| Before | 3 | None | References, annotations and relations changed |
| First repair | 3 | None | Answers spelled references in full, so scripts that compare short names found nothing |
| Second repair | 2 | None | The guide's read-only token was refused with HTTP 403. Both said the data would not stop them |

The token now works, and a page without a limit has 200 entities as in Backstage, where it had 20. 

**The last round** used 6d19ed6b, the first build that no reader had asked to change:

| Reader | Would switch their clients | What decided it |
|---|---|---|
| 9 | Yes, one at a time, with Backstage still running | Both its clients gave the same answers, 13 of 13 lookups in one, once the caller had a grant to read everything. It had to guess that grant |
| 10 | Not all. Yes for one that looks up entities, no for one that reads API relations | "Who consumes this API" gave 0 where Backstage gave 4, with HTTP 200, because Backstage could not load that API |

Neither would turn Backstage off, because Seikika still reads from it and they had not tried the other sources.
Afterwards the second reader's question gives the same four consumers, and the guide shows the grant. **No reader has
tried the build with those repairs.** Reader 9 also found that the token which the guide called read-only could
register a location in Backstage. The guide now restricts it.

## Limits

- Descriptors with a remote `$text` or URL target were not fetched, so those entities are missing on both sides.
- The largest catalog has 307 entities, and most have few people. The larger entities were not timed.
- The Backstages ran without a permission policy, and the comparison reads as an administrator.
- Requests come from templates, not from recorded traffic. Readers were agents, whose context held this repository's
  `AGENTS.md`. They were told not to use it.

## Run it again

Start a Backstage with a static token, and a portal as in steps 1 and 2 of the guide. Then:

```sh
export SEIKIKA_CATALOG_TOKEN=paste-the-token
python3 experiments/backstage-answer-key/compare.py \
  --backstage http://127.0.0.1:7007 --portal http://127.0.0.1:8080
NODE_PATH=PATH-TO-A-BACKSTAGE-APP/node_modules node experiments/backstage-answer-key/client.cjs \
  http://127.0.0.1:7007 http://127.0.0.1:8080
```

`compare.py` exits with status 1 when a request differs without a reason. `client.cjs` exits with status 1 when a
check fails that the real Backstage passes.
