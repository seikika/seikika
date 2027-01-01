# shellcheck shell=bash
# Source from Bash with /dev/tcp support. Returns nonzero on any occupied address.
# Sourced by acceptance scripts: require_free_ports HOST:PORT…
# A server left from an earlier run answers on a fixed port as the new one would, so the script
# would judge the old build (#960). Call this before anything starts.
require_free_ports() {
  local address taken=0
  for address in "$@"; do
    if (exec 3<>"/dev/tcp/${address%:*}/${address##*:}") 2>/dev/null; then
      echo "$address is taken, perhaps by a server from an earlier run. Find it with ss -ltnp." >&2
      taken=1
    fi
  done
  return "$taken"
}
