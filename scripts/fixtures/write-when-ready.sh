# shellcheck shell=bash
# Sourced by acceptance scripts: write_when_ready CURL_ARGUMENT…
# Sends a write and prints the response body. While the server publishes a snapshot it refuses a
# write, before storing it, with 503 `snapshot-not-ready`; that answer alone is retried, for up to
# WRITE_READY_SECONDS (default 20). Any other failure ends at once, with its status and body on
# stderr (#639).
write_when_ready() {
  local out status rc end=$((SECONDS + ${WRITE_READY_SECONDS:-20}))
  while :; do
    rc=0
    # The status goes on a last line of its own, after whatever the body is.
    out=$(curl -sS --max-time 30 -w '\n%{http_code}' "$@") || rc=$?
    status=${out##*$'\n'}
    out=${out%$'\n'*}
    if ((rc == 0)) && [[ $status == 2?? ]]; then
      printf '%s\n' "$out"
      return 0
    fi
    if ((rc != 0)) || [[ $status != 503 || $out != *'"code":"snapshot-not-ready"'* ]] || ((SECONDS >= end)); then
      printf 'write failed: curl exit %s, HTTP status %s\n%s\n' "$rc" "$status" "$out" >&2
      return 1
    fi
    sleep 0.5
  done
}
