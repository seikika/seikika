# The CEL contract: what an expression in a portal can rely on

*Status: §1 to §6 describe what the code does and are checked by the tests named in §6
([D01MB4Z3PDXJHTX1J49B7BX412C](../decisions/D01MB4Z3PDXJHTX1J49B7BX412C.md)). §7 holds proposals that
would change existing portals. They wait for the owner. This document is about the box: CEL is an
existing tool, and Seikika decides which part of it a portal gets. Reference for operators:
[Expressions](https://seikika.com/next/reference/expressions/).*

## 1. Conclusion

**A portal's expressions are the Common Expression Language of
[cel-spec v0.26.0](https://github.com/google/cel-spec/tree/v0.26.0), with JSON values, 37 named functions
and one meaning for "no answer".** Everything here can be observed through a score, a field or an
API answer. With enough users, each observable behavior is relied on by somebody (Hyrum's Law), so
each is either promised, hidden or named as unreliable.

| Behavior | Status | Checked by |
|---|---|---|
| Syntax, operators, macros and standard functions as cel-spec defines them | Promised | `conformance.rs` and its ledger |
| Which functions exist (§3) | Promised. Functions may be added | `every_listed_function_exists` |
| Which variables each place has (§2) | Promised. Variables may be added | `Site::variables` and its tests |
| Missing data, `null` and failures (§4) | Promised | `contract.ndjson`, `unknown_rules.rs` |
| `map` and `filter` over a map visit its keys in order (§5) | Promised | `ordered.rs`, `unknown_rules.rs` |
| Which mistakes `seikika validate` warns about (`cel.type`, `cel.null-compare`) | Not promised. More can be added | — |
| The text of an error or a warning | Not promised. The code, such as `rule.error`, is | — |
| Optional values (`optional.of`, `a.?b`), protobuf messages, containers | Not offered. Refused | The ledger's `refused` and `outside` lines |
| How long an expression in a manifest may run | Not promised. There is no limit | — |
| The limits of a caller's filter (`question.rs`) | Promised as a floor: they may be raised | `question.rs` tests |

## 2. Where expressions run

| Place | Variables | Needs | Without an answer |
|---|---|---|---|
| `kinds[].map[]`: `id`, `set`, `relations` | `record`, `observedAt`, `connector`, `policy` | Text, a map, lists | The whole record is left out: `map.error` |
| `fields.*.computed` | `entity`, `inbound`, `policy`, and `paths` with `traverse` | Any JSON value | The field is unset: `computed.error` |
| `scorecards[].appliesTo` | `entity`, `policy`, `cards`, `executionGaps` | Boolean | Every rule is unknown, and the level is `none` |
| `rules[].check` | The same | Boolean, or `null` for "cannot tell" | The rule is unknown (§4) |
| `rules[].evidence` | The same | Any JSON value | The evidence is `{"error": …}` |
| `rules[].measure`, `value` | The same | Number | Left out |
| `authz.tuples[].emit` | `entity`, `policy` | List | No tuple from it: `tuples.error` |
| `actions[].preconditions`, `approval` | `entity`, `inputs`, `policy` | Boolean; approvers | The action is blocked |
| `actions[].expect.postcondition` | The same and `outputs` | Boolean | The run is not verified |
| `actions[].context.*.where` | `candidate`, `entity`, `inputs`, `policy` | Boolean | The candidate is left out |
| `actions[].inputs.**.enumFrom` | `entity`, `policy` | List of text, which is sorted | No choices: `options.error` |
| `display.page`: text, `when`, `rows` | `entity`, `view`, and `row` in a table | — | The block shows the problem |
| `panels[]`, `workloads.select`, `documents[]` | See `Site::variables` | — | Nothing is shown |
| `filter` of a list read, `where` of a query | `entity`, `policy`, `scores` | Boolean | The entity is not listed |

A computed field does not see other computed fields. `entity` holds only the fields that are set.
A `null` in a record leaves its field unset, while a computed `null` is a value: `has()` is true and
the field equals `null`.

## 3. Functions and values

The functions are the standard library's and the strings extension's, listed in
`seikika_expr::analysis::FUNCTIONS`. Before, `validate` accepted whatever the `cel` crate knew, so an
update of the crate could widen the language without a decision. A caller's filter has the standard
library only ([D01MATS2MY6RMZR32PYWJZN1V5K](../decisions/D01MATS2MY6RMZR32PYWJZN1V5K.md)).

Values come from JSON, and three consequences surprise people:

- **A number is an `int` when it is written without a fraction, and otherwise a `double`.** `80` and
  `80.0` are equal and compare as numbers, which cel-spec requires. Arithmetic does not mix them:
  `entity.share * 100` works when the share is `1` and fails when it is `0.5`. Write
  `double(entity.share) * 100.0`.
- **Two values of different types are unequal, not an error.** `entity.count == '3'` is false for
  every entity.
- **Timestamps, durations and bytes exist only inside an expression.** Turn them into text or a
  number before the expression ends.

## 4. No answer: missing, or broken

An expression that reads a field, a key or an element that is not there has no answer. `||`, `&&`,
`all`, `exists` and `? :` still answer when the part that is there decides. A check without an answer
is **unknown**.

| What happened | Outcome | Who is told |
|---|---|---|
| Data is missing, the check answers `null`, or it calculates with `null` | Unknown | Nobody. This is ordinary |
| Anything else: types that do not fit, an answer that is no boolean, a division by zero, text that is no date | Unknown | The operator, once for each rule: `rule.error`, with an entity to try it on |

An unknown rule does not hold a level back, unless every rule of that level is unknown. So a typo in
a check used to look like missing data, and the level was still granted. `rule.error` appears in
`seikika test`, `seikika report` and the portal's operations page, next to `map.error` and
`computed.error`. `cel.type` finds the most common of these mistakes before any data arrives.

`cond ? check : null` is how a rule says that it cannot tell, also inside `a || (cond ? b : null)`. Our own packages use it, and it is
promised. The type checker of cel-go refuses it, which is one reason why we do not adopt a strict
checker.

## 5. Order

cel-spec leaves the order of a map's keys open, and the `cel` crate chose another one for each
evaluation. `entity.labels.map(k, k)` therefore gave a field a new value at each derivation: noise in
history, in baselines and in evidence. `map` and `filter` now visit keys in order: booleans, then
numbers, then text by code point. Lists keep their own order.

## 6. How a change is caught

| Check | What it holds |
|---|---|
| `crates/seikika-expr/src/conformance.rs` | All 2,771 cases of cel-spec v0.26.0, run through Seikika. 1,415 agree, and each other one is a line in `ledger.tsv`: 762 need protobuf, a type checker or a container, 574 use something we refuse, 15 return a type, which Seikika gives as its name in text, and 5 call `reverse` on a list, which works on text only |
| `crates/seikika-expr/tests/contract.ndjson` | 135 promised answers on JSON data. 0.21.0 gives 133 of them. The other two depend on the order of a map |
| `crates/seikika-derive/tests/unknown_rules.rs` | What a rule, a level and the operator get when there is no answer |
| `crates/seikika-model/tests/cel_types.rs` | `cel.type` warns where it should, and is silent elsewhere |
| `cel = "=0.16.1"` in `Cargo.toml` | Someone who installs from crates.io gets the engine these checks ran on |

A changed ledger or contract line is a change for customers. It needs a decision record that says
which portals it touches. To update the engine: raise the pin, run the tests, write the new ledger with
`SEIKIKA_WRITE_CEL_LEDGER=1 cargo test -p seikika-expr --lib conformance`, read its diff, and repeat the
comparisons with cel-go and the last release ([experiments/cel-conformance](../../experiments/cel-conformance/README.md)).

## 7. Proposals that change existing portals

Each is cheap now and expensive once others write rules. We looked for what each would change in the 132
portals of this repository that load, with their packages and tests: nothing. No rule there is broken, no
expression gets a `cel.type` warning, also when every `number` counts as a `double`, and no filter uses an
optional value. Portals elsewhere can differ.

| # | Proposal | Who notices | Recommendation |
|---|---|---|---|
| 1 | A rule that is broken (`rule.error`) holds its level back. A rule with missing data still does not | A portal with a broken check that has its level today | Yes. A mistake must not grant a level. Kubernetes admission policies also fail closed by default |
| 2 | `cel.type` becomes an error of `seikika validate` | A portal with a check that can never work | Yes, one release after the warning |
| 3 | A field declared `type: number` is always a `double` in expressions | A rule that adds or multiplies such a field with a whole number, such as `entity.share + 1`. It fails today for `0.5` | Yes. Then an expression works for all values or for none |
| 4 | A caller's filter loses `optional.of` and `optional.none`, which no page mentions | Nobody we know of | Yes |

## 8. Prior art

| System | Mechanism | Lesson |
|---|---|---|
| Kubernetes | Each CEL library has the version that introduced it, and new expressions are checked against the previous release's environment | Write the function list down, and add to it on purpose |
| Kubernetes admission policies | `failurePolicy`, `Fail` by default, says what an error does | An error needs a stated meaning, and the safe one is the default |
| cel-spec | A language definition and test cases that Go, C++ and Java also run | Use its cases rather than our own idea of CEL |
| cel-go | A gradual type checker | Too strict for JSON records and for `null` as "cannot tell". `cel.type` reports only what holds for all values of the declared types |

## Sources

- [CEL language definition](https://github.com/google/cel-spec/blob/v0.26.0/doc/langdef.md): numeric
  equality, `has()` on something other than a map, errors under logical operators
- [Kubernetes CEL environments](https://pkg.go.dev/k8s.io/apiserver/pkg/cel/environment) and
  [validating admission policy](https://v1-35.docs.kubernetes.io/docs/reference/access-authn-authz/validating-admission-policy/)
- [cel-rust 0.16.1](https://github.com/cel-rust/cel-rust) and its own conformance list
- What we ran: [research log](../research-log/2026-12-31-cel-conformance-and-observable-behavior.md)
