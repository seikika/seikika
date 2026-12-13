# External distribution

Downloads can outlast access.

- Verify current evidence, scope and provider changes. Summary checks miss embedded records.
- `authorized` is true for this recipient across all embedded fields.
- `retention_allowed` is true after access withdrawal.
- `reviews` counts at least one independent review of this exact export.
- `private_fields` exposed total zero.

Require strict Booleans then nonnegative integers. Any proven violation fails. Otherwise missing or invalid data means unknown. Pass all checks to permit distribution.

**Example** — (unknown, true, 1, 0) is unknown. Check each embedded field against recipient permissions.
