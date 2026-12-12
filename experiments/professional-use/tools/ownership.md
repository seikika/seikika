# Mixed coverage handoff

Prevent lost follow-up.

- Verify current evidence, scope and provider changes. Enrollment alone cannot verify routing.
- `failure_route` is true for a verified failure destination.
- `evidence_route` is true for a verified evidence gap destination.
- `acknowledgments` counts at least one handoff acknowledgment.
- `conflicts` counts zero unresolved ownership disputes.

Require strict Booleans then nonnegative integers. Any proven violation fails. Otherwise missing or invalid data means unknown. Pass all checks to permit handoff.

**Example** — (true, unknown, 1, 0) is unknown. Confirm which team accepts missing evidence requests.
