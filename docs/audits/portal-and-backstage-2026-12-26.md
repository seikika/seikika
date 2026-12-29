# The portal beside Backstage, 26 December 2026

*Status:* four rounds of review by agents, on the same catalog and tasks for both portals. No person outside the project took part.

**Result.** Before this change the portal lost to Backstage on 12 of 14 dimensions. It led on accessibility and tied on voice. After the fixes, three new reviewers scored it ahead on 13 and level on one. We then closed the four gaps they named, and three more reviewers scored it ahead on all 14. All six would use it every day. A fourth round, after the home page began to show what needs attention, gave the same result. The [tasks and rules](../../experiments/backstage-ux/README.md) were committed before either portal was opened with this catalog.

This is about the box: the hosted portal of an operator, as developers, team leads and operators use it.

[Round 6](portal-and-backstage-2026-12-27.md) added the keyboard, a screen reader, phone use and an existing Backstage template.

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

### Round 3

Three new reviewers got the same instructions, tasks, rubric and Backstage pictures, and new pictures of Seikika. They were not told what had changed. The medians equal those of round 2 except on two rows:

| Dimension | Backstage, round 3 | Seikika, round 3 |
|---|---:|---:|
| U1 Answer first | 2 | 4 |
| J3 Progress and pride | 1 | 2 |

- **Tasks.** All three counted all 12 as success on Seikika. On Backstage O2 failed again, and two of them counted L1 as partial.
- **States.** All three preferred Seikika’s loading screen. In round 2 all three had preferred Backstage’s.
- **One serious finding.** Two of three noted that Operations counted one problem where an entity had two, because it missed the owner that is not in the catalog. It was fixed after the round.
- J3 is still the lowest score. No page shows a team what is already in good order.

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

## The four gaps of round 2, closed before round 3

| Gap | Now |
|---|---|
| API examples | Each JSON body has an example that can be copied. It is the author's own, or one made from the schema and labelled so |
| A team's purpose and contact | The [Group kind](../decisions/D01MAREVH5MTEBPXNMQQKYZGRV9.md) has a description, a shared email and links, and `packages/backstage` fills them |
| After a request | The page lists the steps from request to checked result, says who must approve, and follows the run by itself |
| Loading | The first screen names the portal and the page, and shows the shape of what follows. The name comes from the reader's last visit, because the server tells it to nobody who is signed out |

## What the reviewers of round 3 still found

- **Nothing stands out on the home page.** Deprecated and experimental services look like the others, and nothing says what needs attention or is in good order.
- **Same names.** Two search results called *Payments API* differ only by their kind.
- **Words.** *Entities*, *meta-catalog* and *portal model* are still visible to developers.
- **Lists.** The components page has many filters, and the list of siblings gives no sign that it goes on.
- **Documentation pages** do not show the owner or the lifecycle.
- **Fixed after the round, not scored:** missing owners in Operations, the heading above a team's members, and the phone header, where search and the account menu now share a row.

Some problems from round 2 were fixed after it: old text in the search box, the team heading, the form's suggestion, the notice when the server is down, the operations summary, and the loading line. The recordings and checks ran again afterwards. The scores did not, so they describe the version before these last fixes.

## Round 4: what needs attention

The home page now starts with what waits for the reader: approvals, requests that failed, urgent messages, failing rules, and entities of their teams that refer to something missing or deprecated. Everything comes from facts the portal already had. Three new reviewers got the same instructions, and one more picture of Seikika: the home page of somebody who approves requests. One request already waited when the pictures were taken.

- **Scores.** Seikika is ahead on all 14 dimensions. Its medians equal those of round 3, except U7 Wayfinding, which went from 3 to 4. The median of J3 Progress and pride stayed at 2, although this change was made for it.
- **Tasks.** All three counted all 12 as success on Seikika. On Backstage O2 failed again, two counted L1 as partial and one counted D6 as partial.
- **Fixed after the round, not scored.** Two waiting requests looked the same, so each now has the name it asked for and its time. The page also says what was checked and found in good order. Lifecycles stand out in lists and on entity pages, not only at home. Operations lists each problem on its own line.
- **Still open.** On a phone, the filters of the components page fill the first screen, and a table in Operations is cut off. When the server is down, the page no longer says when its data was read. Operations uses internal words, and two search results with one name are hard to tell apart.

## Round 5: phones, freshness and words

This round started from the list that round 4 left open. Three new reviewers got the same instructions and tasks, the same Backstage pictures, and new pictures of Seikika.

- **Scores.** Seikika is ahead on all 14 dimensions. Its medians equal those of round 4, except U8 Honest states, which went from 3 to 4. U10 Density and responsiveness stayed at 3, although most of the work was done for phones.
- **Tasks.** All three counted all 12 as success on Seikika. On Backstage O2 failed again.
- **Phones.** The first component now starts 642 px down a screen of 844 px. Before, only filters fit on that screen. No table on the recorded pages is cut off. The story checks now fail when either comes back, except for the data grid, which scrolls sideways by design.
- **Freshness.** A page opened while the catalog was changing lost its details and asked the reader to update. It now loads the newest catalog by itself. When the server is down, the page says when its data was loaded and what is missing.
- **Fixed after the round, not scored.** A lifecycle has one color in every list. The count of a team's entities names those without a lifecycle. *Portal setup* is listed only for administrators. The button that continues a request is the most prominent one.
- **The story catalog, assessed with Seikika.** Independent agents judged the [review map](../design/storybook-review.md) six times with the rubric `storybook-review-quality`, each time after the earlier findings were repaired. The first failed three of four criteria, and [the sixth](../../.seikika/assessments/storybook-review-quality/storybook-review/portal.yaml) passed all four. They found faults that the page reviewers had missed: the keyboard focus was lost after a retry, a dismissed announcement and changes in the inbox, and a timed-out request did not say that the work may still finish. No screen reader was used.
- **After round 5, not scored.** *Used by* reads *Used directly by*. The home page tells every reader when what their teams own was last read. On a 1280 by 800 desktop the first component starts at 514 pixels, it was 637. A finished request opens what it made, with working links.
- **Still open.** The home page is long on a phone. Commands inside a sentence have no copy button. A finished request links only to addresses that its executor returned. Nobody has used the portal with a screen reader.

## Limits

- The reviewers are agents looking at pictures and recordings. They can recognize both products.
- The people who configured Backstage maintain Seikika. [Its settings](../../experiments/backstage-ux/app-config.ux.yaml) are there to check.
- The catalog is invented and has 109 entities. Neither portal had a custom page.
- In round 1 our script opened the wrong documentation page on Seikika. We corrected the script before round 2. The recorded task itself used search and was not affected.
- Nobody tried a screen reader, and nobody timed the tasks.
