#!/usr/bin/env bash
# A throwaway Kubernetes cluster of three nodes in Docker, for rehearse.py. It needs no account, and
# its nodes pull nothing: `load` copies images from the local Docker into every node.
#
#   cluster.sh up            start it and write its kubeconfig
#   cluster.sh load IMAGE…   make local images available to the pods
#   cluster.sh kill NODE     stop a node as a power failure would (server, agent1 or agent2)
#   cluster.sh start NODE    start that node again
#   cluster.sh down          remove everything
set -euo pipefail

VERSION=${K3S_VERSION:-v1.34.1-k3s1}
WORK=${DEPLOYMENT_WORK:-/var/tmp/seikika-deployment}
NET=seikika-deployment
NODES=(server agent1 agent2)
name() { echo "$NET-$1"; }

# Nested containers cannot always lower a process's OOM score, which Kubernetes asks for. This
# wrapper asks for 0 instead. It changes which process the kernel kills first, and nothing else.
# runc copies itself through the directory it is in, so that directory is mounted, not the file.
wrap_runc() {
  cat >"$WORK/runc/runc" <<'RUNC'
#!/bin/sh
bundle=
previous=
for argument in "$@"; do
  [ "$previous" = --bundle ] && bundle=$argument
  previous=$argument
done
[ -n "$bundle" ] && sed -i 's/"oomScoreAdj":-[0-9]*/"oomScoreAdj":0/' "$bundle/config.json"
exec /usr/local/sbin/runc.real "$@"
RUNC
  chmod 755 "$WORK/runc/runc"
}

# Images come from `load` only, so a node must not delete one that no pod uses at the moment.
node() { # NAME, then what k3s should run
  local node=$1
  shift
  docker run --detach --name "$(name "$node")" --hostname "$node" --network "$NET" --privileged \
    --tmpfs /run --tmpfs /var/run --volume /var/lib/rancher/k3s --volume /var/lib/kubelet \
    --volume "$WORK/runc/runc:/bin/runc:ro" --volume "$WORK/runc:/usr/local/sbin:ro" \
    --volume "$WORK/images:/var/lib/rancher/k3s/agent/images:ro" \
    --env K3S_TOKEN=practice-only "${PORTS[@]}" "rancher/k3s:$VERSION" "$@" \
    --kubelet-arg=eviction-hard=imagefs.available\<1%,nodefs.available\<1% \
    --kubelet-arg=image-gc-high-threshold=100 --kubelet-arg=fail-cgroupv1=false >/dev/null
}

up() {
  mkdir -p "$WORK/images" "$WORK/runc"
  wrap_runc
  docker pull --quiet "rancher/k3s:$VERSION" >/dev/null
  docker create --name "$NET-copy" "rancher/k3s:$VERSION" >/dev/null
  docker cp --quiet "$NET-copy:/bin/runc" "$WORK/runc/runc.real"
  docker rm "$NET-copy" >/dev/null
  if [[ ! -s $WORK/images/k3s.tar ]]; then
    local images
    mapfile -t images < <(curl -fsSL \
      "https://github.com/k3s-io/k3s/releases/download/${VERSION/-k3s/%2Bk3s}/k3s-images.txt" |
      sed 's#^docker.io/##')
    printf '%s\n' "${images[@]}" | xargs -P4 -n1 docker pull --quiet >/dev/null
    docker save "${images[@]}" -o "$WORK/images/k3s.tar"
  fi
  docker network inspect "$NET" >/dev/null 2>&1 || docker network create "$NET" >/dev/null
  # The entry point stays on the node that rehearse.py never takes away.
  cat >"$WORK/traefik.yaml" <<'YAML'
apiVersion: helm.cattle.io/v1
kind: HelmChartConfig
metadata: {name: traefik, namespace: kube-system}
spec: {valuesContent: 'nodeSelector: {kubernetes.io/hostname: server}'}
YAML
  PORTS=(--volume "$WORK/traefik.yaml:/var/lib/rancher/k3s/server/manifests/traefik-node.yaml:ro"
    --publish 127.0.0.1:6443:6443 --publish 127.0.0.1:8443:443 --publish 127.0.0.1:8081:80)
  node server server --tls-san 127.0.0.1 --node-name server
  PORTS=()
  node agent1 agent --server "https://$(name server):6443" --node-name agent1
  node agent2 agent --server "https://$(name server):6443" --node-name agent2
  until docker exec "$(name server)" test -s /etc/rancher/k3s/k3s.yaml 2>/dev/null; do sleep 1; done
  docker exec "$(name server)" cat /etc/rancher/k3s/k3s.yaml >"$WORK/kubeconfig"
  chmod 600 "$WORK/kubeconfig"
  export KUBECONFIG=$WORK/kubeconfig
  for _ in $(seq 90); do
    [[ $(kubectl get nodes --no-headers 2>/dev/null | grep -cw Ready) == 3 ]] && break
    sleep 1
  done
  kubectl wait --for=condition=Ready node --all --timeout=30s
  # k3s installs its ingress controller last, so then everything else runs too.
  for _ in $(seq 120); do
    kubectl -n kube-system rollout status deployment/traefik --timeout=1s >/dev/null 2>&1 && break
    sleep 1
  done
  kubectl -n kube-system rollout status deployment/traefik --timeout=1s
  echo "export KUBECONFIG=$WORK/kubeconfig"
}

load() {
  local n
  for n in "${NODES[@]}"; do
    docker save "$@" | docker exec -i "$(name "$n")" ctr -n k8s.io images import - >/dev/null &
  done
  wait
}

case ${1-} in
  up) up ;;
  load)
    shift
    load "$@"
    ;;
  kill) docker kill "$(name "$2")" >/dev/null ;;
  start) docker start "$(name "$2")" >/dev/null ;;
  down)
    for n in "${NODES[@]}"; do docker rm --force --volumes "$(name "$n")" >/dev/null 2>&1 || true; done
    docker network rm "$NET" >/dev/null 2>&1 || true
    ;;
  *)
    sed -n '2,10s/^# \{0,1\}//p' "$0"; exit 2
    ;;
esac
