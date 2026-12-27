# seikika-connector

[Implement a Python connector reader](https://seikika.com/reference/sdks/).

Use this Python SDK to bring records from a source into a Seikika portal. It speaks the box's v1 stdio protocol, runs on Python 3.10 or later, and has no runtime dependencies.

## Build your first connector

Once the registry release is available, install it in your connector's virtual environment. To try the candidate from a checkout, replace the package name with the path to `extensions/connectors/python` or a built wheel.

```sh
python -m pip install seikika-connector
```

Generate a reader and matching portal manifest in a new directory. Run it with the same Python environment you used to install the SDK.

```sh
python -m seikika_connector init my-connector
cd my-connector
seikika connector test --name example --portal . -- python connector.py
seikika connector drive --kinds example-item --config '{"seed":"alpha"}' -- python connector.py
```

The starter creates `connector.py` and `seikika.yaml`. It requires an existing parent directory and exits with an error if the destination exists. Edit `connector.py` to replace the dictionary with your source. The scan and lookup use the same stable external IDs.

```python
from seikika_connector import RecordKind, read_config, serve

seed = read_config().get("seed", "alpha")
items = {f"example:{seed}": {"id": seed, "title": f"Example {seed}"}}
serve("example", "1.0.0", {"example-item": RecordKind(items.items, items.get)})
```

The emitted record has `externalId` equal to `example:alpha` and a title of `Example alpha`. Use the [first connector walkthrough](https://seikika.com/authors/connector-quickstart/) for the matching portal manifest, conformance check and first mapped entity. The [Grafana reader](https://github.com/seikika/seikika/blob/main/extensions/connectors/python/grafana_dashboards.py) replaces the dictionary with an HTTP API.

## API reference

The installed package carries inline type hints and a PEP 561 marker. Editors and type checkers can resolve all public names from `seikika_connector`.

| API | Behavior |
| --- | --- |
| `read_config() -> dict[str, Any]` | Parses the JSON object in `SEIKIKA_CONNECTOR_CONFIG`. Returns a fresh empty dictionary when unset. Malformed or non-object config raises `ConnectorError` with code `configuration` and a diagnostic safe to show. Validate the source-specific keys before registration. |
| `RecordKind(scan, lookup=None)` | `scan()` yields `(external_id, data)` tuples. An external ID has a lowercase alphanumeric or hyphenated prefix, a colon and a nonempty suffix. Data is a JSON object with string keys and finite numbers. Supply large numeric identifiers as strings to preserve precision across consumers. |
| `lookup(external_id)` | Optional callback on a `RecordKind`. Return a data dictionary for a hit and `None` for a confirmed miss. Raise on access denial or service failure. Omitting this callback advertises a scan-only kind. |
| `DELETED` | Yield or return it instead of a data dictionary when the source itself reports that it deleted the item, such as a tombstone in a change feed. The portal then removes the record at once. `None` leaves the record until the next full scan. |
| `serve(name, version, kinds, *, before_resync=None) -> None` | Registers the connector, advertises each kind's callbacks, then handles commands serially until EOF. Pass your connector's version. Lowercase letters, digits and hyphens are valid in kind names. |
| `before_resync()` | Optional callback invoked once per valid, nonempty resync before any record. Use it to load a consistent snapshot for all requested kinds. Raising aborts the command without completion markers for individual kinds. Targeted refreshes still use lookup. |
| `ConnectorError(code, message, *, retry_after=None)` | A public failure from a callback. For a temporary upstream outage, set `retry_after` to an integer from 0 to 86400 seconds. After the host advertises `retry`, the SDK includes the retry request in the failed completion. The host owns the attempt limit and deadline. |

## Run a source reliably

- **Scan every page.** A normal end of iteration declares the kind complete. If a page fails after earlier records were emitted, raise an exception. Seikika receives a failed completion and the SDK leaves that kind's snapshot open. Repeated reads of an unchanged source should return the same IDs and data.
- **Bound upstream I/O.** Give each request a timeout. The SDK checks the host's deadline between callback calls and emissions. A synchronous callback can block until its own timeout, including after the host sends cancel. The SDK implements serial pull reads over stdio.
- **Handle failures at their source.** For example, raise `ConnectorError("upstream", "Inventory temporarily unavailable", retry_after=5)` on an HTTP 503. Other exceptions produce a generic `source` error. Keep credentials, upstream URLs with tokens and raw response bodies out of public messages and logs.
- **Deploy the same interpreter you tested.** A supervised executable named `seikika-connector-example` can launch your script with an absolute virtual-environment Python path. The host sends JSON config through the environment. Reserve stdout for the SDK's UTF-8 protocol frames. Send operational logs to stderr. A frame may contain up to 8 MiB before its final newline.
- **Check your manifest.** Use `seikika connector test --name example --portal path/to/portal -- python connector.py` for registration, scan, targeted lookup and repeated reads. If the drive works but the mapped entity is absent, compare the manifest's declared kinds and field names with the emitted record.

For a source-copy installation, keep `seikika_connector.py` and its MIT license alongside the connector. See the [wire reference](https://seikika.com/reference/connector-protocol/) for message fields, failure codes and transport limits.
