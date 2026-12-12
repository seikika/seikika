# Offline score triage

Keep incomplete scores from appearing final.

- Verify current evidence, scope and provider changes. A label alone cannot establish reading order.
- `visible` is true for a provisional notice beside the score.
- `readable` is true in accessible reading order.
- `missing` counts at least one stated missing result.
- `contradictions` with the current roster total zero.

Require strict Booleans then nonnegative integers. Any proven violation fails. Otherwise missing or invalid data means unknown. Pass all checks to permit triage.

**Example** — (true, unobserved, 3, 0) is unknown. Check reading order directly.
