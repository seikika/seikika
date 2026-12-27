#!/usr/bin/env bash
# Rehearse examples/linux-host: one portal on a Linux host with systemd, Postgres and Caddy.
# The host is a container that boots systemd. Its programs come through `seikika install`, from a
# local copy of what a release would publish.
#
#   host.sh BIN_DIR    e.g. host.sh target/quick     (KEEP=1 leaves the host running)
set -euo pipefail
bin=$(cd "${1:?usage: host.sh BIN_DIR}" && pwd)
root=$(cd "$(dirname "$0")/../.." && pwd)
WORK=${DEPLOYMENT_WORK:-/var/tmp/seikika-deployment}
HOST=seikika-deployment-host
OPENFGA=1.22.1
failed=0
on() { docker exec -i "$HOST" "$@"; }
say() { # met|MISSED, what
  printf '%-6s %s\n' "$1" "$2"
  [[ $1 == met ]] || failed=1
}
check() { # WHAT, command…
  local what=$1
  shift
  if "$@"; then say met "$what"; else say MISSED "$what"; fi
}
answers() { [[ $(on curl -s -o /dev/null -w '%{http_code}' "${@:2}") == "$1" ]]; }
portal() { answers "$1" --cacert /root/ca.crt --resolve portal.example.com:443:127.0.0.1 "${@:2}"; }
ready_within() { # SECONDS
  local start=$SECONDS
  until answers 200 http://127.0.0.1:8080/readyz; do
    ((SECONDS - start < $1)) || return 1
    sleep 0.2
  done
}

# A release's archives, laid out as GitHub serves them.
version=$("$bin/seikika" --version | cut -d' ' -f2)
mirror=$WORK/mirror
release=$mirror/seikika/seikika/releases/download/v$version
rm -rf "$mirror/seikika"
mkdir -p "$release" "$mirror/openfga/openfga/releases/download/v$OPENFGA"
target=$(uname -m)-unknown-linux-gnu
for program in seikika-connector-{assessments,git-files,runner}; do
  stem=$program-$target
  mkdir -p "$WORK/stage/$stem"
  install -m 0755 "$bin/$program" "$WORK/stage/$stem/"
  strip "$WORK/stage/$stem/$program"
  tar -C "$WORK/stage" -cJf "$release/$stem.tar.xz" "$stem"
  (cd "$release" && sha256sum "$stem.tar.xz" >"$stem.tar.xz.sha256")
done
fga=openfga_${OPENFGA}_linux_$(dpkg --print-architecture).tar.gz
[[ -s $mirror/openfga/openfga/releases/download/v$OPENFGA/$fga ]] ||
  curl -fsSL -o "$mirror/openfga/openfga/releases/download/v$OPENFGA/$fga" \
    "https://github.com/openfga/openfga/releases/download/v$OPENFGA/$fga"

if ! docker image inspect "$HOST" >/dev/null 2>&1; then
  docker build --quiet --network host --build-arg HTTPS_PROXY --build-arg HTTP_PROXY \
    --build-arg http_proxy="${HTTP_PROXY-}" --build-arg https_proxy="${HTTPS_PROXY-}" --tag "$HOST" - >/dev/null <<'IMAGE'
FROM ubuntu:24.04
RUN apt-get update && apt-get install -y --no-install-recommends \
  systemd systemd-sysv caddy curl ca-certificates git jq postgresql-16 python3 xz-utils
STOPSIGNAL SIGRTMIN+3
CMD ["/sbin/init"]
IMAGE
fi
cleanup() { [[ -n ${KEEP-} ]] || docker rm --force --volumes "$HOST" >/dev/null 2>&1 || true; }
cleanup
trap cleanup EXIT
docker run --detach --name "$HOST" --privileged --tmpfs /run --tmpfs /run/lock \
  --volume "$mirror:/mirror:ro" "$HOST" >/dev/null
until on systemctl is-active --quiet postgresql@16-main 2>/dev/null; do sleep 0.3; done

# README.md, step by step.
docker cp --quiet "$bin/seikika" "$HOST:/usr/local/bin/seikika"
on useradd --system --home-dir /var/lib/seikika --shell /usr/sbin/nologin seikika
on install -d -m 0755 /etc/seikika
docker cp --quiet "$root/examples/high-availability/portal" "$HOST:/etc/seikika/portal"
on chown -R root:root /etc/seikika/portal
on sed -i 's#root: /portal/catalog#root: /etc/seikika/portal/catalog#' /etc/seikika/portal/seikika.yaml
token=tbx_$(openssl rand -hex 24)
password=$(openssl rand -hex 16)
on runuser -u postgres -- psql -q -c "create role seikika login password '$password'" -c 'create database seikika owner seikika'
on install -m 0600 /dev/stdin /etc/seikika/portal.env <<ENV
DATABASE_URL=postgres://seikika:$password@127.0.0.1:5432/seikika
SEIKIKA_AUTH_MODE=token
SEIKIKA_PATS=operator=$token
ENV
on bash -c 'cd /mirror && exec systemd-run --quiet --unit=mirror --working-directory=/mirror python3 -m http.server 9999 --bind 127.0.0.1'
until on curl -sf -o /dev/null http://127.0.0.1:9999/; do sleep 0.2; done
on env SEIKIKA_RELEASES_URL=http://127.0.0.1:9999 SEIKIKA_CACHE_DIR=/var/lib/seikika/cache \
  seikika install /etc/seikika/portal
on install -m 0644 /dev/stdin /etc/systemd/system/seikika.service <"$root/examples/linux-host/seikika.service"
# The rehearsal's name has no public address, so Caddy signs its certificate itself.
sed 's/^portal.example.com {/&\n\ttls internal/' "$root/examples/linux-host/Caddyfile" | on tee /etc/caddy/Caddyfile >/dev/null
on systemctl daemon-reload
start=$SECONDS
on systemctl enable --quiet --now seikika
on systemctl restart caddy
check "ready after $((SECONDS - start)) s" ready_within 30
until on cp /var/lib/caddy/.local/share/caddy/pki/authorities/local/root.crt /root/ca.crt 2>/dev/null; do sleep 0.3; done

url=https://portal.example.com
entity=$url/v1/entities/component:payments
bearer="Authorization: Bearer $token"
sleep 2
check "HTTPS answers a person with a token" portal 200 -H "$bearer" "$entity"
check "HTTPS refuses a stranger" portal 401 "$entity"
check "metrics are not on the public name" portal 404 "$url/metrics"
check "another user of the host cannot read the credentials" \
  on bash -c '! runuser -u nobody -- cat /etc/seikika/portal.env 2>/dev/null &&
    ! runuser -u nobody -- sh -c "cat /proc/$(systemctl show -p MainPID --value seikika)/environ" 2>/dev/null'
exposure=$(on systemd-analyze security seikika --no-pager 2>/dev/null | sed -n 's/.*Overall exposure level for seikika.service: \([0-9.]*\).*/\1/p')
check "systemd rates the exposure $exposure of 10, at most 5" awk "BEGIN{exit !(${exposure:-10}<=5)}"

on systemctl kill --signal=KILL --kill-whom=main seikika
check "a crash is followed by a start" ready_within 20
check "every process that is left belongs to the new portal" on bash -c '
  main=$(systemctl show -p MainPID --value seikika)
  ps axo ppid=,args= | grep -E "[o]penfga run|[s]eikika-connector" | awk -v main="$main" "\$1 != main {exit 1}"'

on systemctl stop postgresql@16-main
on systemctl restart seikika
sleep 5
on systemctl start postgresql@16-main
check "started without its database, it serves once the database is there" ready_within 20

docker restart --time 30 "$HOST" >/dev/null
until on systemctl is-active --quiet postgresql@16-main 2>/dev/null; do sleep 0.3; done
check "back after the host restarts" ready_within 30

# An upgrade: a new program in the place of the old one, and a restart.
on bash -c 'cp /usr/local/bin/seikika /usr/local/bin/seikika.new && mv /usr/local/bin/seikika.new /usr/local/bin/seikika'
start=$(date +%s%N)
on systemctl restart seikika
ready_within 30 || true
down=$((($(date +%s%N) - start) / 1000000))
check "an upgrade takes $down ms, at most 5000" test "$down" -le 5000
start=$(date +%s%N)
on systemctl stop seikika
check "a stop takes $((($(date +%s%N) - start) / 1000000)) ms and leaves no process" \
  on bash -c '! pgrep -f "[o]penfga run|[s]eikika-connector" >/dev/null'
if ((failed)); then on journalctl -u seikika --no-pager -n 40; fi
exit "$failed"
