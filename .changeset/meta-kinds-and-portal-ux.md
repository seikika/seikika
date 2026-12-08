---
"seikika": minor
"meta-scoring": minor
"@seikika/ui": minor
"@seikika/astro-report": minor
---

A kind can declare `role: meta` when it holds records about the standards, so its scorecards count as meta-standards (D01M99MSSYG6AVHB0KMES4WRTK9). The meta-scoring package marks `Finding` and `Waiver` that way, and reports mark reserved kinds. The report keeps the two sides apart: a scorecard or rule page lists only cards of its own role and links to the other side, and the overview counts rated entities for the work alone, with a separate progress line under the meta-standards. Entity pages show one small chip per scorecard instead of a single lowest-level badge, and scorecard and rule pages describe themselves with their description, rationale and rules. In the rail, Meta-standards folds and starts closed, the Catalog item opens and closes its kinds, which start open, and a kind filter appears only for long lists. The meta-catalog lists unused reserved kinds at zero. Level bars and counts on the overview and catalog pages link to the list filtered to that level (`?level=`), the filter can be edited from the cards view, and its inputs sit in one row on wide screens.
