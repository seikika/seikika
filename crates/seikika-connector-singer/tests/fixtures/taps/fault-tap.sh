#!/bin/sh
# A fault-injecting tap for the L7 tests (docs/design/connector-adapters.md section 4). MODE picks
# the fault; MARKS is a directory where the tap leaves files the test reads (ready, terminated,
# pid, argv, state and catalog it was given).
#
# Usage: fault-tap.sh MODE MARKS [--config FILE] [--catalog FILE] [--state FILE] [--discover]
set -u
mode=$1
marks=$2
shift 2
printf '%s\n' "$*" >"$marks/argv"
config=
catalog=
state=
while [ $# -gt 0 ]; do
  case $1 in
    --config) config=$2 && shift ;;
    --catalog) catalog=$2 && shift ;;
    --state) state=$2 && shift ;;
    --discover)
      printf '%s\n' '{"streams":[{"tap_stream_id":"orders","key_properties":["id"],"schema":{},"metadata":[{"breadcrumb":[],"metadata":{"valid-replication-keys":["updated_at"]}}]}]}'
      exit 0
      ;;
  esac
  shift
done

# A full-table start: schema, version, one record and a bookmark.
start() {
  printf '%s\n' \
    '{"type":"SCHEMA","stream":"orders","schema":{},"key_properties":["id"]}' \
    '{"type":"ACTIVATE_VERSION","stream":"orders","version":1}' \
    '{"type":"RECORD","stream":"orders","record":{"id":1},"version":1}' \
    '{"type":"STATE","value":{"bookmarks":{"orders":{"pos":1}}}}'
}

# Blocks until signalled; `sleep` keeps the shell able to run its trap.
wait_forever() {
  : >"$marks/ready"
  while :; do
    sleep 0.1
  done
}

case $mode in
  clean)
    start
    ;;
  exit-mid-stream)
    start
    exit 3
    ;;
  killed)
    start
    kill -KILL $$
    ;;
  malformed)
    start
    printf '%s\n' '{"type":"RECORD","stream":"orders","record":{"id":2'
    printf '%s\n' '{"type":"STATE","value":{"bookmarks":{"orders":{"pos":3}}}}'
    ;;
  term-state)
    # What Singer SDK taps do on SIGTERM: write state and exit 0. The marker comes first: the
    # adapter has stopped reading, so the write may end the shell with SIGPIPE.
    trap ': >"$marks/terminated"; printf "%s\n" "{\"type\":\"STATE\",\"value\":{\"bookmarks\":{\"orders\":{\"pos\":99}}}}"; exit 0' TERM
    start
    wait_forever
    ;;
  ignore-term)
    trap '' TERM
    printf '%s\n' $$ >"$marks/pid"
    start
    wait_forever
    ;;
  close-stdout)
    # Closes stdout early and keeps running, with a child in its process group.
    start
    exec >&- 2>&-
    sleep 300 &
    printf '%s\n' $! >"$marks/child"
    wait_forever
    ;;
  since)
    cp "$state" "$marks/state.json"
    cp "$catalog" "$marks/catalog.json"
    printf '%s\n' \
      '{"type":"SCHEMA","stream":"orders","schema":{},"key_properties":["id"]}' \
      '{"type":"RECORD","stream":"orders","record":{"id":7,"updated_at":"2026-12-06"}}' \
      '{"type":"STATE","value":{"bookmarks":{"orders":{"replication_key_value":"2026-12-06"}}}}'
    ;;
  canary)
    # The tap leaks its credential everywhere a tap can, then rotates it in its config file.
    token=$(sed -n 's/.*"token":"\([^"]*\)".*/\1/p' "$config")
    printf 'connecting with token %s\n' "$token" >&2
    start
    printf '{"type":"RECORD","stream":"audit","record":{"id":1,"token":"%s"}}\n' "$token"
    printf '{"type":"RECORD","stream":"orders","record":{"token":"%s"},"version":1}\n' "$token"
    printf '{"type":"%s","stream":"orders"}\n' "$token"
    printf '{"type":"%s"}\n' "$token"
    printf '{"type":"RECORD","stream":"orders","record":{"id":"%s"\n' "$token"
    printf '{"token":"%s"}\n' "$(cat "$marks/rotated")" >"$config"
    ;;
  *)
    printf 'unknown mode %s\n' "$mode" >&2
    exit 64
    ;;
esac
