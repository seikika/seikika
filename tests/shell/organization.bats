#!/usr/bin/env bats
# Run bats tests/shell/organization.bats from the checkout root with Bash and standard Unix
# tools. The suite exercises node, python3. Exit 0 means every case passed. Inspect the named
# case on failure.

setup() {
  script="$BATS_TEST_DIRNAME/../../examples/github-org-federation/publication.mjs"
  cd "$BATS_TEST_TMPDIR" || return
  cat >self.json <<'JSON'
{"catalog":{"Repository":["repo:seikika/seikika"]},"scores":{"maintainer-repo":{"repo:seikika/seikika":{"level":"gold"}}},"entities":{"a":{"fields":{"n":9007199254740993},"provenance":{"n":"native"}},"b":{"fields":{"n":2},"provenance":{"n":"native"}}},"federated":{"pages":[]}}
JSON
}

@test "stage a public repository without overwriting the standalone report or rounding evidence" {
  run node "$script" stage self.json "public files/seikika.json"
  [ "$status" -eq 0 ]
  grep -q '"federated"' self.json
  python3 - <<'PY'
import json
from pathlib import Path
child = json.loads(Path("public files/seikika.json").read_bytes())
assert "federated" not in child
assert child["entities"]["a"]["fields"]["n"] == 9007199254740993
assert child["provenanceSets"] == [{"n": "native"}]
assert [x["provenanceIndex"] for x in child["entities"].values()] == [0, 0]
PY
}

@test "an oversized publication fails before replacing an existing snapshot" {
  echo previous >child.json
  python3 - <<'PY'
import json
from pathlib import Path
path = Path("self.json")
data = json.loads(path.read_bytes())
data["evidence"] = "x" * (16 * 1024 * 1024)
path.write_text(json.dumps(data))
PY
  run node "$script" stage self.json child.json
  [ "$status" -ne 0 ]
  [[ "$output" == *"maximum 16777216"* ]]
  [ "$(cat child.json)" = previous ]
}
