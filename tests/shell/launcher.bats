#!/usr/bin/env bats
# Run bats tests/shell/launcher.bats from the checkout root with Bash and standard Unix tools.
# The suite exercises python3. Exit 0 means every case passed. Inspect the named case on
# failure.

setup() {
  repo="$BATS_TEST_DIRNAME/../.."
}

@test "the Claude and Cursor catalogs resolve to the operator plugin" {
  python3 - "$repo" <<'PY'
import json
from pathlib import Path
import sys

root = Path(sys.argv[1]).resolve()
plugin = root / "plugins/seikika-operator"
portable = json.loads((plugin / "plugin.json").read_text())
for harness in (".claude-plugin", ".cursor-plugin"):
    catalog = json.loads((root / harness / "marketplace.json").read_text())
    entry = next(row for row in catalog["plugins"] if row["name"] == portable["name"])
    assert (root / entry["source"]).resolve() == plugin, harness
    native = json.loads((plugin / harness / "plugin.json").read_text())
    for field in ("name", "version", "license"):
        assert native[field] == portable[field], (harness, field)
    assert (plugin / native["mcpServers"]).resolve() == plugin / "mcp.json", harness
PY
}

@test "the portable operator manifest invokes the released stdio bridge" {
  python3 - "$repo" <<'PY'
import json
from pathlib import Path
import sys

manifest = Path(sys.argv[1]) / "plugins/seikika-operator/mcp.json"
bridge = json.loads(manifest.read_text())["mcpServers"]["seikika-dev"]
assert bridge == {"type": "stdio", "command": "seikika", "args": ["mcp"]}
PY
}
