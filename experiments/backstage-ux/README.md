# Seikika and Backstage, compared by eye and hand

How the two portals feel to use, on the same catalog and the same tasks. The
[measured comparison](../backstage-compare/README.md) covers speed, security and capabilities. This one
covers what a person sees. It is about the box: the hosted portal that Seikika serves.

This is a design review with [the audit rubric](../../.agents/skills/design-audit/references/rubric.md).
It is not a benchmark: agents judged screenshots and recorded browser sessions. No person outside the
project took part.

The tasks, states and rules below were committed before either portal was opened with this catalog.

## The two portals

| | Seikika | Backstage |
|---|---|---|
| Version | The effort branch, at the commit named in the results | `@backstage/create-app` 0.9.5 (1.58.0), its own frontend and plugins, production build |
| Setup | `seikika init --from-catalog`, plus what the published guides add for documentation and a template | The generated app, plus its own documented settings for the same things |
| Catalog | [catalog.py](catalog.py), 109 entities | The same files |

Neither portal gets a custom page or theme. If a task needs a feature that one product does not ship, the
result is `not offered`. That is a capability, already counted in the measured comparison, so it is
listed and left out of the experience scores.

## Tasks

| Id | Who | Task | Done when |
|---|---|---|---|
| D1 | Developer | From the landing page, find the service that takes card payments, with the word "payment" | Its page is open |
| D2 | Developer | On that page, find who owns it, its lifecycle, its source and its runbook | All four are named |
| D3 | Developer | Find what would be affected if `payments-api` stopped | The dependents are named |
| D4 | Developer | Find how to create a refund with the refunds API | The path, the body and the responses are named |
| D5 | Developer | Find what to do when the order placement queue keeps growing | The command in the on-call page is found |
| D6 | Developer | Create a service from a template, with one mistake on the way | The form explains the mistake and the result is shown |
| L1 | Team lead | List everything the Payments team owns | The complete list is on screen |
| L2 | Team lead | Find who is on the Payments team and which team it belongs to | People and parent are named |
| L3 | Team lead | Find which Payments services are not in production | `fraud-check` and `invoice-pdf` are named |
| O1 | Operator | Find what is wrong with `legacy-importer` | The missing owner and dependency are named |
| O2 | Operator | Find whether the catalog is up to date | A time or a status is found |
| O3 | Operator | Change the theme and find who is signed in | Both are done |

## States

An empty search, an entity that does not exist, a page still loading, a server that stops answering,
someone who is signed out, and someone who may not see an entity.

## What is recorded

For each page in a task: screenshots at 1280 and 390 pixels wide, light and dark, axe-core
violations, sideways scroll, and small targets, all from the same script. For each task: the fewest
clicks and typed characters from the landing page, and whether it can be done with the keyboard alone.

Since round 5 the script also records tables that are cut off, and how far down a phone the first
component starts.

## How it is judged

1. Three fresh reviewers each see both portals. They get the screenshots, the recorded steps, these
   tasks and the rubric. They do not see the source, each other's scores or who asked.
2. Each scores U1 to U10 and J1 to J4 for each portal, and each task as success, partial or fail. The
   score is the median.
3. A dimension is ahead or behind when the medians differ by one or more. Otherwise it is even.
4. Every dimension and task where Seikika is behind is published, whatever is fixed afterwards.
5. After the fixes, three new reviewers repeat it without the earlier scores.

## Round 6: keyboard, screen reader, phone and an existing template

*Committed before either portal was opened for this round.* The catalog, the people and the 12 tasks stay the
same. Seikika is built from its effort branch with two open pull requests merged in: running Backstage
templates (#950) and the second round on plugins. The write-up names the commits. Backstage is the same app as before.

| Id | Who | Task | Done when |
|---|---|---|---|
| D7 | Developer | Fill in an existing Backstage template, [the same file](https://github.com/seikika/seikika/pull/950) in both portals: a database with two tables | The review shows every answer and what will be made. Nothing is created |

| Way of use | Tasks | What is recorded |
|---|---|---|
| Keyboard alone | D1, D2, D4, D6, L1, O1 | Every key from the landing page to the answer, by the shortest way that needs no knowledge of the page's code. For each stop: what has the focus, and whether it can be seen. A stop is seen when its pixels differ from the same place without the focus |
| Screen reader | D1, D2, D4, D6, L2, O1 | What Orca says in Chromium for each key. Orca is real; only its voice is replaced by a text file |
| Phone, by touch | D1, D2, D5, D6, L1, O1 | Taps, typed characters, how far one has to scroll, and a picture at each step, at 390 by 844 |

The same person writes both routes, so each route has to say how it was found: the headings, landmarks or labels
that a reader would try first. A route that turns out not to be the shortest is corrected for either portal.

**Judging.** Three new reviewers follow the rules above. They also score each way of use from 0 to 4 with the
rubric's scale, for each portal. The median counts, and a difference of one or more is ahead or behind. They are
not told what changed or what earlier rounds found. What only one portal offers, such as tool panels, is listed
and not scored. All the places where Seikika is behind are published.

**What this cannot show.** Nobody who depends on a screen reader took part. Orca with Chromium on Linux is one
pair of many: NVDA and VoiceOver were not tried.

## Limits

- The reviewers can recognize both products. Their judgment stands in for people and does not
  replace them.
- The people who configured Backstage maintain Seikika. Both setups are here to check.
- The catalog is invented, and small.

## Results

[The audit of 26 December 2026](../../docs/audits/portal-and-backstage-2026-12-26.md) has all rounds, every
dimension where Seikika is behind, and what was fixed. [Round 6](../../docs/audits/portal-and-backstage-2026-12-27.md)
has its own page.

## Run it

Both portals need Node 24 and Postgres. Seikika also needs OpenFGA.

```bash
python3 experiments/backstage-ux/catalog.py /tmp/catalog
```

1. Create a Backstage app with `npx @backstage/create-app@0.9.5`, add [app-config.ux.yaml](app-config.ux.yaml) and
   [template/](template/), and serve its production build on port 7007.
2. Start the practice GitHub with `node examples/create-service/practice-github.mjs`. Without it, the
   template is missing and task D6 stops. Then serve [portal/](portal/) with `seikika serve` on port
   8080. A second instance without a signed-in person, on port 8081, gives the signed-out screens.
3. Record each one:

```bash
export PLAYWRIGHT_CHROMIUM_EXECUTABLE=/path/to/chromium
node experiments/backstage-ux/capture.mjs backstage /tmp/evidence/portal-a
node experiments/backstage-ux/capture.mjs seikika /tmp/evidence/portal-b
```

`ONLY=D6,D7` records just those tasks. D7 also needs the template of #950 in both portals, imported into Seikika
with `seikika template import`.

4. Record the tasks by keyboard, by touch and with the screen reader:

```bash
node experiments/backstage-ux/ways.mjs seikika keyboard /tmp/evidence/portal-b
node experiments/backstage-ux/ways.mjs seikika phone /tmp/evidence/portal-b
node experiments/backstage-ux/ways.mjs seikika reader /tmp/evidence/portal-b D1
```

`reader` needs Orca, Xvfb and `xdotool` on Linux. [orca/hear.mjs](orca/hear.mjs) starts them on a display of their
own, sends real keys, and writes what Orca hands to its voice. Record one task at a time.
