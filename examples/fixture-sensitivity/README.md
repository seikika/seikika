# Fixture sensitivity

Package authors can review one advisory score per rule edit. From the checkout root,
with Seikika and its connectors on PATH, run the example against file-size.

```sh
cargo build --locked -p seikika-cli --example adoption_mutations
python3 examples/fixture-sensitivity/test_records.py
seikika test examples/fixture-sensitivity
PATH="$PWD/target/debug/examples:$PATH" seikika report examples/fixture-sensitivity
```

Change the last command argument in the runner job to another trusted portal
directory with passing fixtures. The adapter uses a temporary directory and a
symbolic link. The runner resolves the portal, checks each clean suite and
recomputes scores in memory. Check for runner failures and skipped connectors
before interpreting results. Large portals may exceed the connector time limit.

Each edit replaces a check with a constant or reverses inclusivity on a simple
numeric cutoff. Bronze means a subject flipped between pass and fail. Silver
requires a failing assertion in a suite with a flip, including evaluation errors.
Gold requires an explicit false assertion in such a suite. Inspect the record
for a sample witness and assertion. A different subject in the same suite may
have triggered it. An unwitnessed edit may be equivalent. Review these cases
before adding fixtures or deciding whether to enforce a rule.

See the [benchmark design](../../docs/design/dx-benchmarks.md) and
[mutation protocol](../../experiments/adoption-validity/README.md).
