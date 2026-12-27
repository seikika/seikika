---
id: D01M9G7X9HH856F7EC2M41ZZ1SE
decided: 2026-12-10T13:00:00Z
---

# tokei and Open Code Review add their facts to the core's Unit and Language, and their own kinds go

## Context and Problem Statement

**The core's `Unit` and `Language` are the only units and languages a portal shows.** The
`languages` package's `CodeUnit` and the `open-code-review` package's `ReviewLanguage` repeated
them with tokei's names and directories. Their facts now sit on the core's kinds as namespaced
fields, as tokei's language counts already did. This supersedes, in
[D01M9CRSW2S96VQCG91H9CDSGZN](D01M9CRSW2S96VQCG91H9CDSGZN.md), "its `CodeUnit` stays as the
package's directory breakdown", and finishes that decision's follow-up for `ReviewLanguage`.
[D01M92F2SKX621PH8DS7DBGBWTM](D01M92F2SKX621PH8DS7DBGBWTM.md) stands: tokei still counts, and its
connector still emits `code-unit` records.

**Problem.** The language UX audit ([language-ux-2026-12-10.md](../audits/language-ux-2026-12-10.md),
rounds 4–9) found that a portal running both packages shows its code twice:

| Shown twice | Where it comes from |
|---|---|
| Two project kinds: Unit (102 in Seikika for Seikika) and Code unit (78) | the core's `Unit` and the `languages` package's `CodeUnit` |
| Two language kinds: Language and Reviewed language (33, with tokei's names such as "BASH") | the core's `Language` and the `open-code-review` package's `ReviewLanguage` |
| Two counts that disagree: "Go file 286" beside the Go page's 493 files | tokei's files and Linguist's files |

The Rust page was about 13,000px long, with the same crates in several relation tables, one of
them headed "Languages". OpenFGA, which runs only the core kinds, has none of this: its Go page is
2,581px. Three blind auditors rated it severity 2, and one of them severity 3.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Where do a directory's line counts go? | On the core's `Unit`, as `tokei.code`, `tokei.comments`, `tokei.blanks` and `tokei.lines`, through the `languages` package's kind extension. A tokei unit group names the ecosystem of the units it counts, such as `cargo`, `npm` or a portal ecosystem, and `repository` for `.`. The record `code-unit:<group>/<path>` then lands on `unit:<group>/<path>`. A tokei unit with no such Unit reaches no entity, because an extension cannot create one |
| What leaves the `languages` package? | `CodeUnit`. tokei's file count and primary language are not copied onto `Unit`: Linguist's file count and primary language are already there, and two answers to the same question disagree |
| What happens to a portal that used `CodeUnit`? | The connector still offers `code-unit` records. A portal that wants the old kind declares it over them in its own manifest. A package cannot include a kind only when a parameter is set, so there is no deprecated copy in the package. Seikika for Seikika drops its own `Language` and `CodeUnit` extensions (`usedBy*`, `measures*`): the core's `languages.units.attach` already relates each Unit to the crate, package or plugin it is |
| Where do Open Code Review's language facts go? | On the core's `Language`, under `ocr`: tokei's `files`, `code` and `literate` for the language, and the reviewed-file roll-ups (`reportedFiles`, `reviewedFiles`, `unreviewable`, `skippedTests`, `reviewedGenerated`, `generic`, `replaced`, `withoutProjectRule`). `ReviewFile` relates to `Language` through `ocrLanguage`, using the Linguist slug that the tokei connector now puts on each `source-file` record |
| What does the scorecard rate? | `${name}-languages` rates `Language` where `ocr.code` reaches `minCode`. `skipLanguages` names Linguist slugs, such as `shell` where it named tokei's `sh` |
| What is lost? | A language tokei counts that Linguist finds in no file, such as code embedded in Markdown, is no longer scored for review. It had no `Language` page before either |

## Decision Drivers

**Reasons.**

- The core decides identity (D01M9CRSW2S96VQCG91H9CDSGZN), so each language and each unit has one
  entity, and every view counts files the same way.
- Tools add facts and never entities ([D01M8W1HS7H5R80QYAAWY2MXASE](D01M8W1HS7H5R80QYAAWY2MXASE.md)),
  so a package cannot invent a second answer to "what is this project?".
- The tools still work when taken out ([D01M7ZRAJT47W11X5X3FEJ6QTX8](D01M7ZRAJT47W11X5X3FEJ6QTX8.md)):
  the tokei connector's records and options do not change, apart from one added field.

## Pros and Cons of the Options

**Rejected.**

| Option | Why not |
|---|---|
| Relabel the duplicate relation headings | A kind extension cannot label relations, and the core cannot name a package's relation |
| Keep both kinds and hide one by default | The counts still disagree, and two kinds still answer the same question |
| Have tokei read the core's units | The connector would need the manifest's `languages` section and the resolver; naming the ecosystem in the group is enough |
| A deprecated `CodeUnit` behind a parameter | Packages have no conditional kinds; declaring the kind over the connector's records is the migration |

## Confirmation

**Guarded by** `.seikika/guards/languages.yaml` (`tokei-counts-land-on-units`, `ocr-rates-the-core-language`).
