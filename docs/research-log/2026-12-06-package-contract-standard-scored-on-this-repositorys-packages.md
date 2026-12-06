---
date: 2026-12-06
---

# Package contract standard scored on this repository's packages


**Result:** all 19 packages in `packages/` reach bronze on the new `package-contract` scorecard
once `pnpm-expo`'s unused `expoAppGlobs` is marked deprecated. Three stay at bronze because
their README tells consumers to name or copy a script the package ships: `infrastructure`
(`collect.py`), `local-code-review` (`review.py`, also in a parameter default) and `shell`
(`check-shell.py`). `task-runner` had the same leak and now reaches gold, as does
`package-contract` itself. Decision D01M95S4SCV0HFGRSW0WHZT89F4; charter
[package-contract-charter.md](../design/package-contract-charter.md).

## What was run

On the branch at the commit that adds the package, from the checkout root, with Python 3.13 and
PyYAML 6:

| Command | Outcome |
| --- | --- |
| `python3 packages/package-contract/inspect-packages.py . --guides npm/site/src/content/docs/packages` | 19 records; the findings above |
| `cargo test -q -p seikika-model` | the new `the_package_token_becomes_the_package_directory` passes with the other 68 |
| `seikika test packages/package-contract/tests` | 11 passed, 0 failed |
| `python3 packages/package-contract/tests/test_inspect_packages.py` | 10 tests OK, including one that the recorded fixture is the adapter's output |
| `seikika report packages/package-contract/tests -o json` (live, not fixtures) | the runner job ran `inspect-packages.py` through `${seikika:package}` from the repository root and produced one entity per fixture package |
| `seikika test packages/task-runner/tests`, `python3 packages/task-runner/tests/test_list_tasks.py` | 19 passed; 18 tests OK, with `root` and `stages` replacing `command` |
| `seikika test .seikika` | 255 passed, 0 failed |
| `seikika assess check .seikika --rubric maintainer-package-contract-review` (skipping the slow runners) | 2 fresh (task-runner, package-contract), 17 missing |
| `pnpm --silent verify:package package-contract`, `… task-runner`, `… pnpm-expo` | every step passed, including the site build and browser check |

## Findings

- **The loader needed one token, not a copy mechanism.** `${seikika:package}` is substituted like
  `${seikika:portal}`, with the package directory as Seikika resolved it. A local include from
  `.seikika` becomes `.seikika/../packages/task-runner`, which resolves from the repository root
  where the runner starts; a git include becomes the cache checkout.
- **Array parameters reach argv as one JSON argument.** A whole-string `${param:x}` keeps its type,
  but inside `--stages=${param:stages}` an array is written as JSON text, so both adapters accept a
  JSON list. Splatting an array into separate arguments would need a loader change; it was not
  needed.
- **`deprecated:` needed no loader change.** `values()` ignores unknown keys in a parameter
  declaration, so the key validates today; the site's parameter table now shows it.
- **Prose in a fragment is substituted too.** A description that mentions `${param:NAME}` failed
  validation as an unknown parameter, and one that mentions `${seikika:package}` would print a
  path. Fragment prose names the tokens in words.
- **`yamark format` on a directory also reflows Markdown**, and rewrote a flow mapping that held an
  apostrophe (`{type: string, description: The manifest's description.}`) into an invalid type.
  Pass YAML files only, and keep descriptions with apostrophes in block style.

- **A local code review of the first candidate found three latent adapter bugs**, now fixed with
  tests: a YAML fence that ran on into a later block, one malformed manifest stopping every record,
  and a shipped file run through the token counted as a program to name. The adapter now reports
  an unreadable package on stderr and exits 0, because the runner connector drops every record of
  a job that exits non-zero. Both fragments run `python3 -B`, so a git package's pinned cache
  never gains bytecode that would break its `seikika.lock` hash.

## Limits

The reviews in `.seikika/assessments/maintainer-package-contract-review/` were written by the
agent that wrote both packages; they need a second reader. The leak check is lexical: it sees a
shipped file's name in an example's `with:`, a parameter default or a "Copy …" sentence, not a
path built some other way.
