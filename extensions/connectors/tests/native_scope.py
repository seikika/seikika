"""Check that the runner honors the refresh kind for legacy and current jobs."""

import json
from pathlib import Path
import sys
import tempfile

from check import AREA, line, messages, raw, success


def refresh(program, config, kind, ids):
    command = {
        "type": "command",
        "command_id": "cmd_scope",
        "command": "refresh",
        "kind": kind,
        "external_ids": ids,
        "priority": "interactive",
        "deadline": "2099-01-01T00:00:00Z",
    }
    register, ack, *results, done = messages(
        success(raw([program], json.dumps(config), line(command)))
    )
    assert register["type"] == "register" and ack["type"] == "ack"
    assert done["type"] == "complete" and done["status"] == "succeeded"
    assert done["counts"] == {"records": 1, "not_found": len(ids) - 1}
    assert all(m["command_id"] == "cmd_scope" for m in [ack, *results, done])
    assert all(m["kind"] == kind for m in results)
    assert {(m["externalId"], m["type"]) for m in results} == {
        (item, "record" if index == 0 else "not_found")
        for index, item in enumerate(ids)
    }


def main():
    bin_dir = Path(
        sys.argv[1] if len(sys.argv) > 1 else AREA.parents[1] / "target/debug"
    ).resolve()
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        (root / "sample.md").write_text("fixture")
        refresh(
            bin_dir / "seikika-connector-runner",
            {"inspect": True, "root": directory, "docs": ["*.md"], "files": ["*.md"]},
            "doc",
            ["doc:sample.md", "file:sample.md", "missing:other"],
        )
        # External ID namespaces can differ from the emitted kind. Both records
        # come from one NDJSON job so the sink must filter each result.
        rows = [
            {"type": "record", "kind": kind, "externalId": "source:" + key, "data": {}}
            for key, kind in [("first", "note"), ("second", "task")]
        ]
        (root / "items.ndjson").write_text(
            "".join(json.dumps(row) + "\n" for row in rows)
        )
        jobs = [
            {
                "name": "items",
                "kinds": ["note", "task"],
                "command": ["cat", "items.ndjson"],
            },
            # The other job shares the IDs' namespace and is unrelated to this refresh.
            {
                "name": "source",
                "per": "crate",
                "parse": "cargo-test",
                "command": ["false"],
            },
        ]
        config = {"root": directory, "jobs": jobs}
        runner = bin_dir / "seikika-connector-runner"
        refresh(
            runner, config, "note", ["source:first", "source:second", "missing:other"]
        )
        refresh(runner, config, "note", ["source:first"])
    print("Inspection and command job refreshes returned only the requested kind")


if __name__ == "__main__":
    main()
