#!/bin/sh
# A stand-in for a Singer CSV tap, for the example's acceptance script: it replays what MeltanoLabs
# tap-csv 1.2.0 (Singer SDK 0.54.9) printed for services.csv (services.ndjson), or its catalog for
# --discover (catalog.json). It ignores --config, --catalog and --state. Set SINGER_TAP to
# tap-csv itself to read services.csv through it.
set -eu
dir=$(cd "$(dirname "$0")" && pwd)
for arg in "$@"; do
  if [ "$arg" = "--discover" ]; then
    cat "$dir/catalog.json"
    exit 0
  fi
done
cat "$dir/services.ndjson"
