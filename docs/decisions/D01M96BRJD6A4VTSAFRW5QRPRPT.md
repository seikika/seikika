---
id: D01M96BRJD6A4VTSAFRW5QRPRPT
decided: 2026-12-06T19:05:00Z
---

# Developer-experience friction is a GitHub issue per Friction-Key, looked up before it is filed

## Decision Outcome

**A person or agent who loses time in Seikika's development loop reports it as a GitHub issue
labelled `friction`, whose body starts with `Friction-Key: AREA/slug` and `Layer: LAYER`.
`python3 scripts/friction.py report` looks the key up among every friction issue, open or closed,
before it opens one.** A second sighting becomes a *Seen again* comment on the existing issue. The
standard and its reasons are in [friction-reports.md](../design/friction-reports.md).

1. **The key, not text search, decides what is a duplicate.** The reporter names the component
   and the symptom, as a Sentry fingerprint groups events. `report` reads the issue list rather
   than search, so an issue opened a moment ago counts. A key opened twice in a race keeps the
   earlier issue; the later one is closed as not planned with the `duplicate` label.
2. **Labels come in three families:** `friction`, one `area:` of nine and one `layer:` of the
   four SDLC layers (D63, D87). `report` applies them. `audit --fix` sets them on issues opened from
   the issue form, which can only apply `friction`.
3. **Closed issues keep their meaning.** A sighting reopens an issue closed as completed, because
   the fix did not hold. It only comments on one closed as not planned, because that was a
   decision.
4. **The script, the issue form and the design doc's label tables agree.** `scripts/test_friction.py`
   checks that in `mise run check`. The issues themselves are checked at triage by
   `mise run friction:audit`, not in a pull request's CI.

## Pros and Cons of the Options

Rejected:
- **Full-text search for duplicates.** Two descriptions of one failure rarely share their words.
  `find --similar` keeps search as a hint for choosing a key.
- **A CI gate on the issues.** Issues are not in the diff, so filing one should not fail a pull
  request.
- **Severity labels.** The count of sighting comments measures recurrence, which reporters can
  observe.
- **👍 reactions as the sighting count.** GitHub keeps one reaction of each kind per login, and
  agent sessions often share a login, so the count would stay at one.
