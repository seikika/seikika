# Which access models Seikika accepts

*Status:* Proposal. The comparison below was run. The stricter reader it proposes is not merged.

Operators write who may see and do what in a `model.fga` file, in the OpenFGA modeling language.
Seikika has its own reader for that text and hands the result to OpenFGA. This page proposes one
promise about it. It concerns a tool that also works without Seikika, so the same file must mean the
same in both.

## Proposed promise

**Every model Seikika accepts is accepted by OpenFGA's own `fga` tool and means the same there.**
Seikika may accept fewer models. Accepting more later breaks nobody.

| Accepted | Refused for now |
|---|---|
| `schema 1.1` | `schema 1.2`, `module` and `extend` |
| `[user]`, `[user:*]`, `[group#member]` | `[user with condition]` |
| `or`, `and`, `but not`, with parentheses where they mix | A type list written over several lines |
| `relation from relation`, comments | |

## What we checked

We gave 77 short models to Seikika's reader and to `fga` 0.8.2.

- Every model both accept has the same meaning in both.
- Seikika refuses three kinds of model that `fga` accepts, all in the table above.
- Seikika accepts some that `fga` refuses. The one that matters is a relation defined twice: Seikika
  keeps the last definition, so a leftover line can widen access without a message. The others are
  misspellings, such as a space in a name or an extra word after a type.
- `seikika validate` does not read the model. A mistake shows when a portal starts or its access tests
  run.
- All 22 models in this repository that Seikika accepts today are still accepted by a stricter reader.

## Fix before 1.0

1. Refuse what `fga` refuses, and keep the 77 models as a test.
2. Read the model in `seikika validate`.

A relation or type that is used and never defined is found by OpenFGA when it loads the model, not by
our reader.

## Sources

- `fga` 0.8.2, `model transform` and `model validate`, run on 2026-12-31
- [Authorization design](../authorization.md)
- [OpenFGA 1.23.1 with Seikika](../research-log/2026-12-29-openfga-1-23-1-with-seikika.md)
