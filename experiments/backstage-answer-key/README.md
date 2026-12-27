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

## Thirty-one readers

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

**Readers 14 to 23** each had a public catalog that no reader had seen, the guide, and a build of ec09bfa1. They
worked at the same time and did not know of each other or of earlier results. Each did the whole guide, stopped
Backstage and the first portal, and made a week of edits: changes, additions, removals, a new repository, a person who
joins and one who leaves, a broken component file, a broken file with groups or people, and a restart while a file was
broken.

**All ten would switch Backstage off and keep it off. All ten named conditions.** None said yes without any, and none
would go back.

| Reader | Catalog, entities without locations | What came closest to a no |
|---|---|---|
| 14 | Generated files, 132 | The other of two declarations in one file was used, for 11 entities |
| 15 | One repository with 153 files, 159 | The same, for one entity |
| 16 | Groups beside components, 545 | After a restart, a typo in a component kept a removed person's access |
| 17 | 2,025 repositories, 2,025 | Removing a repository that `orgFrom` names froze all membership |
| 18 | Groups beside components, 50 | As reader 16 |
| 19 | No groups, 24 | A missing `---` removed an entity without a message |
| 20 | Two namespaces, 20 | A broken `Location` froze the files it names |
| 21 | 59 folders of one repository, 57 | The portal's process ended once. Another reader had killed processes by name at that time |
| 22 | One repository, 18 | A removed person kept access while the file with people was broken |
| 23 | Groups and domains only, 15 | As reader 22 |

What they agreed on:

| | Result |
|---|---|
| Clients, Backstage on and off | The same answers from the files in all ten |
| An edit | Arrived in 1.2 to 3.1 seconds |
| A broken file | Kept its entities in all ten, also over a restart |
| Most frequent conditions | Check files before a merge. Alert on incomplete and on failed reads. Keep groups and people in a repository of their own. Revoke a leaver's token as well. Run the portal under a service manager |

Repaired after this round: the missing `---`
([D01MAV06R7TGJ01ZZ9BJKTCR2Y2](../../docs/decisions/D01MAV06R7TGJ01ZZ9BJKTCR2Y2.md) came with it), removals after a
restart, two declarations in one file, a broken `Location`, a `Location` that names a missing file, and entities that
did not name their file ([D01MAV1A5M723MZV7TT1DCC5ERW](../../docs/decisions/D01MAV1A5M723MZV7TT1DCC5ERW.md)). Each has a test, and readers 24 to 29
tried them. A broken file with groups or people still keeps membership as it was, by design.

**Readers 24 to 29** tried those repairs on six of the ten catalogs, two at a time. None knew of the earlier results.
The week now held more mistakes: a missing `---`, an entity declared twice, a broken component file, a broken
`Location` and one with a misspelled file name. Then came a bad day. While a file was broken, somebody left, another
repository declared the broken file's component as its own, and the portal was restarted. Readers 26 and 27 began on
the code of 0.20.0 and upgraded on that day.

**All six would keep Backstage off, all with conditions.** Readers 26 and 27 would not on 0.20.0, because there a
misspelled name removes entities and only the log says so.

| Reader | Catalog of | Build | What came closest to a no |
|---|---|---|---|
| 24 | 14 | 7ded2387 | Mistakes that only the log shows |
| 25 | 20 | 7ded2387 | A misspelled `Location` target: another repository took the component and kept it after the correction |
| 26 | 18 | cbf8170d, then 7ded2387 | As reader 25 |
| 27 | 17 | cbf8170d, then 7ded2387 | As reader 25 |
| 28 | 16 | 2cc45259 | `targets` without its colon removed 271 of 558 entities, with no message |
| 29 | 19 | 2cc45259 | Mistakes that only the log shows |

| What the first ten named | Now |
|---|---|
| A broken `Location` freezes the files it names | Gone in all six: edits of those files arrived |
| An upgrade or a restart while a file is broken | Gone: no owner changed, a removed person stayed out, and removals arrived |
| Backstage uses the other of two declarations in one file | Gone. Between two files of one repository the choice still differs, for 4 of 5 entities of reader 28 |
| An entity does not name its file | Gone in Seikika's own API. The compatible API still names the portal |
| A name without a file shows only in the log | Gone: it raises the alert |
| **Conditions that stay, for all six** | Check files before a merge. Alert on incomplete and failed reads, and on some lines of the log. Revoke a leaver's token as well. Protect the repository with the people. Keep the checkouts current. Run under a service manager, with backups |

So the repairs removed complaints, and not one of the most frequent conditions.

**The misspelled `Location` was repaired after readers 24 to 27.** Reader 29 tried it: the component stayed and an edit
of its file arrived. The case of reader 28 was repaired after that and has a test, and no reader has tried it. On a
served portal, 0.20.0 gave the component to the other repository for good. The repaired build kept it with its owner
over the claim, a restart, a change of settings and the correction. An older portal that already gave an entity away
does not take it back.

Open after that round: duplicates, a misspelled kind and held removals raised no alert, and an owner that does not exist
was not mentioned at all.

**Readers 30 and 31 had a check before merges,** [`seikika catalog check`](../../docs/decisions/D01MAVNCQGSTY446T2K4MYXCE2X.md),
and the alerts for duplicates and misspelled kinds. Reader 30 moved a catalog of 34 repositories in a company with
GitLab, reader 31 one repository with 50 entities in a company with GitHub. The task was that of readers 24 to 29. It
also said that colleagues change the files through merge or pull requests, and asked them to set up what they would
really run. It did not name the check. The guide did.

**Both would keep Backstage off, both with conditions, and the check is still one of them.** What changed is its form:

| | Readers 24 to 29 | Readers 30 and 31 |
|---|---|---|
| Check before a merge | Write one, with a list of what to ignore | Make the supplied one a required job, set up once per repository |
| Mistakes of the week that it stopped | | All five for each reader, with the file and the reason |
| Alerts | Three metrics, and lines of the log | Metrics and readiness |
| The other conditions | Update the checkouts, revoke a leaver's token, protect the people, a service manager and backups | The same |

They found faults in the check too, repaired since:

| Fault | Now |
|---|---|
| With a portal to ask, it refused all five repairs of a broken file in the repository with the groups | All five pass. The 17 commits of reader 31's week were checked again against the running portal: each mistake fails and each repair passes |
| A withdrawn claim on another repository's entity counted as a removal | A note names the repository that has it |
| A person leaves while a file with groups is broken, and nothing says that they may keep access | A note says so |
| The example for GitLab did not ask the portal, so an owner that does not exist passed | Both examples pass the portal's address and token |

Open: a checkout that disappears removes its entities without an alert when it holds less than 90% of them. The guide
now has a script that updates checkouts in place, which both readers missed.

## Limits

- Descriptors with a remote `$text` or URL target were not fetched, so those entities are missing on both sides.
- The largest compared catalog has 307 entities, and most have few people. Readers 14 to 31 were agents of one model.
  They added invented people to most catalogs, read local checkouts, and spent minutes, not a week. The larger entities were not timed.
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
