"""Keep one trusted adapter loaded across v1 resyncs. Use the checkout's Python SDK."""

import runpy
import time
from pathlib import Path

from collect import decode, plan, replay
from seikika_connector import RecordKind, read_config, serve


def main():
    config = read_config()
    module = runpy.run_path(config["adapter"])
    settings = decode(Path(config["plan"]).read_bytes())
    plan(module, settings)
    source = Path(config["snapshot"])
    batches = {kind: [] for kind in config["records"]}

    def prepare():
        for rows in batches.values():
            rows.clear()
        snapshot = decode(source.read_bytes())
        for row in replay(module, settings, snapshot, time.time()):
            batches[row["kind"]].append((row["externalId"], row["data"]))

    serve(
        "cloud-" + module["PROVIDER"],
        "0.1.0",
        {kind: RecordKind(lambda rows=rows: rows) for kind, rows in batches.items()},
        before_resync=prepare,
    )


if __name__ == "__main__":
    main()
