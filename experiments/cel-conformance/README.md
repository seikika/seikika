# CEL conformance: cel-spec's cases, cel-go and published releases

These programs support [the CEL contract](../../docs/design/cel-contract.md). They are run by hand when
the CEL engine or cel-spec is updated. What they produced is under test in `crates/seikika-expr`.

The first two are in Go because cel-spec publishes its test messages, and the reference implementation, as Go
modules (both Apache-2.0). Neither is a dependency of Seikika.

## `cases`: convert the cases of cel-spec

```bash
git clone --depth 1 --branch v0.26.0 https://github.com/google/cel-spec /tmp/cel-spec
cd cases && go run . /tmp/cel-spec/tests/simple/testdata > ../../../crates/seikika-expr/tests/cel-spec/cases.ndjson
```

On 2026-12-31 this wrote the file in the repository, byte for byte. Later versions of cel-spec keep the
cases in [cel-expr/cel-conformance](https://github.com/cel-expr/cel-conformance).

## `cel-go`: ask Google's implementation the same questions

It reads lines of `{"expr", "vars", "ok" or "err"}`, runs each expression with cel-go 0.33.5 and its
strings extension, and prints the lines where the two differ.

```bash
cases=../../../crates/seikika-expr/tests/contract.ndjson
cd cel-go && jq -c -n --slurpfile vars <(head -1 $cases) \
  'inputs | select(.expr) | {expr, vars: $vars[0], ok: .answer, err: ."no answer"}' $cases | go run .
```

| Result on the 135 promised cases, 2026-12-31 | Cases |
|---|---|
| Same answer, apart from the order of a map's keys, which cel-go varies | 86 |
| Both fail | 42 |
| Differs | 7 |

The seven are explained in the
[research log](../../docs/research-log/2026-12-31-cel-conformance-and-observable-behavior.md).

## `release`: ask a published release the same questions

It takes `seikika-expr` from crates.io, at the version in its `Cargo.toml`.

```bash
cd release && cargo run --locked -- ../../../crates/seikika-expr/tests/contract.ndjson
```

On 2026-12-31, 0.21.0 gave the same answer to 133 of the 135 promised cases. The other two depend on the order
of a map's keys, which was random. 0.20.0 gave 118: it does not have the string functions that the 15 cases
marked `"since": "0.21.0"` use.
