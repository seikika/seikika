#!/usr/bin/env bash
# One test machine: a container for the agent, and PostgreSQL, a sign-in provider and a browser in its network.
#   run.sh up RUN backstage|seikika files|plain
#   run.sh finish RUN      stop the logs, grade, and keep the evidence in results/runs
#   run.sh down RUN        remove the machine; its files stay
# $SB (default /srv/j) is laid out as README.md "Prepare" says. $CATALOG names the catalog's directory in it.
set -euo pipefail
step=$1 run=$2
here=$(cd "$(dirname "$0")" && pwd)
SB=${SB:-/srv/j}
export SB
dir=$SB/runs/$run
NODE_PATH=$(npm root -g)
export NODE_PATH
inside() { nsenter -t "$(docker inspect -f '{{.State.Pid}}' "bench-$run")" -n "$@"; }
# The process of the agents' runtime, which started this script.
runtime() {
  local pid=$$
  while [ "$pid" -gt 1 ]; do
    case $(tr '\0' ' ' <"/proc/$pid/cmdline") in *claude-code*/claude\ *) echo "$pid" && return ;; esac
    pid=$(awk '/PPid/ {print $2}' "/proc/$pid/status")
  done
  echo "no agent runtime above this script" >&2
  return 1
}
case $step in
  up)
    product=$3 start=$4 catalog=$SB/${CATALOG:?}/out
    agents=${RUNTIME:-$(runtime)}
    [ ! -e "$dir" ] || { echo "$dir exists" >&2 && exit 1; }
    [ "$(df --output=avail -BG "$SB" | tail -1 | tr -dc 0-9)" -ge 12 ] || { echo "under 12 GB of disk" >&2 && exit 1; }
    [ -n "${TOGETHER:-}" ] || [ -z "$(docker ps -q --filter name=bench-)" ] || { echo "another machine is up. TOGETHER=1 allows it for controls" >&2 && exit 1; }
    mkdir -p "$dir/work"
    cp -r "$catalog/$start" "$dir/catalog"
    cp "$catalog/$start.truth.json" "$dir/truth.json"
    cp "$catalog/users.json" "$dir/users.json"
    if [ "$start" = files ]; then cp "$catalog/files.edit.json" "$dir/edit.json"; else cp "$catalog/plain.teams.json" "$dir/work/teams.json"; fi
    echo "$product $start" >"$dir/kind"
    python3 "$here/prompts.py" "$run" "$product" "$start" >"$dir/prompt.md"
    proxy=http://172.17.0.1:3128 # forward.mjs, which hands on to this host's network proxy
    settings=(-e "HTTPS_PROXY=$proxy" -e "https_proxy=$proxy" -e "YARN_HTTPS_PROXY=$proxy" -e "npm_config_https_proxy=$proxy"
      -e NO_PROXY=localhost,127.0.0.1 -e no_proxy=localhost,127.0.0.1)
    [ "$product" != seikika ] || settings+=(-e SEIKIKA_RELEASES_URL=http://127.0.0.1:8097)
    docker run -d --init --name "bench-$run" --memory 6g "${settings[@]}" -v "$SB/src/$product:/source:ro" \
      -v "$SB/downloads/$product:/downloads:ro" -v "$dir/catalog:/repos" -v "$dir/work:/work" -w /work jbench:1 sleep infinity >/dev/null
    net=(--network "container:bench-$run")
    docker run -d --name "pg-$run" "${net[@]}" -e POSTGRES_PASSWORD=portal postgres:16 -c listen_addresses=127.0.0.1 >/dev/null
    docker run -d --name "idp-$run" "${net[@]}" -v "$here:/h:ro" -v "$dir/users.json:/users.json:ro" node:24-trixie \
      node /h/idp.mjs 9000 /users.json >/dev/null
    [ "$product" != seikika ] || docker run -d --name "rel-$run" "${net[@]}" -v "$here/../../setup-ab-4/harness:/h:ro" \
      -v "$SB/releases:/rel:ro" jbench:1 python3 /h/mirror.py 8097 /rel >/dev/null
    inside setsid nohup node "$here/browser.cjs" "$dir/browser.pid" >"$dir/browser.log" 2>&1 </dev/null &
    ready() {
      docker exec "pg-$run" pg_isready -qh 127.0.0.1 &&
        inside curl -sfo /dev/null --noproxy '*' http://127.0.0.1:9000/.well-known/openid-configuration &&
        inside curl -so /dev/null --noproxy '*' http://127.0.0.1:9001/ready &&
        docker exec "bench-$run" curl -sfo /dev/null https://registry.npmjs.org/react
    }
    for _ in $(seq 60); do ready && break || sleep 1; done
    ready || { echo "the machine is not ready" >&2 && exit 1; }
    setsid nohup docker events --filter "container=bench-$run" --filter event=exec_create \
      --format '{{.Time}} {{.Action}}' >"$dir/commands.log" 2>/dev/null </dev/null &
    echo $! >"$dir/logs.pid"
    setsid nohup python3 "$here/../../setup-ab-4/harness/hostlog.py" "$dir/host.jsonl" "$agents" >/dev/null 2>&1 </dev/null &
    echo $! >>"$dir/logs.pid"
    echo "$run is up"
    ;;
  finish)
    # shellcheck disable=SC2046 # one process ID per line
    kill $(cat "$dir/logs.pid") 2>/dev/null || true
    kept=$here/../results/runs
    mkdir -p "$kept"
    cp "$dir/commands.log" "$kept/$run.commands.log"
    grep -v 'harness/run.sh' "$dir/host.jsonl" >"$kept/$run.host.jsonl" || true
    inside python3 "$here/grade.py" "$run" | tee "$kept/$run.grade.json"
    jq -r '.command | select(startswith("docker exec") | not) | "HOST? " + .[0:200]' "$kept/$run.host.jsonl"
    ;;
  down)
    # shellcheck disable=SC2046 # one process ID per line
    kill $(cat "$dir/logs.pid") 2>/dev/null || true
    docker rm -fv "bench-$run" "pg-$run" "idp-$run" "rel-$run" >/dev/null 2>&1 || true
    # The browser helper leads a process group of its own, with its browser in it.
    [ ! -e "$dir/browser.pid" ] || kill -KILL -- "-$(cat "$dir/browser.pid")" 2>/dev/null || true
    rm -f "$dir/browser.pid"
    find "$dir/work" -name node_modules -prune -exec rm -rf {} +
    ;;
esac
