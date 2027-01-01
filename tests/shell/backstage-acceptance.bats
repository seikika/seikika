#!/usr/bin/env bats
# Run bats tests/shell/backstage-acceptance.bats from the checkout root with Bash and standard
# Unix tools. The suite exercises bash, cargo. Exit 0 means every case passed. Inspect the named
# case on failure.

@test "Backstage acceptance builds the runner before using a fresh checkout" {
  mkdir "$BATS_TEST_TMPDIR/bin"
  # Stop after capturing the actual build request so the case needs no live catalog.
  cat >"$BATS_TEST_TMPDIR/bin/cargo" <<'SH'
#!/usr/bin/env bash
printf '%s\n' "$*"
exit 21
SH
  chmod +x "$BATS_TEST_TMPDIR/bin/cargo"

  run env -u SEIKIKA_BIN_DIR PATH="$BATS_TEST_TMPDIR/bin:$PATH" \
    bash "$BATS_TEST_DIRNAME/../../scripts/backstage-acceptance.sh"
  [ "$status" -eq 21 ]
  [[ " ${lines[0]} " == *" -p seikika-connector-runner "* ]]
}
