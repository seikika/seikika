---
date: 2026-12-03
pr: 351
commit: 38d704272e
---

# Entity pages from the guide template

[entity-pages.md](../design/entity-pages.md) §7 step 2. The entity body is now laid out from the
core's `guide` page spec: *What is it?*, *How good is it?*, *How do I get it to good?*, *How does it
relate to the rest?*, *Where does it live?*, *What can I do with it?*, *Every field*.

**On Seikika for Seikika.** `crate:seikika-api` shows six sections (no actions target it). *How do I
get it to good?* lists *Rust crates: run Clippy clean, Tests pass and report again* first, then
*Crates, reviewed by agents · bronze needs: No open findings* with its fix text, from the core's
`views`. `action:Swatinem/rust-cache` drops the next-steps section (nothing blocks it) and says
under *Where does it live?* that no source reports a location and what would link it. No block
raised an error on either page.

`npm/report-ui/fixtures/s4s.json` was regenerated with the command in `scripts/fixtures.sh`, so the
Storybook probe renders the guide layout. `scripts/assessment-fixture.mjs` fails on the current
report (an assessment id with no entity), so `s4s-assessments.json` was left as it was.
