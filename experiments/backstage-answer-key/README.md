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

## Thirteen readers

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
Afterwards the second reader's question gives the same four consumers, and the guide shows the grant. Reader 9 also found that the token which the guide called read-only could
register a location in Backstage. The guide now restricts it.

### Without Backstage

Readers 11 and 12 had the build with those repairs, 778a44dc, and two catalogs that no reader had seen: 24 entities
in one repository, and 77 in 34 repositories. Each did step 8 with the files, stopped Backstage, and made a week of
edits: changes, removals, a person leaving, a typo, a duplicate and a restart.

| | Result for both |
|---|---|
| Clients moved in step 7 | The same answers from the files as from the first portal |
| An edit | Arrived in 1.4 to 2.5 seconds |
| A person removed from a group | Lost access at the next read |
| A restart | Kept the data |
| A typo in one file | **Its entities disappeared, with no failed read.** In the repository with the groups it stopped every update of what people own |
| Would keep Backstage off | **No**, because of the typo |

Now a broken file keeps what it declared, is named as a failed read, and stops nobody else
([D01MATFDTW95SBHM7JP4XRVDN74](../../docs/decisions/D01MATFDTW95SBHM7JP4XRVDN74.md)). The case was repeated on a served
portal with the catalog of 34 repositories. Two files were broken, one of them with the groups, while another component
was edited and a third was removed. Then the portal was restarted and the files repaired. Only the removed component
was missing at any point, the edits arrived in about 2 seconds, and `GET /v1/connectors` named both files until their
repair. Step 8 now also names the parts of the manifest that both readers had to find out to copy.

**Reader 13** had that build and a third catalog that no reader had seen: one repository with 35 entities, its groups
and people included. It broke a component's file and a group's file, and restarted while the second was broken.
**It would switch Backstage off for this catalog and keep it off,** if files are checked before a merge and groups move
to their own repository. All clients gave the same answers with Backstage off, and edits arrived in about 2 seconds.

It found that the typo in the component still delayed two removals in the same repository until the repair, and that a
removed person's token worked until then. Now only a file that declared groups or users, or that names other files,
does that. A test covers it, and no reader has tried it. Reader 13 also added a repository whose
`catalog-info.yaml` was not read, because `init` had listed only the names it found. `init` now always lists that name.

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
