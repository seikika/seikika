---
date: 2026-12-26
---

# Fresh agents set up a portal with sign-in, before and after four fixes (2026-12-26)

**This was a pilot, with one run in each case. It finds friction and supports no claim about which product is easier.** A scored comparison needs five runs per
product and a bar fixed beforehand. [Four earlier rounds](../../experiments/setup-ab-4/RESULTS.md) on a simpler task, without sign-in, went mostly against Seikika.

Each agent got a new Linux container, an empty PostgreSQL 16 server, an OpenID Connect provider written for the test, its product's source and guides, and one
of two starting points:

- **Files:** the real `catalog-info.yaml` files of 20 repositories of one organization (21 components, 112 resources), and a made-up file of 15 groups and 12 people.
- **No files:** 13 of those repositories with only a README and CODEOWNERS, and a JSON list of teams.

The portal had to hold the catalog in PostgreSQL, let a person in the catalog sign in from the browser, refuse everyone else, and answer its API with a token. A script
checked each portal afterwards, in a real browser too. Six passed at once. The first two failed only on sign-in, because our script opened pages that do not exist. With the
addresses corrected, both passed that check too.

| Start | Product | Tool calls | Tokens | Seconds |
|---|---|---|---|---|
| Files | Seikika before | 18 | 108,166 | 310 |
| Files | Backstage 1.58.0, first run | 18 | 131,209 | 630 |
| Files | Seikika after | 9 | 95,294 | 127 |
| Files | Backstage 1.58.0, second run | 18 | 126,233 | 908 |
| No files | Seikika before | 14 | 94,070 | 204 |
| No files | Backstage 1.58.0, first run | 10 | 89,368 | 303 |
| No files | Seikika after | 6 | 71,390 | 124 |
| No files | Backstage 1.58.0, second run | 12 | 96,643 | 286 |

**The first two rows had no browser on the machine.** Both agents spent several calls on getting one, and all later runs were given one, so the drop from 18 to 9 is not all due
to the fixes. Two agents ran at a time, which affects the seconds. The Seikika programs were built from the effort branch, and came from a stand-in for a release on the same machine.
Every agent also had this repository's `AGENTS.md` in its context.

## What cost Seikika's agents their steps

| Friction | Runs | Now |
|---|---|---|
| Sign-in and catalog files were in two guides, and `init` named only tokens | 2 of 2 | Step 4 of the [catalog files guide](../../npm/site/src/content/docs/operators/catalog-files.md) covers both |
| A restart loop written by hand | 2 of 2 | `--detach` starts a crashed server again |
| OpenFGA left behind by a killed server, found and ended by hand | 2 of 2 | The same process ends it |
| `init` wrote an owner that the catalog lacks, with no option to name one | 2 of 2 | `--owner`, checked against the groups |
| No `createdb` on the machine | 2 of 2 | `serve` creates the database |
| A static token without the `tbx_` prefix was accepted at start, then refused on each request | 1 of 2 | The server names the entry and does not start |
| The guide asked for HTTPS and mentioned loopback only in its table of errors | 2 of 2 | Said where HTTPS is asked for |
| Health probes filled the log | 2 of 2, after the fixes | Not fixed. Leaving them out of the log broke the documented way to check that logs and traces match, so we took that change back |

Not fixed here: `init` cannot build components from directories and CODEOWNERS, and the home page lists every reference to a system that no file defines as something that needs attention.

## What cost Backstage's agents theirs

A YAML error in one file stopped updates for all repositories read through one pattern (measured by one agent). An empty `links:` dropped an entity with only a warning in the log.
OpenID Connect needed about 60 lines of React and a package that the guide does not name. The guest provider had to be removed in three places. Both agents on the files start wrote
their own entity provider for the first two. Part of this comes from [a guide that we wrote](../../experiments/setup-ab-4/guides/backstage-catalog-files.md), which a scored comparison
must repair first.
