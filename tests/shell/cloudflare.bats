#!/usr/bin/env bats
# Run bats tests/shell/cloudflare.bats from the checkout root with Bash and standard Unix tools.
# The suite exercises bash, cargo, git, node, npm. Exit 0 means every case passed. Inspect the
# named case on failure.

setup() {
  root="$BATS_TEST_TMPDIR/checkout"
  dir="$root/examples/cloudflare-containers"
  mkdir -p "$dir/portal" "$root/bin" "$dir/.build"
  cp "$BATS_TEST_DIRNAME/../../examples/cloudflare-containers/build.sh" "$dir/"
  touch "$dir/.build/old"
  export CARGO_HOME="$root" PATH="$root/bin:$PATH"
  export SEIKIKA_APPROVED_PRODUCTION_COMMIT=reviewed WRANGLER_CI_OVERRIDE_NAME=seikika
  cat >"$dir/stage.sh" <<'STAGE'
set -eu
mkdir -p "$2/bin"
ln -s /bin/true "$2/bin/seikika"
echo 'name = "preview"' >"$2/wrangler.toml"
STAGE
  for command in corepack npm; do
    ln -s /bin/true "$root/bin/$command"
  done
  printf '#!/bin/sh\necho reviewed\n' >"$root/bin/git"
  cat >"$root/bin/cargo" <<'CARGO'
#!/bin/sh
if [ "$1" = run ]; then echo b7d665056080; fi
CARGO
  cat >"$root/bin/node" <<'NODE'
#!/bin/sh
case "$1" in
  */policy.mjs)
    echo "checked $3 $4"
    exit "${POLICY_EXIT:-0}"
    ;;
esac
NODE
  chmod +x "$root/bin/"{node,cargo,git}
}

@test "failed policy preflight preserves the last staged portal" {
  export POLICY_EXIT=1
  run bash "$dir/build.sh" "$dir/portal"
  [ "$status" -ne 0 ]
  [[ "$output" == *"checked b7d665056080 reviewed"* ]]
  [ -f "$dir/.build/old" ]
}

@test "the reviewed production merge checks the staged digest before packaging" {
  run bash "$dir/build.sh" "$dir/portal"
  [ "$status" -eq 0 ]
  [[ "$output" == *"checked b7d665056080 reviewed"* ]]
  [ ! -f "$dir/.build/old" ]
}

@test "staging never contacts the production demo" {
  export WRANGLER_CI_OVERRIDE_NAME=staging POLICY_EXIT=1
  run bash "$dir/build.sh" "$dir/portal"
  [ "$status" -eq 0 ]
  [[ "$output" != *checked* ]]
}
