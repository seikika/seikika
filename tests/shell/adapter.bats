#!/usr/bin/env bats
# Run bats tests/shell/adapter.bats from the checkout root with Bash and standard Unix tools.
# The suite exercises bash, git, python3. Exit 0 means every case passed. Inspect the named case
# on failure.

setup() {
  adapter="$BATS_TEST_DIRNAME/../../packages/shell/check-shell.py"
  cd "$BATS_TEST_TMPDIR" || return
  git init -q
}

@test "the shell adapter reports each tool and preserves paths with spaces" {
  printf '#!/bin/sh\nprintf "%%s\\n" "ok"\n' >"clean script.sh"
  printf '#!/bin/bash\nf() {\n    local value=$(false)\n    printf "%%s\\n" "$value"\n}\nf\n' >"with findings.sh"

  python3 "$adapter" '*.sh' >records.ndjson
  python3 - <<'PY'
import json
from pathlib import Path

records = [json.loads(line) for line in Path("records.ndjson").read_text().splitlines()]
clean, changed = records
assert clean["externalId"] == "file:clean script.sh"
assert clean["data"]["findings"] == []
assert clean["data"]["formatted"] is True
assert changed["externalId"] == "file:with findings.sh"
assert any("SC2155" in finding for finding in changed["data"]["findings"])
assert changed["data"]["formatted"] is False
PY
  grep -Fx '    local value=$(false)' "with findings.sh"
}

@test "the shell adapter fails when no scripts match" {
  run python3 "$adapter" '*.sh'
  [ "$status" -eq 1 ]
  [[ "$output" == *"no shell sources match"* ]]
}

@test "the shell adapter reads pathspecs from --files as the package passes them" {
  printf '#!/bin/sh\necho ok\n' >one.sh
  printf '#!/bin/sh\necho ok\n' >launcher

  python3 "$adapter" --files='["*.sh","launcher"]' >records.ndjson
  [ "$(grep -c '"externalId"' records.ndjson)" -eq 2 ]
  grep -Fq '"file:launcher"' records.ndjson
}

@test "a deprecated command parameter still selects its pathspecs" {
  printf '#!/bin/sh\necho ok\n' >one.sh
  printf '#!/bin/sh\necho ok\n' >two.sh

  run python3 "$adapter" --files='["*.sh"]' --legacy-command='["python3","tools/check-shell.py","two.sh"]'
  [ "$status" -eq 0 ]
  [[ "$output" == *'"file:two.sh"'* ]]
  [[ "$output" != *'"file:one.sh"'* ]]
  [[ "$output" == *"deprecated"* ]]
}

@test "a legacy command that runs another program is a usage error" {
  run python3 "$adapter" --legacy-command='["cat","x.ndjson"]'
  [ "$status" -eq 2 ]
  [[ "$output" == *"set the \`files\` parameter"* ]]
}

@test "a legacy command whose program only ends like the adapter is not the adapter" {
  run python3 "$adapter" --legacy-command='["python3","tools/my-check-shell.py","x.sh"]'
  [ "$status" -eq 2 ]
}
