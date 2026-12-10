---
"seikika": minor
"languages": minor
"open-code-review": minor
---

The languages and open-code-review packages add their facts to the core's `Unit` and `Language` instead of declaring kinds of their own, so a portal shows each project and each language once (D01M9G7X9HH856F7EC2M41ZZ1SE).

- **languages.** `CodeUnit` is gone. Each `units` group names the ecosystem of the core's units it counts (`cargo`, `npm`, `python`, `go`, `standard-package`, `agent-plugin`, or `repository` for `.`), and tokei's `code`, `comments`, `blanks` and `lines` land on `unit:<group>/<path>` under `tokei`. A unit's file count and primary language are the core's, from Linguist. Rename your groups and read `entity.tokei.code` on the Unit. The tokei connector still emits `code-unit` records, so a portal can declare the old kind over them.
- **open-code-review.** `ReviewLanguage` ("Reviewed language") is gone. `<name>-languages` rates the core's `Language`, with OCR's coverage under `ocr` (`entity.ocr.reviewedFiles` and the rest). The portal needs a `languages` section, even `languages: {}`, and `skipLanguages` takes Linguist slugs, such as `shell` where it took tokei's `sh`. A language tokei counts that Linguist finds in no file is no longer rated.
- **tokei connector.** `source-file` records carry the `slug` of the Linguist language their counts belong to.
