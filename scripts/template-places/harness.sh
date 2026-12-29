#!/usr/bin/env bash
# The places that Backstage templates change besides GitHub and GitLab, for places.test.mjs: a real
# Gitea, a real Kubernetes API server and a real Argo CD, each in a container.
#
# The cluster has no node, and Argo CD's server and repository server run beside it. That is enough
# to create objects and applications. Nothing is deployed from them.
#   scripts/template-places/harness.sh up      start them, and write their addresses and tokens
#   scripts/template-places/harness.sh env     print the path of that file
#   scripts/template-places/harness.sh down    remove them
#   scripts/template-places/harness.sh test    start them, run the tests and remove them
set -euo pipefail

GITEA=gitea/gitea:1.25
K3S=rancher/k3s:v1.34.1-k3s1
# The newest release that Docker Hub has. Argo CD publishes later ones to quay.io.
ARGOCD_VERSION=v2.6.15
ARGOCD=argoproj/argocd:$ARGOCD_VERSION
VALKEY=valkey/valkey:8.1-alpine
state=${XDG_STATE_HOME:-$HOME/.local/state}/seikika/template-places
names=(seikika-places-gitea seikika-places-k3s seikika-places-valkey seikika-places-argocd-repo seikika-places-argocd)

run() {
  local name=$1
  shift
  docker run -d --name "$name" --network host "$@" >/dev/null
}

wait_for() {
  local what=$1
  shift
  for _ in $(seq 120); do
    if "$@" >/dev/null 2>&1; then return; fi
    sleep 1
  done
  echo "$what did not start" >&2
  return 1
}

kubectl() { docker exec -i seikika-places-k3s kubectl "$@"; }
gitea() { docker exec -u git seikika-places-gitea gitea "$@"; }

# A service account that may do everything, and its token.
account() {
  kubectl create serviceaccount "$2" -n "$1" >/dev/null
  kubectl create clusterrolebinding "$2" --clusterrole=cluster-admin --serviceaccount="$1:$2" >/dev/null
  kubectl create token "$2" -n "$1" --duration=24h
}

up() {
  down
  mkdir -p "$state"
  chmod 700 "$state"

  run seikika-places-gitea -e GITEA__security__INSTALL_LOCK=true -e GITEA__database__DB_TYPE=sqlite3 \
    -e GITEA__server__HTTP_ADDR=127.0.0.1 -e GITEA__server__HTTP_PORT=3300 -e GITEA__server__DISABLE_SSH=true \
    -e GITEA__server__ROOT_URL=http://127.0.0.1:3300/ "$GITEA"
  run seikika-places-k3s --privileged "$K3S" server --disable-agent --https-listen-port 6450 \
    --bind-address 127.0.0.1 --disable traefik,servicelb,metrics-server,local-storage,coredns
  run seikika-places-valkey "$VALKEY" valkey-server --port 6390 --bind 127.0.0.1

  wait_for Gitea curl -sf http://127.0.0.1:3300/api/v1/version
  gitea admin user create --admin --username root --email root@example.com --random-password --must-change-password=false >/dev/null
  local gitea_token
  gitea_token=$(gitea admin user generate-access-token --username root --token-name admin --scopes all --raw)

  wait_for Kubernetes kubectl get namespace default
  docker exec seikika-places-k3s cat /var/lib/rancher/k3s/server/tls/server-ca.crt >"$state/ca.pem"

  local crd
  for crd in application appproject; do
    curl -fsSL --retry 5 --retry-all-errors -o "$state/$crd.yaml" \
      "https://raw.githubusercontent.com/argoproj/argo-cd/$ARGOCD_VERSION/manifests/crds/$crd-crd.yaml"
    kubectl create -f - <"$state/$crd.yaml" >/dev/null
  done
  kubectl create namespace argocd >/dev/null
  kubectl apply -n argocd -f - >/dev/null <<'YAML'
apiVersion: v1
kind: ConfigMap
metadata: {name: argocd-cm, labels: {app.kubernetes.io/part-of: argocd}}
data: {accounts.seikika: apiKey, accounts.reader: apiKey}
---
apiVersion: v1
kind: ConfigMap
metadata: {name: argocd-rbac-cm, labels: {app.kubernetes.io/part-of: argocd}}
data:
  policy.csv: |
    p, seikika, applications, *, */*, allow
    p, seikika, projects, *, *, allow
    p, reader, applications, get, */*, allow
---
apiVersion: v1
kind: Secret
metadata: {name: argocd-secret, labels: {app.kubernetes.io/part-of: argocd}}
---
apiVersion: v1
kind: ConfigMap
metadata: {name: argocd-gpg-keys-cm, labels: {app.kubernetes.io/part-of: argocd}}
---
apiVersion: v1
kind: ConfigMap
metadata: {name: argocd-ssh-known-hosts-cm, labels: {app.kubernetes.io/part-of: argocd}}
---
apiVersion: v1
kind: ConfigMap
metadata: {name: argocd-tls-certs-cm, labels: {app.kubernetes.io/part-of: argocd}}
YAML
  # What a pod in the cluster gets, for Argo CD to find the cluster as it does there.
  local pod=$state/pod
  mkdir -p "$pod"
  account argocd argocd >"$pod/token"
  cp "$state/ca.pem" "$pod/ca.crt"
  echo -n argocd >"$pod/namespace"
  # Argo CD has a user of its own in its container. "$state" stays closed to other people.
  chmod -R a+rX "$pod"
  local cluster=(-v "$pod:/var/run/secrets/kubernetes.io/serviceaccount:ro"
    -e KUBERNETES_SERVICE_HOST=127.0.0.1 -e KUBERNETES_SERVICE_PORT=6450)
  run seikika-places-argocd-repo "$ARGOCD" argocd-repo-server --redis 127.0.0.1:6390 --port 8481 --metrics-port 8482 \
    --disable-tls
  run seikika-places-argocd "${cluster[@]}" "$ARGOCD" argocd-server --namespace argocd \
    --insecure --port 8480 --metrics-port 8483 --redis 127.0.0.1:6390 --repo-server 127.0.0.1:8481 --repo-server-plaintext
  wait_for "Argo CD" curl -sf http://127.0.0.1:8480/healthz
  local password argocd_token reader_token
  password=$(kubectl get secret -n argocd argocd-initial-admin-secret -o 'go-template={{.data.password | base64decode}}')
  local cli=(docker exec -e HOME=/tmp seikika-places-argocd argocd --server 127.0.0.1:8480 --plaintext)
  "${cli[@]}" login 127.0.0.1:8480 --username admin --password "$password" >/dev/null
  argocd_token=$("${cli[@]}" account generate-token --account seikika)
  reader_token=$("${cli[@]}" account generate-token --account reader)

  local cluster_token
  cluster_token=$(account default seikika)

  (
    umask 077
    cat >"$state/env" <<ENV
GITEA_URL=http://127.0.0.1:3300
GITEA_TOKEN=$gitea_token
KUBERNETES_URL=https://127.0.0.1:6450
KUBERNETES_CA=$state/ca.pem
KUBERNETES_TOKEN=$cluster_token
ARGOCD_URL=http://127.0.0.1:8480
ARGOCD_TOKEN=$argocd_token
ARGOCD_READER_TOKEN=$reader_token
ENV
  )
  echo "$state/env"
}

down() {
  docker rm -fv "${names[@]}" >/dev/null 2>&1 || true
  rm -rf "$state"
}

case ${1:-} in
  up) up ;;
  env) echo "$state/env" ;;
  down) down ;;
  test)
    trap down EXIT
    up >/dev/null
    node --test "$(dirname "$0")/places.test.mjs"
    ;;
  *)
    sed -n '2,11p' "$0" >&2
    exit 2
    ;;
esac
