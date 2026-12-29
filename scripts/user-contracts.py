"""Report direct MCP and CLI consumer checks only after the full suite passes."""
from collections import Counter
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

cli = shutil.which(os.environ.get("SEIKIKA_BIN", "seikika"))
if not cli:
    sys.exit("Build seikika and put it on PATH or set SEIKIKA_BIN")
expected = set()
for line in subprocess.check_output([cli, "describe"], text=True).splitlines():
    record = json.loads(line)
    data = record["data"]
    if record["kind"] == "mcp-tool":
        expected.add(("mcp-calls", data["name"]))
    elif record["kind"] == "command" and (data["mcpTool"] or data["name"] == "mcp"):
        expected.add(("cli-calls", data["name"], data["mcpTool"] or "get"))

with tempfile.TemporaryDirectory() as directory:
    trace = Path(directory) / "calls"
    trace.touch()
    subprocess.run(
        ["cargo", "test", "--quiet", "--locked", "-p", "seikika-serve", "--test", "mcp"],
        env=dict(os.environ, SEIKIKA_TEST_CLI=str(Path(cli).resolve()), SEIKIKA_USER_CONTRACTS=str(trace)),
        stdout=sys.stderr, check=True,
    )
    checked = Counter(tuple(line.split()) for line in trace.read_text().splitlines())

if not expected or expected != checked.keys():
    sys.exit(f"Missing checks: {sorted(expected - checked.keys())}. Unexpected: {sorted(checked.keys() - expected)}")
for (kind, name, *tool), count in sorted(checked.items()):
    result = {"name": name, "checked": count}
    if tool:
        result["tool"] = tool[0]
    print(json.dumps({"type": "record", "kind": kind, "externalId": f"{kind}:{name}",
                      "data": result}))
