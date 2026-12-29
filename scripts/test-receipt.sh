#!/usr/bin/env bash
# Cargo's runner for the job that keeps test evidence: runs a program, and keeps what a test binary
# writes to stdout in $SEIKIKA_TEST_RECEIPTS, in a file with the name of the binary. A shared log
# is no evidence: a program that a test starts can write to stderr in the middle of a result line.
# A test must capture the stdout of a program it starts.
# A second run of a binary adds to its file, and the verifier then refuses its results. A `cargo test`
# that a test itself starts is no part of the suite, so the variable is not passed on.
# Usage: SEIKIKA_TEST_RECEIPTS=DIR CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER=$PWD/$0 cargo test
set -euo pipefail
receipts=${SEIKIKA_TEST_RECEIPTS:-}
unset SEIKIKA_TEST_RECEIPTS
case $receipts:$1 in
  ?*:*/deps/*) "$@" | tee -a "$receipts/${1##*/}" ;;
  *) exec "$@" ;;
esac
