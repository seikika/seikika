# Rust CEL mutation replay

## Success criteria before execution

Use the original [protocol](../README.md) and the real Seikika CLI.
Generate edits from the resolved rule AST independently of the old
receipts. Require deterministic order and IDs, repeatable parseable
mutations, and exactly the original 166 source cases across 82 Gold
definitions for the historical comparison. Match individual assertion
outcomes on the original and repaired portal and replay package edits.
Report any differences. Keep the two collector invariants excluded.
An execution error or missing assertion never counts as detection.

As a separate probe, take the first nested integer boundary per
definition in sorted rule order that was outside the original edge
panel. Run on the repaired portal. Report raw survival and errors.
No assumption that these additional mutations are non-equivalent or
represent production failures. No scoring threshold changes.

## Why reuse cel-rust

I searched crates.io for `cel-mutation`, `cel-mutator`, and CEL mutation,
and GitHub for those names and combinations of "Common Expression
Language" and "mutation testing". I found no dedicated, reusable CEL
mutation-testing library in those results. This is a bounded search.
Tools that apply CEL-based updates to incoming objects solve a different
problem. The repository's [mutation testing pilot](../../../docs/design/mutation-testing.md)
uses source-language tools. Those cannot identify CEL predicates embedded
as YAML data.

[cel-go](https://github.com/cel-expr/cel-go) provides
[AST navigation](https://github.com/cel-expr/cel-go/blob/main/common/ast/navigable.go),
[optimizer infrastructure](https://github.com/cel-expr/cel-go/blob/main/cel/optimizer.go)
and an [unparser](https://github.com/cel-expr/cel-go/blob/main/parser/unparser.go).
Using it here would introduce a second parse and macro expansion path.
The existing [cel 0.16.1 Program API](https://docs.rs/cel/0.16.1/cel/struct.Program.html)
already exposes the parsed expression and source information. We reused
that Rust parser and Seikika's child traversal. No new production dependency.

The AST represents operators as calls. Source offsets identify inclusive
token ranges in bytes, not complete subtree spans. The generator checks
operator spelling before replacement, splits root logical expressions at
the AST operator, and recompiles every result. It traverses expanded
comprehensions but edits only matching source tokens. It does not perform
type inference, general CEL rendering, or equivalence proofs. Inversion
assumes a Boolean predicate. Deletion is limited to a top-level AND or OR.
Numeric edits require nonnegative signed integer literals on the right.
IDs consist of the operation and ordered child path scoped to the
scorecard and rule. Compare IDs within one source and parser revision.

## Use the library

The public API lives in [seikika-expr](../../../crates/seikika-expr/src/mutation.rs).
The benchmark uses its own Cargo workspace to keep replay tools out of
production builds.

```rust
let edits = seikika_expr::mutation::generate("entity.lines <= 500 && entity.checked")?;
for edit in edits {
    println!("{} {}", edit.id, edit.source);
}
```

## Reproduce

Use Linux with Git, tar, cp, GNU timeout, the repository Rust toolchain
and the Seikika 0.19.0 CLI and connectors from the measured revision.
The base commit below must be locally available. Run at the repository root.
The benchmark and its grading path require no Python.

```sh
export PATH="$PWD/target/debug:$PATH"
export SEIKIKA_CONNECTORS_DIR="$PWD/target/debug"
manifest=experiments/scorecard-mutations/ast/Cargo.toml
cargo test --locked -p seikika-expr
cargo test --locked --manifest-path "$manifest"
cargo run --locked --manifest-path "$manifest"
cargo run --locked --manifest-path "$manifest" -- check
cargo run --locked --manifest-path "$manifest" -- witness
```

The unqualified run overwrites the AST receipts here. To regenerate
only a particular panel, pass `after`, `before`, `packages` or `supplement`. Use
`plan` to generate only the mutation list. The harness archives
e13104f46f2c00ed4e223058ad7bb45b24be0573 and
reconstructs the second arm by adding the outcomes and mixed suites with their
mixed fixtures. It resolves checks with
`seikika describe portal`, pairs each rule with its owning YAML node
and requires identical plans across both revisions. Every edit runs
`seikika test --format json` on a separate scratch copy. Three workers
run concurrently with a 90-second limit per CLI invocation. Timeouts,
incomplete runs and invalid manifests stop the benchmark. Roster checks
and clean runs bracket each suite. The original JSON observations serve
as comparison data only. The harness never reads the previous code.

The historical cohort requires identical edit keys, original expressions
and replacements. The six additional direct edits were identified after
plan comparison and stay separate. The nested sample chooses one path
per eligible card in lexical case ID order. Both new groups use
the repaired root portal. The supplemental replay below checks available packages.
The shared SARIF edit counts once and requires hits on both consumers.

`check` recomputes the plan and grades saved failures using literal global
score calls in each assertion's AST. Indices refer to the corresponding
[original](../before.json), [repaired](../after.json) or
[package](../packages.json) roster. A Boolean false on the affected
card counts. Evaluation errors alone are recorded as invalid. A
multi-card assertion can refer to the card without isolating which
subexpression changed. Package-specific names may differ, so package
failure indices are compared even for unrelated failures.

`witness` runs a separate diagnostic on the two page-intent deletions.
It adds two mixed records in a disposable checkout. The
[page parser](../../../npm/report-ui/scripts/page-discovery.mjs)
splits the alternative from its explanation, and the
[inventory](../../../npm/report-ui/scripts/page-inventory.mjs)
checks the route independently. Both cases are representable.

We also challenge two runner-pinned deletions with a CI version but no
local minimum and the reverse, and an off-by-one skill edit with a
20-character description. Each diagnostic must fail its intended
assertion. None of these scratch additions affect the measured suites.

The separate `supplement` panel replays the 26 new edits owned by
packages in their own test portals. It was added after the initial plan
to check whether a root survival also survives the package. Keep
failures on differently named cards separate from direct detection.
These suites use their own names, scopes and parameters. The same
source edit can have different implications in a different portal.

See [results](RESULTS.md) for the decision and limitations.

## Run mutation testing on a portal

```sh
seikika test .seikika --mutations
seikika test .seikika --mutations --format json
```

A failed baseline still exits 1 and skips replay (`mutations: null`).
After a clean baseline the report is advisory. Each resolved scorecard
rule is edited independently in memory. The CLI reuses the production
scorer with each fixture set's entities and runs the assertions containing
a literal `score('card', ...)` for that card. Other scores, campaigns and
diagnostics stay at baseline. Dynamic names, downstream effects and actions
earn no credit. A matching included package also runs on its own fixtures.
See [package replay and the historical panel](PACKAGES.md).

JSON adds a `mutations` array with scorecard, rule, edit ID, original and
replacement text, status and first witness. The nested `portal` and optional `package` results
attribute detection separately. The latter names the package and the
scorecard used in its tests. An optional `example` identifies a fixture
whose outcome changed without a detection. A false assertion (`killed`)
takes precedence over an evaluation failure (`error`), followed by
`survived` when every direct assertion stayed green. `untested` means no
assertion names the card. Inspect survivors for equivalent edits before
adding fixtures. See the [portal adjudication](ADJUDICATION.md).
