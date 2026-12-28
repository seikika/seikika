---
date: 2026-12-27
---

# The core before and after two moves

Checks [the decision that capabilities plug into the server](../decisions/D01MATQNM6BB5112H80MJMNYSZW.md). Two builds
with the `quick` profile were compared on one 4-CPU cloud machine: the effort branch at 0d390a05, and the
same with both moves. The comparison scripts are in the project's files, not in this repository.

**Size.** The first line is the measure the site publishes. It counts tests inside source files, comments and blank lines.

| Lines of Rust in the core | Before | After |
|---|---|---|
| As published | 125,791 in 14 crates | 88,631 in 13 crates |
| Code only | 90,646 | 61,005 |

Of the 29,641 lines of code that left, about 24,600 are the command line, which no longer counts because the server
cannot call it. The server crate itself went from 23,514 to 19,999. The workspace has about 330 more lines in all.

**Behavior.** 7,470 answers were compared: each route and MCP read tool about each entity of five example portals, as four
readers and one who is not signed in. After times and process ids were blanked, none differed. The examples were served
from fixtures, so answers read live from a tool were covered by the tests only.

**Speed.** On a portal of 5,000 components with 30,000 records, both builds took turns. Medians in milliseconds:

| | Before | After | The old build against itself |
|---|---|---|---|
| Publish one change | 681 | 685 | 680 and 680 |
| of which recompute | 148 | 155 | 151 and 147 |
| Entity page | 0.46 | 0.47 | 0.45 and 0.46 |
| Workloads | 2.15 | 2.17 | 2.11 and 2.08 |
| Search | 30.7 | 30.6 | 30.2 and 30.2 |
| Peak memory, MiB | 444 | 448 | 442 and 443 |

With the two builds in each other's place, the new one recomputed in 156 and the old one in 152. The remaining difference
is within what the old build shows against itself. The first measurement was worse: 214 against 172, because the
workloads copied every record that the old code had taken over. `Projection::of_records` hands records over instead.

**Program size.** The release build grew 3.8%, from 68.3 to 70.8 MB. Most of it is generic code that is now compiled into
more than one crate: 1.40 of the 1.55 MB of added functions are further copies of functions that were already there.
With the `quick` profile it grew 5.3%.

A program that only serves (`cargo build -p seikika-serve --example server`) links 311 crates, against 374 for `seikika`.
It is not shipped. A portal with `languages:` still starts `seikika resolve`, so the server is not yet complete without the command line.

## Again on 0.20.0

The owner chose to adopt both moves after 0.20.0. They were then merged with the effort branch at 60eb0bdc, which holds
that release and about 40 further pull requests, and compared with it on another machine of the same kind.

| Lines of Rust in the core | Before | After |
|---|---|---|
| As published | 138,487 in 15 crates | 95,708 in 13 crates |
| Code only | 99,180 | 65,349 |
| Code in `seikika-api` | 25,795 | 22,023 |

7,475 answers were compared and none differed. Publishing one change took 674 ms before and 675 ms after, search 28.2 ms
both times, and peak memory was 459 and 445 MiB. With the `quick` profile the program grew 5.0%.

The new template engine (`seikika-scaffold`) is linked into the command line and the connectors, so it is outside the core by
the new measure. The limit on long pages came to documents meanwhile, and moved with them without a change to the trait.
