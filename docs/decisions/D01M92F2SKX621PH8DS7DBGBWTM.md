---
id: D01M92F2SKX621PH8DS7DBGBWTM
decided: 2026-12-05T09:30:00Z
---

# Language statistics come from tokei, linked into a connector

## Context and Problem Statement

The design is [language-statistics.md](../design/language-statistics.md). It applies
[the box and the tools](./D01M7ZRAJT47W11X5X3FEJ6QTX8.md): the box carries an existing tool, and
the tool still works when taken out.

**Problem.** Operators asked for a `Language` kind with real line counts: which languages a
codebase is written in, how much of each, and where. No connector reported it. The workspace
connector counts Rust code lines per crate with its own parser, which knows one language and one
layout.

## Decision Outcome

**Decision.**

| Question | Answer |
|---|---|
| Which tool counts? | [tokei](https://github.com/XAMPPRocky/tokei) 15, the library crate without its `cli` feature. It recognises 333 languages, counts code, comments and blanks with a state machine that handles nested comments and comment syntax inside strings, and finds code blocks embedded in other files |
| Library or executable? | Library. `seikika-connector-tokei` (`builtin:tokei`) links it, so a portal needs no `tokei` install and no version check. Its counts match `tokei <root>` with the same options, so an operator can check a number with the tool itself |
| What does it emit? | `language` records, one per language, and `code-unit` records, one per directory matched by the operator's `units` globs. A unit is any directory: a crate, a service, an npm workspace member or the root |
| Who maps them? | The [`languages` package](../../packages/languages/README.md): the `Language` and `CodeUnit` kinds. A portal relates languages to its own kinds with a kind extension over the same records ([D01M8W1HS7H5R80QYAAWY2MXASE](./D01M8W1HS7H5R80QYAAWY2MXASE.md)) |
| What did we accept? | tokei 15 always depends on `term_size` and `table_formatter`, which its CLI uses, and builds its language table with `tera`. That brings two RustSec unmaintained notices (RUSTSEC-2020-0163, RUSTSEC-2026-0559, ignored with reasons in `osv-scanner.toml`) and a second `thiserror` major version, waived on `maintainer-dependency/one-version` until a tokei release puts those crates behind its `cli` feature |

## Pros and Cons of the Options

**Alternatives.** Running the `tokei` executable through the runner connector would need every
portal to install and pin it, and the runner's job records are generic, so each package would
reshape its JSON. scc and cloc are executables only, and cloc needs Perl. Extending the workspace
connector's Rust counter to other languages would rebuild what tokei already maintains.
