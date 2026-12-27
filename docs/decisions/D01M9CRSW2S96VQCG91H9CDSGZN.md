---
id: D01M9CRSW2S96VQCG91H9CDSGZN
decided: 2026-12-09T18:00:00Z
---

# The core resolves every file to a Language and its Units, and `languages:` holds the profiles

## Decision Outcome

**Seikika owns one answer to "what is this file, what owns it and what checks it".** Before this,
ten add-ons answered parts of it with five classifiers of their own. The core now classifies a
path with Linguist's rules, finds the projects that own it from their ecosystem manifests, and
reads the operator's per-language profiles, all from policy and in milliseconds. Two reserved kinds
carry the answer so that it can be shown and scored, and tools such as tokei and Open Code Review
add facts to them instead of bringing their own notion of a language. The design is
[file-resolution.md](../design/file-resolution.md). The experiments behind it are in
[experiments/language-resolution](../../experiments/language-resolution/README.md) and the
research log entries for
[E1 to E4](../research-log/2026-12-09-language-resolution-experiments-e1-to-e4.md) and
[E5 and E6](../research-log/2026-12-09-language-resolution-follow-ups-e5-and-e6.md).

| Question | Answer |
|---|---|
| Which kinds? | `Language` (`language:<slug>`) and `Unit` (`unit:<ecosystem>/<path>`) join the reserved list, which becomes fifteen ([reserved-kinds.md](../design/reserved-kinds.md) §2.1). Both are core-fed |
| Who feeds them? | The core connector `seikika-languages`, a runner job of `seikika resolve --records`, added when the manifest has a `languages` section. A portal without one keeps both kinds empty, so the reference portal's outputs don't change |
| What classifies a file? | [`seikika-linguist`](https://github.com/seikika/linguist), our fork of the `linguist` crate, with GitHub Linguist's rules compiled in. Linguist's order: `.gitattributes` `linguist-language`, modeline, filename, shebang, extension, heuristics. The portal's `registry` (its own languages, extensions and paths) comes first at each step, and `prefer` picks by extension; then a popularity tie-break for what stays ambiguous. No Bayesian classifier: what nothing settles is reported as ambiguous |
| What is a slug? | The Linguist name lowercased, `++` as `pp`, `#` as `sharp`, every other run of characters outside `a-z0-9` as `-`: `C++` is `cpp`, `Shell` is `shell`, `Jupyter Notebook` is `jupyter-notebook` |
| What owns a file? | Every unit whose directory contains it. Adapters in the core read `Cargo.toml`, `package.json` (with npm and pnpm workspaces), `pyproject.toml`, `go.mod`, Bazel `BUILD` files, Helm `Chart.yaml` and Terraform modules; `languages.units.manifests` adds the portal's own manifest files; `languages.units.globs` names directories no ecosystem covers; the checkout is always `unit:repository/.`. Units stack: one directory can hold a Cargo crate and a Bazel package |
| What checks it? | The profile of its language, and of every dialect whose paths match it: tools by role and run mode (`file`, `unit`, `repository`), the standards that apply via the language and via the unit, review checklists and an agent skill. `everyFile` tools apply to every file their own `skip` list leaves |
| How do a portal's kinds meet units? | `languages.units.attach` gives each ecosystem a kind and an id template, such as `cargo: {kind: Crate, id: "crate:{name}"}`, so a unit names its subject without collection. A kind may also relate to `Unit` through a kind extension |
| Where does preflight use it? | A `resolution` block first: language, dialects, flags, units, tools and standards, each labelled *via language*, *via dialect* or *via unit*. The unit's subjects and the language then go through the same lookup as collected subjects. The entity lookup stays, because file-specific standards still come from entity rows |
| What do tools become? | tokei's counts become `tokei.*` fields on `Language` through the `languages` package's kind extension; its `CodeUnit` stays as the package's directory breakdown. A language tokei counts that resolution did not find is dropped, as an extension cannot create entities |

## Decision Drivers

**Reasons.**

- Concept 3 of the five explored was the only one that answers all five questions with stable ids
  and no per-portal glue, and stays fast enough for preflight (E1 to E6).
- A compiled-in registry resolves a path cold in 15–30 ms (E5), so no cache is needed.
- Linguist, not tokei, decides identity: it has a type per language, honours `.gitattributes` and
  matches what forges report. tokei keeps counting
  ([D01M92F2SKX621PH8DS7DBGBWTM](D01M92F2SKX621PH8DS7DBGBWTM.md)).
- We use the `linguist` crate rather than our own port, and carry the missing strategies
  (shebang, `.gitattributes`, generated, documentation, popularity, binary) as topic branches in a
  fork that we propose upstream one by one. `seikika-linguist` is published from the fork until
  upstream takes them; the fork's `UPSTREAM.md` says how agents keep it in step.

## Consequences

**Not replaced yet.** The concepts listed what profiles would replace. This decision builds the
anchor and moves tokei onto it. These stay as they are and are follow-ups: Open Code Review's
`ReviewLanguage` (becomes `ocr.*` on `Language`), `.seikika/coverage.json` `fileTypeReviews` (a
language with no profile becomes the new-type gate), `capabilities.json`, the tool catalog's
applicability defaults as default profiles, the workspace connector's Cargo and npm discovery,
the `.seikika/edit-*` recipes and `consumerChecks`.

## Pros and Cons of the Options

**Rejected.**

| Option | Why not |
|---|---|
| A reserved `Language` only | Leaves ownership and checks scattered |
| Profiles without `Unit` | Unit-level standards, such as a crate's, still need glue |
| A resolver contract with plugins, no kinds | Nothing to show on a page or score; plugins conflict over a file |
| Every file an entity | 5,985 entities here, millions in a fleet, and a noisy ratchet |
| Our own port of Linguist | It duplicates a maintained crate. The fork is cheaper and goes away when upstream takes the topics |
| Excluding by Linguist's `vendored` flag | It covers `.github/` and `.vscode/` too (E6) |

## More Information

Extends [D01M92F2SKX621PH8DS7DBGBWTM](D01M92F2SKX621PH8DS7DBGBWTM.md) (tokei) and
[D01M966B03WA8JCCJAVN84VF4HD](D01M966B03WA8JCCJAVN84VF4HD.md) (Open Code Review), and adds two
kinds to [D01M91JBXQ58ZQ5ECCKPE4DJB9W](D01M91JBXQ58ZQ5ECCKPE4DJB9W.md).
