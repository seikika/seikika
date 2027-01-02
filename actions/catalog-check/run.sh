#!/usr/bin/env bash
# Run from catalog-check with INPUT_PATHS (one path per line) and INPUT_ORG=true or false.
# Requires the Seikika CLI. Success exits 0. Other failures exit nonzero.
# Pass the action's inputs to `seikika catalog check`, which finds the pull request by itself.
set -euo pipefail

args=("--deployment=${INPUT_DEPLOYMENT:-default}")
while IFS= read -r path; do
  if [[ -n "$path" ]]; then args+=("--path=$path"); fi
done <<<"${INPUT_PATHS:-}"
if [[ -n "${INPUT_NAME:-}" ]]; then args+=("--name=$INPUT_NAME"); fi
case "${INPUT_ORG:-false}" in
  true) args+=(--org) ;;
  false) ;;
  *)
    echo '::error title=Catalog check::org must be true or false.'
    exit 2
    ;;
esac
"${BIN_DIR:?}/seikika" catalog check "${args[@]}" -- "${INPUT_WORKING_DIRECTORY:-.}"
