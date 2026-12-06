#!/bin/sh
# A replay tap for the L3 conformance test (docs/design/connector-adapters.md section 4): prints a
# committed transcript, or the committed catalog for --discover. It ignores --config, --catalog and
# --state, so the adapter must ignore the streams a command did not select.
#
# Usage: replay.sh TRANSCRIPT CATALOG [--config FILE] [--catalog FILE] [--state FILE] [--discover]
set -eu
transcript=$1
catalog=$2
shift 2
for arg in "$@"; do
  if [ "$arg" = "--discover" ]; then
    cat "$catalog"
    exit 0
  fi
done
cat "$transcript"
