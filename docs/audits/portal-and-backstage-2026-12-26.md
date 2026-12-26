# The portal beside Backstage, 26 December 2026

*Status:* two rounds of review by agents, on the same catalog and tasks for both portals. No person outside the project took part.

**Result.** Before this change the portal lost to Backstage on 12 of 14 dimensions. It led on accessibility and tied on voice. After the fixes, three new reviewers scored it ahead on 13 and level on one, and all three would use it every day. The [tasks and rules](../../experiments/backstage-ux/README.md) were committed before either portal was opened with this catalog.

This is about the box: the hosted portal of an operator, as developers, team leads and operators use it.

## Scores

Medians of three, from 0 to 4. A 2 means the reader succeeds with effort, a 3 means success with rough edges.

| Dimension | Backstage, round 1 | Seikika, round 1 | Backstage, round 2 | Seikika, round 2 |
|---|---:|---:|---:|---:|
| U1 Answer first | 3 | 1 | 2 | 4 |
| U2 Reader’s language | 3 | 1 | 2 | 3 |
| U3 Recognition over recall | 3 | 2 | 2 | 3 |
| U4 Hierarchy | 3 | 1 | 2 | 3 |
| U5 Data integrity | 3 | 2 | 2 | 3 |
| U6 Consistency | 3 | 1 | 2 | 3 |
| U7 Wayfinding | 3 | 2 | 2 | 3 |
| U8 Honest states | 2 | 1 | 1 | 3 |
| U9 Accessibility | 2 | 3 | 1 | 4 |
| U10 Density and responsiveness | 2 | 1 | 2 | 3 |
| J1 First impression | 3 | 2 | 2 | 3 |
| J2 Feel of use | 3 | 2 | 2 | 3 |
| J3 Progress and pride | 2 | 1 | 1 | 1 |
| J4 Voice | 2 | 2 | 1 | 3 |

**Backstage did not change between the rounds, and its scores still fell.** Reviewers in round 2 saw the same Backstage pictures and gave 13 dimensions one point less. A score depends on what stands next to it, so read each round as a comparison of two portals. Do not subtract one round from the other. [All scores](evidence/portal-and-backstage-2026-12-26/panel.json)

## Tasks

Clicks and typed characters come from recorded sessions, which start on the landing page. *Not done* means that the answer was not on the screen.

| Task | Backstage | Seikika before | Seikika after |
|---|---|---|---|
| D1 Find the payments service | 2 clicks, 8 typed | 1, 7 | 1, 7 |
| D2 Owner, lifecycle, source, runbook | 2, 8 | **Not done** | 1, 12 |
| D3 What depends on it | 2, 8 | 1, 12 | 1, 12 |
| D4 How to create a refund | 3, 0 | 1, 6 | 1, 6 |
| D5 What to do when the queue grows | 2, 19 | 1, 19 | 1, 19 |
| D6 Create a service, with a mistake | 7, 48 | 6, 48 | 6, 48 |
| L1 Everything the team owns | 2, 13 | 0, 0 | 1, 0 |
| L2 The team and its parent | 2, 13 | 1, 0 | 1, 0 |
| L3 What is not in production | 0, 0 | **Not done** | 0, 0 |
| O1 What is wrong with an entity | 2, 6 | **Not done** | 1, 6 |
| O2 Whether the catalog is current | **Not done** | 2, 12 | 1, 12 |
| O3 Theme and who is signed in | 2, 0 | **Not done** | 2, 0 |

In round 2 all three reviewers counted all 12 tasks as success on Seikika. On Backstage they counted 10. O2 failed, and L1 was partial because the owned items appear by name only in a tall graph.

| Check | Backstage | Seikika before | Seikika after |
|---|---:|---:|---:|
| Pages with a serious axe violation | 8 of 11 | 3 of 12 | 0 of 12 |
| Widest sideways scroll on a phone | 0 px | 627 px | 0 px |

[All measurements](evidence/portal-and-backstage-2026-12-26/measures.json)

| | Backstage | Seikika before | Seikika after |
|---|---|---|---|
| Landing | ![The landing page in Backstage](evidence/portal-and-backstage-2026-12-26/landing-backstage.png) | ![The landing page in Seikika before the change](evidence/portal-and-backstage-2026-12-26/landing-before.png) | ![The landing page in Seikika after the change](evidence/portal-and-backstage-2026-12-26/landing-final.png) |
| Service | ![A service page in Backstage](evidence/portal-and-backstage-2026-12-26/component-backstage.png) | ![A service page in Seikika before the change](evidence/portal-and-backstage-2026-12-26/component-before.png) | ![A service page in Seikika after the change](evidence/portal-and-backstage-2026-12-26/component-final.png) |
| Team | ![A team page in Backstage](evidence/portal-and-backstage-2026-12-26/team-backstage.png) | ![A team page in Seikika before the change](evidence/portal-and-backstage-2026-12-26/team-before.png) | ![A team page in Seikika after the change](evidence/portal-and-backstage-2026-12-26/team-final.png) |

## What changed

| Problem | Fix |
|---|---|
| Every imported entity showed the portal's operator as its owner | An `owner` field that holds a group or user id is the owner ([decision](../decisions/D01MAR9PRQCEN49DJ3R5G8EBKBF.md)) |
| Links from the catalog file were lost | `packages/backstage` keeps `metadata.links` |
| Names that are not in the catalog went unnoticed | The page lists them, and says which is the owner and which the dependency |
| The landing page reported scorecards the portal does not have | Home lists what the reader's teams own, with lifecycle and system |
| Search needed the results page and hid documentation | The search box suggests entities, pages and API operations |
| Navigation mixed the catalog with the portal's own model | The catalog, standards and administration are separate groups. Operations shows only to administrators |
| A wrong form value gave a schema error at the end | The error is beside the field and suggests a value that works |
| No theme choice and no name | An account menu has both |

The offline report is unchanged. The new layout applies only where a portal hosts the report.

The browser suites of the compiled portal ran only after round 2, and found four losses in this change that the reviewers had not seen. A kind that names no key facts had its only content folded away. Home no longer linked the software guide. The snapshot of an entity page and the exact check of an action were no longer shown. All four are back, and none of them is scored here.

## Where Seikika is still behind

- **API examples.** Backstage shows an example request body. Seikika lists the fields and types.
- **A team's purpose and contact.** Backstage shows both. The portal does not read them, because the reserved Group kind has no field for them.
- **After a request.** Backstage marks finished steps. Seikika shows plain text under the form, and the service exists only after approval.
- **Loading.** All three reviewers preferred Backstage. The portal now names what it opens and shows progress, but it still says Seikika until the portal's own name arrives.
- **Health on the home page.** Neither portal shows progress there. Deprecated and experimental services look like the others in Seikika.
- **Phone header.** Its rows take about a third of the first screen.
- **Words.** *Entities*, *kinds* and *portal model* are still visible to developers.

Some problems from round 2 were fixed after it: old text in the search box, the team heading, the form's suggestion, the notice when the server is down, the operations summary, and the loading line. The recordings and checks ran again afterwards. The scores did not, so they describe the version before these last fixes.

## Limits

- The reviewers are agents looking at pictures and recordings. They can recognize both products.
- The people who configured Backstage maintain Seikika. [Its settings](../../experiments/backstage-ux/app-config.ux.yaml) are there to check.
- The catalog is invented and has 109 entities. Neither portal had a custom page.
- In round 1 our script opened the wrong documentation page on Seikika. We corrected the script before round 2. The recorded task itself used search and was not affected.
- Nobody tried a screen reader, and nobody timed the tasks.
