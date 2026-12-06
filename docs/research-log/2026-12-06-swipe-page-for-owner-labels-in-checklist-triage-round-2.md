---
date: 2026-12-06
---

# Swipe page for owner labels in checklist triage round 2

- Built for [checklist triage round 2](../../experiments/checklist-triage/real/README.md),
  addendum 3 (pre-registered in 44d4eee), from
  [label-page/build.py](../../experiments/checklist-triage/real/label-page/build.py). Published as a
  private claude.ai artifact; its page store is readable and writable by the owner only.
- Checked before publishing in headless Chromium at an iPhone 13 viewport: a touch swipe selects
  fail, saving reveals both adjudicators under the question, all 23 items reach
  the summary, and the page logs no errors. The first card also reads well in the dark theme. The first build's swipe never finished because the card
  missed the pointer release; capturing the pointer fixed it.
- The repository build reproduces the published page byte for byte, apart from the data it embeds,
  which is equal as JSON.
- Use: the owner answered three items (one pass, two unsure) and skipped three, within about three
  and a half minutes. They reported that the page helped them learn the problem space quickly, and
  asked to keep it as a model for human-in-the-loop pages across the four layers:
  [design/decision-pages.md](../design/decision-pages.md).
- The adjudicators, frontier tier and mid tier, each labelled all 23 items blind. Both transcripts
  are clean.
