#!/usr/bin/env bash
# A real GitLab on this machine: GitLab CE and a GitLab Runner in Docker, for the GitLab
# acceptance script and the actions-gitlab benchmark (docs/design/forges.md §6).
#
#   scripts/gitlab/harness.sh start   start GitLab without waiting for it to be ready
#   scripts/gitlab/harness.sh up      start (or reuse) GitLab and its runner; print the path to the private env file
#   scripts/gitlab/harness.sh env     print the path to the private env file of a running harness
#   scripts/gitlab/harness.sh down    remove both containers and their volumes
#
# The env file holds GITLAB_URL and GITLAB_ROOT_TOKEN (an admin token with `api` and `sudo`).
# The runner uses the shell executor on the host network, with SEIKIKA_BIN_DIR mounted at
# /seikika/bin, so a job runs `seikika` the way a self-hosted runner with Seikika installed would.
# `up` starts stopped containers, and replaces a runner that mounts another directory, which ends
# its jobs. Give checkouts that run at the same time their own GITLAB_NAME and GITLAB_PORT.
# Needs Docker and about 4 GB of free memory. GitLab's first boot takes several minutes.
set -euo pipefail
umask 077
cd "$(dirname "$0")/../.."
VERSION=${GITLAB_VERSION:-19.6.1}
PORT=${GITLAB_PORT:-8929}
NAME=${GITLAB_NAME:-seikika-gitlab}
URL=http://127.0.0.1:$PORT
STATE=${GITLAB_HARNESS_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/seikika/gitlab/$NAME}
ENVFILE=$STATE/env
ROOT_TOKEN=${GITLAB_ROOT_TOKEN:-}
if [[ ! $NAME =~ ^[a-zA-Z0-9][a-zA-Z0-9_.-]*$ || ! $PORT =~ ^[0-9]+$ ]]; then
  echo "invalid GitLab container name or port" >&2
  exit 2
fi

# Serialize token rotation, environment publication and teardown. Never adopt a shared directory.
private_state() {
  mkdir -p -- "$STATE"
  if [[ -L $STATE || ! -O $STATE || $(stat -c %a -- "$STATE") != 700 ]]; then
    echo "GitLab harness state must be an owner-only directory (0700)" >&2
    return 1
  fi
  exec 9<"$STATE"
  flock -x 9
  if [[ -e $ENVFILE && (! -f $ENVFILE || -L $ENVFILE || ! -O $ENVFILE) ]]; then
    echo "invalid harness environment file" >&2
    return 1
  fi
  if [[ -z $ROOT_TOKEN && -f $ENVFILE && -f $STATE/credential-v2 ]]; then
    ROOT_TOKEN=$(sed -n 's/^GITLAB_ROOT_TOKEN=//p' "$ENVFILE")
  fi
  if [[ -z $ROOT_TOKEN ]]; then
    ROOT_TOKEN="glpat-$(openssl rand -hex 24)"
  fi
  [[ $ROOT_TOKEN =~ ^[a-zA-Z0-9_.-]+$ ]] || {
    echo "invalid harness credential format" >&2
    return 1
  }
}
DOCKER=${DOCKER:-docker}
$DOCKER info >/dev/null 2>&1 || DOCKER="sudo docker"

api() { printf 'PRIVATE-TOKEN: %s\n' "$ROOT_TOKEN" | curl -H @- "$@"; }

ready() { [ "$(api -s -o /dev/null -w '%{http_code}' "$URL/api/v4/version")" = 200 ]; }

start() {
  if $DOCKER inspect "$NAME" >/dev/null 2>&1; then
    $DOCKER start "$NAME" >/dev/null # does nothing when it is running
  else
    local password
    password=$(openssl rand -hex 32)
    GITLAB_ROOT_PASSWORD="$password" $DOCKER run -d --name "$NAME" --shm-size 256m -p "127.0.0.1:$PORT:$PORT" \
      -e GITLAB_ROOT_PASSWORD \
      -e GITLAB_OMNIBUS_CONFIG="external_url '$URL'; nginx['listen_port'] = $PORT;
        puma['worker_processes'] = 0; sidekiq['concurrency'] = 8;
        prometheus_monitoring['enable'] = false; gitlab_kas['enable'] = false;
        registry['enable'] = false; gitlab_rails['usage_ping_enabled'] = false;
        gitlab_rails['gitlab_shell_ssh_port'] = 2222;
        gitlab_rails['initial_shared_runners_registration_token'] = nil" \
      "gitlab/gitlab-ce:$VERSION-ce.0" >/dev/null
  fi
}

# Whether jobs in the runner see directory $1. Comparing inodes also finds a directory that was
# deleted or renamed and built again: the container keeps the old one until it restarts.
runner_sees() {
  [ "$($DOCKER exec "$NAME-runner" stat -c %i /seikika/bin)" = "$(stat -c %i -- "$1")" ]
}

# Keep an existing runner only if its jobs run the binaries in $1; otherwise remove it. Errexit is
# off here (the caller tests the result), so failures exit by themselves.
keep_runner() {
  local runner=$NAME-runner source
  source=$($DOCKER inspect -f '{{range .Mounts}}{{if eq .Destination "/seikika/bin"}}{{.Source}}{{end}}{{end}}' "$runner" 2>/dev/null) || return 1
  if [ "$source" = "$1" ]; then
    $DOCKER start "$runner" >/dev/null || exit 1
    runner_sees "$1" && return 0
    $DOCKER restart "$runner" >/dev/null || exit 1
    runner_sees "$1" && return 0
  fi
  echo "replacing $runner: its jobs run the binaries in $source, not $1" >&2
  $DOCKER rm -f -v "$runner" >/dev/null || exit 1
  return 1
}

# Remove the records of earlier harness runners, which GitLab keeps when their container is gone.
forget_runners() {
  local ids id
  ids=$(api -sf "$URL/api/v4/runners/all?per_page=100" | python3 -c '
import json, sys
print(*(r["id"] for r in json.load(sys.stdin) if r["description"] == "seikika-harness"))')
  for id in $ids; do
    api -sf -X DELETE "$URL/api/v4/runners/$id" >/dev/null
  done
}

up() {
  local bin
  bin=$(cd "${SEIKIKA_BIN_DIR:-target/debug}" && pwd -P)
  [ -x "$bin/seikika" ] || echo "no seikika in $bin: jobs that run it will fail" >&2
  start
  echo "waiting for GitLab at $URL" >&2
  for _ in $(seq 1 120); do
    code=$(curl -s -o /dev/null -w '%{http_code}' "$URL/users/sign_in" || true)
    [ "$code" = 200 ] && break
    sleep 5
  done
  [ "$code" = 200 ] || {
    echo "GitLab did not answer at $URL. See: $DOCKER logs $NAME" >&2
    exit 1
  }
  if ! ready; then
    printf '%s\n' "$ROOT_TOKEN" | $DOCKER exec -i "$NAME" gitlab-rails runner "
      u = User.find_by_username('root')
      t = u.personal_access_tokens.find_by(name: 'seikika-harness') ||
          u.personal_access_tokens.new(name: 'seikika-harness', scopes: %w[api sudo admin_mode],
                                       expires_at: 360.days.from_now)
      t.set_token(STDIN.readline.chomp); t.save!
      u.password = SecureRandom.hex(32); u.save!
      ApplicationSetting.current.update!(signup_enabled: false, allow_local_requests_from_web_hooks_and_services: true)
    " >&2
  fi
  ready || {
    echo "the root token does not work" >&2
    exit 1
  }
  if ! keep_runner "$bin"; then
    forget_runners
    created=$(api -sf -X POST "$URL/api/v4/user/runners" \
      --data runner_type=instance_type --data run_untagged=true --data description=seikika-harness)
    RUNNER_TOKEN=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["token"])' <<<"$created")
    $DOCKER run -d --name "$NAME-runner" --network host -v "$bin:/seikika/bin:ro" \
      "gitlab/gitlab-runner:ubuntu-v$VERSION" >/dev/null
    printf '%s\n' "$RUNNER_TOKEN" | $DOCKER exec -i "$NAME-runner" sh -c 'read -r CI_SERVER_TOKEN; export CI_SERVER_TOKEN; exec gitlab-runner register "$@"' sh --non-interactive --url "$URL" \
      --executor shell --name seikika-harness \
      --env PATH=/seikika/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin >&2
    $DOCKER exec "$NAME-runner" sed -i 's/^concurrent = .*/concurrent = 4/' /etc/gitlab-runner/config.toml
  fi
  local tmp
  tmp=$(mktemp "$STATE/env.XXXXXXXX")
  printf 'GITLAB_URL=%s\nGITLAB_ROOT_TOKEN=%s\nGITLAB_CONTAINER=%s\n' "$URL" "$ROOT_TOKEN" "$NAME" >"$tmp"
  mv -fT -- "$tmp" "$ENVFILE"
  touch "$STATE/credential-v2"
  realpath -- "$ENVFILE"
}

case "${1:-}" in
  start)
    private_state
    start
    ;;
  up)
    private_state
    up
    ;;
  env)
    private_state
    [[ -f $ENVFILE && -f $STATE/credential-v2 ]]
    [[ $(sed -n 's/^GITLAB_URL=//p' "$ENVFILE") == "$URL" ]]
    [[ $(sed -n 's/^GITLAB_ROOT_TOKEN=//p' "$ENVFILE") == "$ROOT_TOKEN" ]]
    [[ $(sed -n 's/^GITLAB_CONTAINER=//p' "$ENVFILE") == "$NAME" ]]
    ready
    realpath -- "$ENVFILE"
    ;;
  down)
    private_state
    containers=$($DOCKER ps -a --format '{{.Names}}')
    for container in "$NAME-runner" "$NAME"; do
      if grep -Fxq -- "$container" <<<"$containers"; then
        $DOCKER rm -f -v "$container" >/dev/null
      fi
    done
    rm -f -- "$ENVFILE" "$STATE/credential-v2"
    ;;
  *)
    echo "usage: $0 start|up|env|down" >&2
    exit 2
    ;;
esac
