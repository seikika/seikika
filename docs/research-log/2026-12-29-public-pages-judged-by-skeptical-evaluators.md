---
date: 2026-12-29
---

# Public pages judged by skeptical evaluators

**Finding:** no evaluator would have chosen Seikika for a whole company from the public pages. Some
reasons are facts about the product. Others were gaps in the pages, and this change closes those.

## Method

Seven fresh coding agents played evaluators and read the README and a local build of the website.
They did not read the source. Four judged the pages of release 0.20.0 as published: a new platform
lead, a team that runs Backstage, a security reviewer and an engineer at a startup. Three judged or
followed the rewritten pages. No human evaluator took part.

| Evaluator | Published pages | Rewritten pages |
| --- | --- | --- |
| New platform lead | Backstage | Backstage, and a trial on a laptop |
| Team that runs Backstage | Stay | Stay, and a trial beside Backstage |
| Security reviewer | Reject | Not repeated |
| Engineer at a startup | A trial | Followed the new guide to the end without getting stuck |

## What the pages left out

- The home page did not present a developer portal or name Backstage.
- The path from one's own services to a portal was the nineteenth page that the engineer opened.
- Maturity, upgrades and a team's own plugins were missing from the comparison.
- The README and the capability page called action pages planned, although 0.20.0 has them.

## Reasons that remain

One maintainer, no audit log, no software bill of materials, plugins that must be rebuilt, and
integrations that never ran against the vendor's own service.

## Examples that ran

- The installer, `init --from-catalog`, `install` and `serve` ran with 0.20.0 and with main at
  c090b9961, on Linux, without a database. A second agent repeated this with 0.20.0.
- `catalog draft` ran with main. Release 0.20.0 does not have it.
- On 2026-12-31 the same path ran with the published 0.21.0, including `catalog draft`. It showed the
  drafted services, and a file without an owner left the others visible.
- The TypeScript examples of the component guide passed the compiler in strict mode against the
  contract. They were not built into a portal in this check.
- The JavaScript surface in the surfaces guide served and refused requests in a portal from main.

## Faults of the program

- An open entity page did not show a changed file after 90 seconds. A reload showed it. The page
  asked for the snapshot every 10 seconds.
- `init` prints a step with a PostgreSQL address, although `serve` runs without a database.
- With an incomplete catalog in 0.20.0, the home page does not say why services are missing.
