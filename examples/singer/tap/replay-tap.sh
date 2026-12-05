#!/bin/sh
# A stand-in for a Singer CSV tap, for the example's acceptance script: it prints the messages a
# tap reading services.csv sends (services.ndjson), or its catalog for --discover. It ignores
# --config, --catalog and --state. Set SINGER_TAP to a real tap, such as MeltanoLabs tap-csv, to
# read services.csv instead.
set -eu
dir=$(cd "$(dirname "$0")" && pwd)
for arg in "$@"; do
  if [ "$arg" = "--discover" ]; then
    cat "$dir/catalog.json"
    exit 0
  fi
done
cat "$dir/services.ndjson"
