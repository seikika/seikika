# Campaigns and tracks

*Status: decided 2026-11-21 (D01M7Y11G0YZT23W26Z9D3XW68Y). Companion to
[scorecards-for-scorecards.md](./scorecards-for-scorecards.md) (continuous standards) and
[report-ux.md](./report-ux.md) (how progress is shown).*

---

## 1. Conclusion

**Scorecards are the always-on bar. Campaigns are time-bound focus. Tracks group both into programs.**

A campaign does not invent new checks. It names a fleet goal over one or more existing scorecards
(`includes`), optional milestones, and dates. The pipeline scores scorecards first, then derives
campaign progress. Agents and humans read the same numbers from report, CLI, API, MCP and UI.

| Concept | Lifetime | What it holds | Progress |
|---|---|---|---|
| **Scorecard** | Continuous | Rules and levels for one kind | Per-entity level |
| **Track** | Long-running program | Title, owner, description; optional home for campaigns and scorecards | None (grouping) |
| **Campaign** | Start → end (or open-ended) | `includes` of scorecard goals, `targetPercent`, milestones | `%` of in-scope entities meeting every include |

## 2. Peer systems reviewed

Primary sources: Spotify Soundcheck / Backstage plugin docs and READMEs, Cortex Initiatives docs,
OpsLevel Campaigns docs, Port Initiatives docs (vendor marketing hosts are often blocked in cloud
sessions; GitHub and docs mirrors were preferred — see [research-log/environment.md](../research-log/environment.md)).

| System | Ongoing | Time-bound | Goal shape | Steal | Skip (v1) |
|---|---|---|---|---|---|
| **Soundcheck** | **Tracks** (check ladders) | **Campaigns** (checks + filters + dates + milestones + target %) | Pass all selected checks | Naming; milestones; target %; entity + per-check views | Historical Campaign Insights curves |
| **Cortex** | Scorecards | **Initiatives** on one published scorecard | Level **or** rule subset + deadline + owners | `atLeast` and/or `rules` on an include; owner + end date | Notifications, workflows |
| **OpsLevel** | Rubric (org) vs scorecards (team) | **Campaigns** with DRAFT→ENDED | Scoped checks; promote to rubric later | Lifecycle (`draft` / active / `ended`); keep campaigns off the continuous rollup | Reminders; promote-to-rubric automation |
| **Port** | Scorecards | **Initiatives** dashboards | Rule or whole-card progress | Separate dashboard mode in the hosted report | In-product widgets beyond the static report |

**Cross-cutting:** config-as-code (no admin UI for campaign definitions); reuse scorecard outcomes;
show fleet progress before drill-down.

## 3. Manifest shape

```yaml
tracks:
  - name: maintainer
    title: Maintainer quality
    owner: group:maintainers
    description: Long-term standards for building Seikika itself.

scorecards:
  - name: maintainer-skill
    track: maintainer   # optional; groups the card under the track without a campaign
    # … levels, rules …

campaigns:
  - name: skill-silver
    title: Skills to silver
    track: maintainer
    owner: group:maintainers
    description: Every shipped skill reaches silver.
    start: "2026-11-01"
    end: "2026-12-31"
    targetPercent: 100
    draft: false
    # status: active   # optional override for snapshots / tests
    milestones:
      - name: half
        targetPercent: 50
    includes:
      - scorecard: maintainer-skill
        atLeast: silver
        # rules: [valid-frontmatter]   # optional; AND with atLeast when both set
```

### 3.1 Includes

Each include names one scorecard and at least one of `atLeast` or `rules` (non-empty).

| Field | Meaning |
|---|---|
| `scorecard` | Existing scorecard name |
| `atLeast` | Entity's level rank ≥ this level (scorecard levels order; `none` is below the first level) |
| `rules` | Named rules must have outcome `pass` |

An entity **meets** the campaign only if it satisfies **every** include (AND).

### 3.2 Scope and progress

1. **In scope:** entities that are **not** `skipped` on **every** scorecard named in `includes`
   (intersection). Per-scorecard `appliesTo` still decides skip via normal scoring.
2. **Meeting:** in-scope entities that satisfy every include.
3. **Percent:** `round(100 * meeting / inScope)` when `inScope > 0`, else `0` (to the nearest
   percent, for display), and at most 99 while any in-scope entity isn't meeting.
4. **On target:** `100 * meeting >= targetPercent * inScope` (default `targetPercent` is `100`):
   exact counts, not the rounded percent.
5. **Milestone met:** the same comparison with `milestone.targetPercent`.
6. **Measure:** when the included rules declare a `measure` (lines over a limit, matches of a
   pattern), its sum over in-scope entities. A campaign over counted standards pays this down.

Raw `inScope` and `meeting` counts are always emitted (deterministic for tests and ratchets).

### 3.4 Progress from a recorded start

A percentage of entities meeting the goal hides paydown inside entities that still fail: 120
violations in 40 files going to 114 in 39 files is 2.5% fewer files and 5.0% fewer violations.
So `seikika report --baseline` records each campaign's starting point in the baseline file the
first time the campaign is active (`campaigns.<name>: {start, recorded, inScope, short,
measure?}`) and keeps it while the campaign's `start` is unchanged. The summary and `-o json`
then show `sinceStart`: entities short of the goal, and the measure, from the recorded start to
now, with the percentage of the way to zero (negative when it went backwards).

| To | Do |
|---|---|
| Restart a campaign (a new scope, a new standard) | Change its `start`, or run `--update --accept <scorecard>` for an intended change to a scorecard it includes, then commit the baseline |
| Keep its history across a change | Leave `start` alone and don't `--accept` its scorecards; the paydown then counts from the original start |

### 3.3 Status

Computed after scores (wall-clock `asOf` = UTC date `YYYY-MM-DD`):

| Status | When |
|---|---|
| `draft` | `draft: true` |
| `scheduled` | not draft, and `start` is after `asOf` |
| `ended` | not draft, and `end` is before `asOf` |
| `active` | otherwise |

A manifest `status` string overrides the computed lifecycle value (for fixtures and frozen reports).
Progress fields are independent of status: an `ended` campaign still reports its final percent.

### 3.5 Reminders

This section is about the box: the server tells people ([D01MATXESGDPZ9P5MZPDRYVCXZ2](../decisions/D01MATXESGDPZ9P5MZPDRYVCXZ2.md)). A campaign
that asks for it reminds the owners of what falls short:

```yaml
    start: "2026-11-01"
    end: "2026-12-31"
    reminders: {start: true, daysBefore: [14, 3]}
```

| Property | How it holds |
|---|---|
| One reminder for one owner | An owner of forty services gets one, which counts them and names five. It says what is still to do when it is read, not when it was sent |
| Who is done hears nothing | It is not in the inbox, and not emailed, once nothing of the owner's falls short or the campaign is over |
| Nobody is told twice | What is stored holds the campaign, the owner and the day. Every instance writes the same row |
| Late is better than never, for two weeks | An owner whose entity falls short after the day is told within 14 days of it. A campaign that gets `reminders` long after its start waits for the next day it names |
| Nobody learns more than they may | It counts the entities the reader may view. A campaign over a scorecard whose results owners may not see reminds nobody |
| It waits for the sources | After a start, nothing is sent until every source this portal runs was read once or failed |

In the last 7 days a reminder has severity `high`, so email carries it without further settings
([notifications.md](./notifications.md) §9).

### Closing a Seikika campaign

Under [the internal governance decision](../decisions/D01MA3ME4T13K16QTKGZ26R80NN.md),
the track owner may close a met campaign. Verify a fresh, nonempty population
against the intended scope and target. Inspect missing inputs, unknowns,
waivers and scope changes. A zero shortfall from a stale snapshot is insufficient.
Record the revision, date, numerator, denominator and continuing check. Set the
actual end date and `status: ended`. Keep measuring the underlying standard.

Keep at most three active campaigns per track. Limit each to 120 days and
plan an intermediate milestone for goals longer than 30 days. Preserve
historical gaps. Adding an earlier milestone after completion would invent
progress. See the [closure records](../../.seikika/obligations/README.md).

## 4. Derived result

`Derived.campaigns`: name →

```json
{
  "status": "active",
  "track": "maintainer",
  "targetPercent": 100,
  "inScope": 32,
  "meeting": 28,
  "percent": 88,
  "onTarget": false,
  "measure": 120,
  "milestones": [{"name": "half", "targetPercent": 50, "met": true}],
  "entities": {
    "skill:plugins/…/scorecard": {"meeting": true},
    "skill:…": {"meeting": false, "gaps": ["maintainer-skill:atLeast silver (bronze)"]}
  }
}
```

`gaps` is present only when not meeting: one string per failed include.

## 5. Surfaces

| Surface | Behaviour |
|---|---|
| `seikika validate` | Unique track/campaign names; track refs; scorecard/level/rule refs; dates `YYYY-MM-DD`; each include has `atLeast` and/or `rules` |
| `seikika derive` / serve snapshot | Fills `Derived.campaigns` after scorecards |
| `seikika report` JSON/HTML/web | `tracks`, `campaigns` (defs + progress, and `sinceStart` with `--baseline`, §3.4), without a server; Campaigns mode in `<seikika-report>`; Overview lists active campaigns |
| `seikika report --baseline` summary | One line per campaign with a recorded start: entities short and measure, from the start to now |
| `seikika campaign [name]` | List or one campaign's progress and non-meeting entities (MCP `campaign_report`). With `--portal DIR [--baseline FILE]`, from one local run without a server, with the paydown since the recorded start |
| `GET /v1/campaigns` · `/v1/campaigns/{name}` | Same data, facet-visible entities only |
| `GET /v1/campaigns/{name}/history` | How many met it on each day, with Postgres |
| `GET /v1/views/campaign/{name}` | Composite for the minimal UI |
| Minimal UI | `/cgn` list via home; `/cgn/{name}` detail |

## 6. What v1 defers

| Deferred | Why |
|---|---|
| Reminders written by hand, or in words of your own | The dates and the state are the message. An administrator can announce the rest |
| Values of facts over time | Levels and rule outcomes are recorded by day ([dashboards.md §5](./dashboards.md#5-the-history-of-results-as-built)); fact values are not |
| Promote campaign checks into a "rubric" / org rollup | OpsLevel pattern; Seikika keeps campaigns off `repoRollup` |
| Campaign-specific CEL `appliesTo` | Scope comes from included scorecards' `appliesTo` |
| Admin UI / DB-held campaigns | Charter: config as code (D2, D33) |

## 7. Sources

- Spotify Soundcheck / Backstage plugin documentation (tracks, campaigns, Campaign Insights)
- Cortex Initiatives documentation (scorecard initiatives, level vs rule goals)
- OpsLevel Campaigns and Maturity Report documentation (lifecycle, rubric vs campaign)
- Port Initiatives / scorecard dashboard documentation
- [report-ux.md](./report-ux.md), [plan.md](../plan.md) §4.3 initiative sketch (now campaigns)
