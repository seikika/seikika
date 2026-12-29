#!/bin/sh
# Runs one case without a network, credentials or write access outside its output.
#   sandbox.sh OUT HOME SECONDS MEGABYTES NODE [node arguments...]
# run.mjs starts it inside `unshare --map-root-user --net --mount --pid --fork`.
set -eu
out=$1
home=$2
seconds=$3
megabytes=$4
node=$5
shift 5

mount --bind "$out" "$out"
mount -o remount,bind,ro /
mount -t tmpfs -o size=1g tmpfs /mnt
mount -t tmpfs -o size=1m tmpfs "$home"
mount -t proc proc /proc

exec env -i PATH=/usr/bin:/bin HOME=/nonexistent TMPDIR=/mnt TZ=UTC LC_ALL=C NODE_ENV=production \
  CASE_KEY="$$-$(cat /proc/sys/kernel/random/uuid)" \
  prlimit --data=$((megabytes * 1024 * 1024)) \
  timeout --kill-after=2 "$seconds" "$node" --max-old-space-size=$((megabytes / 2)) "$@" --work /mnt
