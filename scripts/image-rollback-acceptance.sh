#!/usr/bin/env bash
# Deploy a server image over the previous release's, on the same database, and go back again.
#
#   image-rollback-acceptance.sh PREVIOUS_IMAGE NEW_IMAGE
#
# Both are images that operators build FROM. Each release must read what the other one stored, with
# its permissions, and going back must need no approval. A release that cannot offer that says so in
# its notes, and then REPLACES_POLICY=1 follows the documented approval on the way back
# (npm/site/src/content/docs/operators/recover.md). Going back to 0.19 needs it.
# Needs Docker, curl and openssl. Everything it starts is removed at the end.
set -euo pipefail
previous=${1:?usage: image-rollback-acceptance.sh PREVIOUS_IMAGE NEW_IMAGE}
new=${2:?usage: image-rollback-acceptance.sh PREVIOUS_IMAGE NEW_IMAGE}
root=$(cd "$(dirname "$0")/.." && pwd)
name=seikika-rollback-$$
reader=tbx_$(openssl rand -hex 20)
connector=conn_$(openssl rand -hex 20)
replaces=()

cleanup() {
  docker rm --force --volumes "$name-portal" "$name-db" >/dev/null 2>&1 || true
  docker image rm --force "$name:previous" "$name:new" >/dev/null 2>&1 || true
  docker network rm "$name" >/dev/null 2>&1 || true
}
trap cleanup EXIT

fail() {
  echo "FAIL: $*" >&2
  docker logs --tail 30 "$name-portal" >&2 || docker logs --tail 30 "$name-db" >&2 || true
  exit 1
}

within() { # within SECONDS COMMAND...: until it succeeds
  local until=$((SECONDS + $1))
  shift
  until "$@" >/dev/null 2>&1; do
    [ "$SECONDS" -lt "$until" ] || return 1
    sleep 0.3
  done
}

get() { curl -fsS --max-time 10 -H "authorization: Bearer $reader" "$url$1"; }

deploy() { # deploy previous|new: replace the running portal, as one instance
  docker stop --time 30 "$name-portal" >/dev/null 2>&1 || true
  docker rm --force "$name-portal" >/dev/null 2>&1 || true
  docker run --detach --name "$name-portal" --network "$name" --publish 127.0.0.1::8080 \
    --env "DATABASE_URL=postgres://postgres:$name@$name-db/postgres?sslmode=disable" --env SEIKIKA_AUTH_MODE=token \
    --env RUST_LOG=warn --env NO_COLOR=1 \
    --env "SEIKIKA_PATS=reader=$reader" --env "SEIKIKA_CONNECTOR_TOKENS=catalog=$connector" \
    "${replaces[@]}" "$name:$1" >/dev/null
  url=http://$(docker port "$name-portal" 8080/tcp | head -1)
  within 60 get /readyz || fail "the $1 image is not ready: $(curl -s --max-time 10 "$url/readyz")"
}

store() { # store COMPONENT: as the connector sends it
  local answer record
  record='{"type":"record","kind":"component","externalId":"catalog:component/%s","data":{"name":"%s","title":"%s","lifecycle":"production","owner":"g0","system":"s0"}}'
  # shellcheck disable=SC2059 # the record is the format
  answer=$(printf "$record" "$1" "$1" "$1" | curl -fsS --max-time 30 --data-binary @- \
    -H "authorization: Bearer $connector" "$url/v1/ingest") || fail "$1 was not stored"
  answer=${answer##*\"input_version\":}
  within 30 get "/v1/snapshot?min_snapshot=${answer%%[!0-9]*}" || fail "$1 was not published"
}

serves() { # serves COMPONENT...: to a reader, and to nobody without a token
  local component
  for component in "$@"; do
    get "/v1/entities/component:$component" | grep -qF "\"$component\"" || fail "$component cannot be read"
  done
  [ "$(curl -s -o /dev/null -w '%{http_code}' "$url/v1/entities/component:$1")" = 401 ] ||
    fail "a caller without a token was not refused"
}

portal() { # portal TAG IMAGE: a portal's image, made the way operators make theirs
  docker build --quiet --tag "$name:$1" --file - "$root/experiments/backstage-compare/portal" \
    >/dev/null <<<"FROM $2
COPY --chown=65532:65532 . /portal/"
}

portal previous "$previous"
portal new "$new"
docker network create "$name" >/dev/null
docker run --detach --name "$name-db" --network "$name" --env "POSTGRES_PASSWORD=$name" \
  postgres:16-alpine >/dev/null
within 60 docker exec "$name-db" pg_isready -h 127.0.0.1 -U postgres || fail "Postgres did not start"

echo "1. the previous release: $(docker run --rm "$name:previous" --version)"
deploy previous
store before
serves before

echo "2. the new image: $(docker run --rm "$name:new" --version)"
deploy new
serves before
store during
serves before during

echo "3. back to the previous release"
if [ -n "${REPLACES_POLICY:-}" ]; then
  policy=$(get /v1/snapshot | grep -o '"manifest_hash":"[^"]*"' | cut -d'"' -f4)
  replaces=(--env "SEIKIKA_REPLACES_POLICY=$policy")
fi
deploy previous
serves before during
store after
serves before during after
echo "image rollback acceptance: PASS"
