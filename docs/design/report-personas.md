# Report personas: operator, owner, CTO

*Status:* current. This document is about **the box**: who reads the published report and the hosted
portal, what each needs first, and the checks that prove the report meets those needs. It decides
the information hierarchy in [D01M8WNGJV4QYBRY621KEVSM8DA](../decisions/D01M8WNGJV4QYBRY621KEVSM8DA.md).

## Conclusion

Three people read the report. Each page is designed for one of them first.

| Persona | Works on | Lands on | Top three needs |
|---|---|---|---|
| **Operator** (portal or standards owner) | The standards themselves: meta-standards | Meta-standards index | See meta-standards apart; find the weakest and what blocks it; tell judged from checked from not assessed |
| **Owner** (service, team or repository owner) | The work they own | Overview, then their scope | Narrow to their area; compare with other groups; filter by any property |
| **CTO** (executive reader) | Nothing directly; decides where to invest | Overview, above the fold | One honest status; a few summary numbers; where to look |

These map to [the four SDLC layers](../sdlc.md): the operator works in the operator SDLC, the owner
in the user SDLC, and the CTO reads across both.

## 1. Operator: Priya, who improves the meta-standards

Priya owns the portal's standards. She runs `seikika report` against `.seikika/`, reads which
rules, scorecards, kinds and fields are untested, unexplained or undecided, and fixes the weakest.
A gold medal on a meta-standard tells her a standard is well-formed. It does not mean the work
passed, and she must never confuse the two.

| Need | Where the report meets it | Check |
|---|---|---|
| Meta-standards apart from standards | The rail has a Meta-standards entry with its own count. Its index (`#scorecards?role=meta`) opens with an introduction written for operators. The overview shows meta-standards in a separate panel after the work | Story `Pages/Seikika for Seikika/Meta standards`; the rail shows both entries when a report has both roles |
| The weakest meta-standard and what blocks it | The meta index is sorted weakest first, with a "Next" line naming the entities and the rule that would move the track. Each scorecard lists the blockers for its next level | Same story: the first row is the lowest level; "Next:" names a rule |
| Judged vs checked vs not assessed | Agent-judged and tool-checked marks on every row; hatched bars and pills, with "not assessed" in words, for anything no agent has assessed | Style guide, Foundations/Data visualization; axe and contrast checks on the hatch |

## 2. Owner: Sam, who improves what they own and compares

Sam owns a team's services and repositories in a large federation. They want to see their part,
know how it compares with other teams, kinds and sources, and find the entities to fix.

| Need | Where the report meets it | Check |
|---|---|---|
| Narrow to their area | The scope tree in the rail shows the federation hierarchy with entity counts. It opens fully when small and two levels deep when large, with a filter from ten scopes. Under 1100px it opens in a sheet | Probe contract `pages-relationships--team-ownership` picks a three-level scope at desktop and phone widths and checks it survives a reload |
| Compare with others | "How groups compare" on the overview ranks owners, sources or kinds by their entities' weakest levels, weakest first or strongest first, with the share at the top level and the count at none | Story `Pages/Seikika for Seikika/Overview` |
| Filter by any property | The explorer opens in a side sheet ("Explore catalog", or "Explore this page's N entities"). The cascade filter offers is, is not and contains for text; greater and less than for numbers; before and after for dates | The same probe contract filters by property, operator and value; `cascade-filter.test.mjs` covers the operators |

## 3. CTO: Dana, who reads the highest-level summary

Dana opens the report once a week, usually from a link, and rarely clicks. She needs to know
whether things are on track and where to look. She will not read a table of rules.

| Need | Where the report meets it | Check |
|---|---|---|
| One honest status | The overview hero: a status word ("Needs attention"), the repository's level as a medal, and one sentence on what caps it | Overview story at 1440px: the status is above the fold |
| A few summary numbers | Four stat tiles: share of checks passing, entities at the top level, scorecards with gaps, campaigns on target | Same story |
| Where to look | Group standings (weakest first), campaigns marked on or off target, tracks ordered furthest from goal | Same story; the tracks section names the track furthest from its goal |

## 4. Not served yet

| Gap | Persona | Note |
|---|---|---|
| Change over time | CTO | The overview has no trend; see [design-system.md](./design-system.md) §5, open item 3 |
| Saved views per owner | Owner | The explorer remembers its last view per report, not a named view per team |
| Bulk triage of meta-standard findings | Operator | Each scorecard is reviewed on its own page |

## Sources

- [Report UX](./report-ux.md), [design audit](./design-audit.md), [user SDLC](./user-sdlc.md),
  [SDLC layers](../sdlc.md).
- The stories and probe contracts named above, in `npm/report-ui/stories/` and
  `npm/report-ui/scripts/probe.mjs`.
