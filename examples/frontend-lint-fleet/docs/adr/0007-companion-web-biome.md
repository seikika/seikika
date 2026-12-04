---
id: ACME-ADR-0007
decided: 2026-11-18
---

# Companion web may use Biome until it moves to Oxlint

**Decision (Acme front-end platform team).** `acme/mobile/companion-web` keeps Biome as its linter.
Biome cannot load `@acme/eslint-plugin`, so the project does not enforce the shared rules
`@acme/no-deep-imports` and `@acme/no-legacy-http`. We accept that until 2027-03-31.

**Why.** The team adopted Biome for formatting and linting speed in a React Native web shell
with no deep `@acme/ui` imports today. Oxlint can run the shared plugin through `jsPlugins`, which
keeps the speed and restores the shared rules; the team schedules that move after its next release.

**Mitigation.** The platform team reviews the project's imports at each `@acme/ui` major release.
**Next step.** Move to Oxlint with `jsPlugins`, or decide again at expiry, whichever comes first.
