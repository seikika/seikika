# Fixture sensitivity

This audit portal runs the [fixture-sensitivity package](../../packages/fixture-sensitivity/README.md)
against the file-size test portal. From a Seikika checkout with Python 3, the
CLI and its Runner connector on PATH, run the example on a system with symbolic links.

```sh
cargo build --locked -p seikika-cli --example adoption_mutations
export PATH="$PWD/target/debug/examples:$PATH"
seikika test packages/fixture-sensitivity/tests
seikika test examples/fixture-sensitivity
seikika report examples/fixture-sensitivity -o json
```

Expect Gold for both constants and the numeric edge. Change the last argument
of the evidence command in `seikika.yaml` to test another small trusted portal.
For larger suites, use the package's offline check to avoid runner timeouts.

## Seikika's own portal

Success means retaining every original witness, rejecting every witnessed edit
in its own suite and explaining any unseen edit without weakening the rules.
Run the [same mutation operators](../../experiments/adoption-validity/README.md)
against the portal from the checkout root.

```sh
cargo build --locked --release -p seikika-cli --example adoption_mutations
export PATH="$PWD/target/release/examples:$PATH"
python3 packages/fixture-sensitivity/records.py --check .seikika
```

The [benchmark design](../../docs/design/dx-benchmarks.md) separates the
observed results from broader claims about test quality.

### What the extra tests caught

At `7d1883b2`, 333 assertions passed. The same checks with 174 additional
assertions reject all 834 edits in the current replay. Every original
subject that changed decision still changed in its original fixture set.

| Result per edit | Original | With direct assertions and boundary inputs |
| --- | ---: | ---: |
| No changed decision | 21 | 0 |
| Changed decision without a test failure | 151 | 0 |
| Only evaluation errors in witnessing suites | 65 | 0 |
| Explicit rejection in a witnessing suite | 597 | 834 |

The [direct assertions](../../.seikika/tests/decisions.test.yaml) check
individual decisions even when a level stays unchanged. In the original
[suite](../../.seikika/tests/standards.test.yaml), 46 assertions now check rule
status before reading failure details. Each original comparison remains in place. The new
[boundary suite](../../.seikika/tests/boundaries.test.yaml) covers ten exact
cutoffs and eleven previously missing positive cases. A separate inventory
lets a healthy portal use the same name as one with known gaps.

To reproduce the comparison, run the same `adoption_mutations` executable
from each checkout root. Compare its JSON lines by scorecard, rule, operator
and replacement check. For each key, compare the changed subjects per set
and look for a false assertion in a set with a changed subject. The result
covers constant substitutions and simple numeric cutoffs. It leaves other
edits and the correctness of the intended policy open.
