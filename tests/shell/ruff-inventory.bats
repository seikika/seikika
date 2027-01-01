#!/usr/bin/env bats
# Run bats tests/shell/ruff-inventory.bats from the checkout root with Bash and standard Unix
# tools. The suite exercises git, python3, ruff. Exit 0 means every case passed. Inspect the
# named case on failure.

@test "Ruff selection catches an enrolled file hidden by force-exclude" {
  inventory="$BATS_TEST_DIRNAME/../../.seikika/maintained-python-inventory.py"
  cd "$BATS_TEST_TMPDIR"
  git init -q
  printf 'x = 1\n' >clean.py
  printf 'print(missing_value)\n' >"nightly job.py"
  git add -- clean.py "nightly job.py"

  python3 "$inventory" --check-ruff
  run ruff check -- clean.py "nightly job.py"
  [ "$status" -eq 1 ]
  [[ "$output" == *F821* ]]

  printf 'force-exclude = true\nextend-exclude = ["nightly job.py"]\n' >ruff.toml
  ruff check -- clean.py "nightly job.py"
  run python3 "$inventory" --check-ruff
  [ "$status" -eq 1 ]
  [[ "$output" == *"Ruff did not select enrolled file 'nightly job.py'"* ]]

  rm ruff.toml
  python3 "$inventory" --check-ruff
  run ruff check -- clean.py "nightly job.py"
  [ "$status" -eq 1 ]
  [[ "$output" == *F821* ]]
}
