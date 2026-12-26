# Fixture sensitivity

On Next, [Check whether fixtures reject a rule change](https://seikika.com/next/packages/fixture-sensitivity/).
After release, [Check whether fixtures reject a rule change](https://seikika.com/packages/fixture-sensitivity/) on Stable.

Package authors can check whether their fixtures reject a changed decision.
A level assertion can keep passing after a rule changes. The owner of the
fixture suite should inspect each missed edit before adding a test.

## Verify a portal

Use the CLI, Runner connector and mutation example from the same Seikika
source checkout. The supplied adapter needs Python 3, a system that supports
symbolic links and the compiled Rust example on PATH. From the checkout root
with Seikika on PATH, run the following commands.

```sh
cargo build --locked --release -p seikika-cli --example adoption_mutations
export PATH="$PWD/target/release/examples:$PATH"
python3 packages/fixture-sensitivity/test_records.py
seikika test packages/fixture-sensitivity/tests
python3 packages/fixture-sensitivity/records.py --check packages/file-size/tests
```

The last command loads a trusted portal directory and expects all three edits
to reach Gold. Replace the last path with `.seikika` to check Seikika itself.
The adapter runs the replay outside the connector timeout and scores the
results in a temporary consumer. An empty replay, duplicate IDs, incomplete
scoring or any edit below Gold fails this optional gate. A failing clean suite
stops the replay. Large portals can take several minutes.

## Include the standard

From the checkout root, generate fresh records before reporting. Stop on
failure. Store these results locally because they can contain fixture text.

```sh
python3 packages/fixture-sensitivity/records.py .seikika > mutations.ndjson
```

In a sibling audit portal under the same checkout, include the package once.

```yaml
include:
  - package: ../packages/fixture-sensitivity
    with:
      evidenceCommand: [cat, mutations.ndjson]
      owner: group:maintainers
```

For a separate repository, use `seikika vendor` with the package directory
and point the include at the vendored path. Set `evidenceCommand` to a trusted
argument array. The command runs from the checkout root. For small portals,
run the adapter directly as in the [example](../../examples/fixture-sensitivity/README.md).
The `owner` defaults to `group:maintainers`. Set `advisory: false` to ratchet
against a reviewed baseline and require Gold for new edits. A cached file
cannot prove freshness or detect omitted edits. Use the live check for that
revision and review rule removals separately.

## Read the evidence

The supplied producer replaces each check with true and false and changes
inclusivity on simple numeric comparisons. It preserves the original portal.
Each record has kind `mutation` and ID `mutation:card/rule/operator`. See the
[fixture records](tests/fixtures/mutations.ndjson) for the four string fields.

| Level | Required evidence | Next action |
| --- | --- | --- |
| None | No pass to fail or fail to pass change | Try the opposite input or exact cutoff. Inspect equivalent edits. |
| Bronze | A subject changed decision | Assert that subject's rule status. |
| Silver | A suite with a change reported a failure | Guard absent keys so a failed expectation returns false. |
| Gold | A suite with a change returned an explicit false assertion | Review the assertion against the intended policy. |

A witness identifies a set and subject. The error or rejection names a set,
test file and assertion. Another subject in that same set can trigger the
failure. The check cannot establish that the original decision was correct.
See the [mutation protocol](../../experiments/adoption-validity/README.md)
and [package design](../../docs/design/packages.md).
