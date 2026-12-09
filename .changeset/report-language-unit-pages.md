---
"seikika": minor
"languages": minor
"@seikika/astro-report": minor
---

The core resolves every file to a Language and the Units that own it (D01M9CRSW2S96VQCG91H9CDSGZN). Two reserved kinds, `Language` and `Unit`, are fed by the new `seikika-languages` core connector when the manifest has a `languages:` section, which also holds per-language profiles: tools by role and run mode, standards, review checklists, skills and dialects. `seikika resolve PATH` answers for one file, even one that doesn't exist yet, and `seikika skills preflight` starts with that answer. Classification follows GitHub Linguist through the `seikika-linguist` crate.

The `languages` package now adds tokei's counts to the reserved `Language` as `tokei.*` fields instead of declaring its own `Language` kind: read `entity.tokei.code` where you read `entity.code`, and add `languages: {}` to a portal that includes the package. Entity pages show a Language's share, profile and checks, and a Unit's subject and languages.
