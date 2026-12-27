---
id: D01MAR58W2J9DMQ1Y4KE8GQ3B1B
decided: 2026-12-26T03:20:00Z
---

# A team's page gathers its panels, announcements are notifications, and eight plugins get no equivalent

## Context and Problem Statement

This is top-down work, on the central portal, and about the box. It was made in a coding session and awaits
the owner's review in the pull request. [Panels](../design/tool-panels.md#5-a-teams-page) ·
[Announcements](../design/notifications.md#86-announcements)

**Problem.** After [D01MAR2918JH5W2SB8DNP1JS1DK](D01MAR2918JH5W2SB8DNP1JS1DK.md), 11 of the 32 most
downloaded Backstage plugins had no equivalent. Panels were also only on components, so a team with 20
components had to open 20 pages to see what waits for it. Announcements reached an inbox, and only from a program.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| How does a team see its open work in one place? | A panel with `team: true` also appears on the owner's page, with the lines of everything the team owns |
| Whose keys does it read? | Only those of entities the reader may view, with the panel's `facet` checked on each. At most 30 keys, three at a time |
| Who may announce something? | A portal administrator, in the portal or through `POST /v1/announcements` |
| What is an announcement? | A notification to `everyone`. Its banner is on each page until the reader dismisses it or its time ends |
| Which other tools get a package? | GitHub's security alerts and Datadog's monitors |

**What gets no equivalent, and why.**

| Plugin | Why not |
|---|---|
| GraphiQL | It tries out a GraphQL API. The portal shows an API's definition, and API tools have their own client |
| Explore | Search, the pages by kind and the tech radar lead to the same things |
| Shortcuts | A browser's bookmarks do this |
| Q&A | An answer is worth most where people already ask, and a second forum splits them |
| Entity feedback | A rating of a component tells its owner little. A standard can be challenged where it is shown |
| Cost insights | The plugin has no source of costs of its own: each company writes one. A panel can show a cost tool that answers `GET` |
| Todo | A linter finds these comments where they are fixed, and a scorecard can read its result |
| Confluence search | Search would need a copy of the wiki, with its permissions. That cannot be shown to be safe without a real Confluence |

## Considered Options

**Alternatives.** A page of its own for pull requests, as Backstage's board has, would leave alerts, incidents
and issues on other pages. A new store for announcements would need its own read marks, delivery and
permission. Letting an entity's owners announce to everyone would let any team put a banner on every page.

## Consequences

**Limits.** Two components in one repository share its pull requests, so a line does not say which of the two
it concerns. A team with more than 30 keys sees the first 30, and the panel says so.

## Confirmation

**Evidence.** `a_team_page_gathers_the_panels_of_what_the_team_owns` and
`an_announcement_reaches_everyone_and_only_an_administrator_makes_one` in `crates/seikika-api/tests/authz.rs`,
`scripts/tool-panels-acceptance.sh`, and [the trials](../research-log/2026-12-26-tool-packages-checked-against-software-nobody-here-wrote.md).

**Owner and reopening.** The portal maintainers own it. Reopen it when an operator who is choosing between the
two products names one of the eight as a reason, when a team outgrows 30 keys, or when someone other than an
administrator needs to announce.
