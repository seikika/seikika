# Compare a Seikika dataset with SQL

A Python job can supply two service records to a Seikika report. SQLite reads
the same lines and reaches the same verdicts. In the other direction, the
[Python reader](v1.py) checks a CLI export with a native team assignment.
See the [interchange design](../../docs/design/portable-datasets.md) for
the trust boundary.

To run the query near the database and share the result with multiple
readers, try the [SQLite worker example](../input-workers/README.md).

## Run the example

Use Python 3.11 or later with SQLite JSON functions. From the checkout root,
run the Python and SQL check on its own.

```sh
python3 -B examples/portable-datasets/demo.py Interchange.test_python_sql
```

Expect one passing test. The [query](demo.py) applies the same tier rule as
the payments portal. The API passes at tier 1 and the worker fails at tier 2.

For all six tests, put a trusted source build whose `seikika report --help`
lists `--dataset` and `--export-dataset` on your PATH. Run the suite from
the checkout root.

```sh
python3 -B examples/portable-datasets/demo.py
```

The tests write to temporary directories. They need no running server,
database or connector processes. Expect six passing tests.

| Case | What the test checks |
| --- | --- |
| Original bytes | The CLI rejects a stale sample at one hour. A longer limit for this historical fixture lets the CLI verify the original bytes against a fixed digest. |
| Original snapshot | Python and the CLI read a fixed snapshot without local fixtures. Its native value carries revision 3. |
| Future metadata | Both readers accept an unknown optional extension. Requiring it stops both readers. |
| Changed part | Changing one byte after pinning stops both readers. |
| CLI export | Python checks the full manifest, the inventory, native revision 3 and the empty review and publication parts. Both readers also accept a copy with optional metadata. |

## Use trusted inputs

The rehearsal controls both ends of the handoff. Its Python reader handles
only this small, synthetic portal. It checks private, static files up to
64 KiB each. The CLI applies the age policy.

Keep real exports outside published directories. Verify the issuing job,
the inventory and the original measurement times independently. Supply
the authorized manifest digest and state from a protected channel. Never
derive an expected pin from a download. Keep the historical samples' long
age allowance confined to its test.
