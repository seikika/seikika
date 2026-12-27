---
id: D01M974GY521ZQJ5WYY5BY2P3E1
decided: 2026-12-07T02:30:00Z
---

# A repository-health finding no check catches is a GitHub issue per Finding-Key

## Decision Outcome

**A defect or gap that a review found and that no scorecard, stored assessment or CI check reports
is filed as a GitHub issue labelled `health`, whose body starts with `Finding-Key: AREA/slug` and
`Layer: LAYER`, by `python3 scripts/friction.py report --kind health`.** It follows the friction
rules of [D01M96BRJD6A4VTSAFRW5QRPRPT](D01M96BRJD6A4VTSAFRW5QRPRPT.md) (one issue per key, sightings,
reopening, races) in its own namespace. The standard is
[friction-reports.md](../design/friction-reports.md) §6. This is the maintainer SDLC.

1. **Only findings nothing else will raise again are filed.** In the repository-health A/B of
   2026-12-07, the Seikika arm raised 10 of its 12 findings again in round 2, because they came
   from scorecards and stored assessments. The free arm raised 8 of its 18 again, and a real bug
   from round 1 was dropped though its code had not changed. A finding a scorecard reports is
   already kept by the ratchet; a finding nothing checks is lost unless it is written down.
2. **The kinds are separate namespaces.** A `Finding-Key` is looked up only among `health` issues
   and a `Friction-Key` only among `friction` issues, so the two never collide or merge. Both share
   the `area:` and `layer:` labels. Three areas join the nine of D01M96BRJD6A4VTSAFRW5QRPRPT:
   `code`, `security` and `tests`, which friction may use too.
3. **The fixer confirms the finding first and prefers adding a check.** A finding that no longer
   reproduces on `main` is closed as completed with the commit that fixed it. A fix that adds a
   check (a lint, a scorecard rule with fixtures, a test) moves the finding to the scorecards,
   where it cannot come back unseen.

## Pros and Cons of the Options

Rejected:
- **Filing every finding of a review.** Findings a scorecard already reports would duplicate what
  the ratchet keeps, and their issues would go stale as the scores move.
- **Reusing the `friction` label with a category field.** Friction is time lost in the loop and is
  triaged as such; a hollow fuzz target or a broken link is not.
- **A separate script.** The lookup, race and audit rules are the same; a kind is a label and a key
  line.
