---
id: D01M90YXPQ6PSWJBAHWRSE9ZFPJ
decided: 2026-12-04T16:41:42Z
---

# A waiver can cite the organization's own decision record

**A waiver's `decision` is a Seikika decision id or the portal-relative path of a decision record
ending in `.md`.** An id still resolves to `../docs/decisions/<id>.md`, beside a `.seikika/` portal.
A path such as `docs/adr/0007-companion-web-biome.md` resolves from the portal root. The validator
refuses either when the file is missing. A `decided:` line in the record's front matter starts the
waiver's span (`waiverMaxDays`), as before.

**Why.** Before this, a waiver could cite only this repository's decision layout. An operator
portal at an organization (the [front-end lint fleet example](../../examples/frontend-lint-fleet/README.md))
keeps its architecture decision records elsewhere, under its own names. It would have had to copy
each one into a ULID-named file beside the portal to waive a rule. The waiver should point at the
record the organization already keeps.

| Alternative | Why not |
|---|---|
| A portal-level `decisionsDir` setting | Still forces ULID names, and one directory per portal |
| Any string, unchecked | A waiver must name a decision that exists (waivers.md) |
| URLs to an external ADR tool | Not checkable offline; a path is |

Amends [waivers.md](../design/waivers.md) (the `decision` field).
