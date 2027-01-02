# shellcheck shell=bash
# Source with Bash and curl. WRITE_READY_SECONDS caps retries. A terminal failure returns
# nonzero.
# Sourced by acceptance scripts: write_when_ready CURL_ARGUMENT…
# Sends a native-field write and prints the response body. While the server publishes a snapshot it
# refuses that write, before storing it, with 503 `snapshot-not-ready`; that answer alone is
# retried, for up to WRITE_READY_SECONDS (default 20). Any other failure ends at once, with its
# status and body on stderr (#639). Check that a route refuses before it stores anything before
# using this for another write.
write_when_ready() {
  local out status rc left refused=0 end=$((SECONDS + ${WRITE_READY_SECONDS:-20}))
  while :; do
    rc=0
    left=$((end - SECONDS))
    # The status goes on a last line of its own, after whatever the body is.
    out=$(curl -sS --max-time "$((left > 0 ? left : 1))" -w '\n%{http_code}' "$@") || rc=$?
    status=${out##*$'\n'}
    out=${out%$'\n'*}
    if ((rc == 0)) && [[ $status == 2?? ]]; then
      printf '%s\n' "$out"
      return 0
    fi
    if ((rc != 0)) || [[ $status != 503 || $out != *'"code":"snapshot-not-ready"'* ]] || ((SECONDS >= end)); then
      printf 'write failed: curl exit %s, HTTP status %s, after %s snapshot-not-ready answers\n%s\n' \
        "$rc" "$status" "$refused" "$out" >&2
      return 1
    fi
    refused=$((refused + 1))
    sleep 0.5
  done
}
