---
date: 2026-12-27
---

# Two portals by keyboard, phone and screen reader

**Finding.** Agents who read recordings of the same tasks scored Seikika ahead of Backstage on all 14 dimensions, and with the keyboard, a screen reader and a phone. [The audit](../audits/portal-and-backstage-2026-12-27.md) has the scores, what Backstage does better, and the limits.

**How.** [ways.mjs](../../experiments/backstage-ux/ways.mjs) drives both portals. For the screen reader, [hear.mjs](../../experiments/backstage-ux/orca/hear.mjs) sends X key presses to Orca and headed Chromium on a private display. A small speech server takes the place of the voice and writes each phrase to a file. Three agents who had not seen the change scored the results.

**What the recording showed that pictures did not.**

- The header covered both skip links, so nobody could see them. A check now compares the pixels of each stop with and without the focus.
- The first link followed from the home page lost the focus in portals without standards. A listener started again at the top.
- Kinds and their counts were spoken as one word, *Component33*.
- A heading in Backstage’s API page is announced as a button, and Enter does nothing until the keyboard focus is moved there.

**Traps for the next recording.**

- A route that stops is often the fault of the route. Read the transcript before blaming a portal. This happened with four routes, in both portals.
- Orca’s keys `b` and `h` move its own cursor. The keyboard focus can stay behind.
- Orca refuses to run as root beside Chromium’s sandbox, so the driver runs both as `nobody`.
- The browser draws the suggestions of a `datalist` itself. A script cannot choose one, so D7 fills in what the choice would.

**Limits.** One screen reader and one browser on Linux. No person who depends on either took part.
