# The conformance cases of cel-spec

`cases.ndjson` holds the 2,771 cases of `tests/simple/testdata` in
[cel-spec v0.26.0](https://github.com/google/cel-spec/tree/v0.26.0/tests/simple/testdata) (commit
`21ec6f4e52e8d694687ff9ed7408d3eccbb955d7`), one JSON object on each line. We converted them from
protobuf text with [experiments/cel-conformance](../../../../experiments/cel-conformance/README.md) and
changed nothing else. They are copyright of the cel-spec authors, under the
[Apache License 2.0](LICENSE).

`ledger.tsv` holds each case for which Seikika does not give the answer of the specification:

| Status | Meaning |
|---|---|
| `differs` | Seikika gives another answer, which is on the line |
| `refused` | The case uses a function or syntax that Seikika does not offer |
| `outside` | The case needs protobuf, a container, a type checker or a value that JSON cannot hold |

The first line counts them. `src/conformance.rs` compares every answer with this file. After a
deliberate change, write it again and review the difference:

```bash
SEIKIKA_WRITE_CEL_LEDGER=1 cargo test -p seikika-expr --lib conformance
```
