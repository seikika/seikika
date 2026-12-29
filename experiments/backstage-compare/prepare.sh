#!/usr/bin/env bash
# Everything a round needs, from public releases, into $WORK: the Seikika release and its image, the
# Backstage app built as its Dockerfile does, and pinned tools. Writes $WORK/env.sh, which run.sh
# reads, and $WORK/versions.json, which goes with the results. Steps already done are kept, so a
# rerun only fetches what changed; delete $WORK for a clean start.
#
#   SEIKIKA_RELEASE=v0.18.0 ./prepare.sh
#
# Needs git, gh (REST only), curl, docker, go, psql and Postgres 16's initdb.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
SEIKIKA_RELEASE=${SEIKIKA_RELEASE:?set SEIKIKA_RELEASE to a published tag, such as v0.18.0}
CREATE_APP=${CREATE_APP:-0.9.5}       # @backstage/create-app; its backstage.json names the release
NODE_VERSION=${NODE_VERSION:-24.24.0} # the major the template's Dockerfile runs
OHA_VERSION=1.10.0
OSV_VERSION=2.2.4
SCM_BASE=buildpack-deps:bookworm-scm
WORK=${WORK:-/tmp/bc}
PG_BIN=${PG_BIN:-/usr/lib/postgresql/16/bin}
PG_PORT=${PG_PORT:-54350}
release=$WORK/seikika/$SEIKIKA_RELEASE
bs=$WORK/backstage/$CREATE_APP
mkdir -p "$WORK/tools" "$release" "$bs"

fetch() { curl -fsSL --retry 3 -o "$2.part" "$1" && mv "$2.part" "$2"; }

# --- Seikika: the release's Linux binaries, checksum-verified, and its image.
if [ ! -x "$release/bin/seikika" ]; then
  mkdir -p "$release/archives" "$release/unpacked" "$release/bin"
  id=$(gh api "repos/seikika/seikika/releases/tags/$SEIKIKA_RELEASE" --jq .id)
  for page in 1 2 3 4; do
    gh api "repos/seikika/seikika/releases/$id/assets?per_page=100&page=$page" --jq '.[]
      | select(.name | test("x86_64-unknown-linux-gnu.tar.xz$|^sha256.sum$")) | .browser_download_url'
  done | while read -r url; do fetch "$url" "$release/archives/${url##*/}"; done
  (cd "$release/archives" && sha256sum -c --ignore-missing --quiet sha256.sum)
  for archive in "$release"/archives/*.tar.xz; do tar -xJf "$archive" -C "$release/unpacked"; done
  find "$release/unpacked" -type f -perm -u+x -exec cp {} "$release/bin/" \;
fi
image=ghcr.io/seikika/seikika:${SEIKIKA_RELEASE#v}
image_source=published
if ! docker image inspect "$image" >/dev/null 2>&1 && ! docker pull -q "$image"; then
  # docs/RELEASING.md "Build a release image locally": the tagged Dockerfile over the same archives.
  image=seikika-local:${SEIKIKA_RELEASE#v}
  image_source="built locally from the release's Dockerfile and archives (the registry was unreachable)"
  context=$release/image
  rm -rf "$context" && mkdir -p "$context/bin/amd64"
  git -C "$root" show "$SEIKIKA_RELEASE:image/Dockerfile" >"$context/Dockerfile"
  git -C "$root" show "$SEIKIKA_RELEASE:scripts/stage-image-archives.sh" |
    sed -n '/for binary in/,/; do/p' | grep -oE 'seikika[a-z-]*|"\$checkout"' |
    sed 's/"$checkout"/seikika-facts/' | sort -u |
    while read -r name; do cp "$release/bin/$name" "$context/bin/amd64/"; done
  proxy=()
  if [ -n "${HTTPS_PROXY:-}" ]; then
    # Behind a TLS-inspecting proxy, as in a cloud session: no Debian mirror, so the packages the
    # Dockerfile installs with apt come from Docker's official bookworm image that carries them.
    image_source+=", on $SCM_BASE in place of debian:bookworm-slim plus apt"
    ca=${SSL_CERT_FILE:-$HOME/.ccr/ca-bundle.crt}
    proxy=(--network host --build-arg HTTPS_PROXY --secret "id=ca,src=$ca")
    docker pull -q "$SCM_BASE"
    python3 -I - "$context/Dockerfile" "$SCM_BASE" <<'PY'
import re, sys
path, base = sys.argv[1:]
text = open(path).read()
text, bases = re.subn(r"(?m)^FROM debian:bookworm-slim\S*", "FROM " + base, text)
text, apt = re.subn(r"RUN apt-get update(?:.*\\\n)+.*\n", "", text)
text, fga = re.subn(r"RUN set -eu;", "RUN --mount=type=secret,id=ca set -eu; "
                    "export CURL_CA_BUNDLE=/run/secrets/ca;", text)
if (bases, apt, fga) != (1, 1, 1):
    sys.exit(f"image/Dockerfile changed shape: {bases} bases, {apt} apt steps, {fga} OpenFGA steps")
open(path, "w").write(text)
PY
  fi
  docker build -q "${proxy[@]}" --build-arg TARGETARCH=amd64 -t "$image" "$context"
fi
# The OpenFGA the image carries, so the binary runs measure what ships.
if [ ! -x "$release/openfga" ]; then
  container=$(docker create "$image")
  docker cp -q "$container:/usr/local/bin/openfga" "$release/openfga"
  docker rm "$container" >/dev/null
fi

# --- Tools.
[ -x "$WORK/tools/oha" ] || fetch \
  "https://github.com/hatoo/oha/releases/download/v$OHA_VERSION/oha-linux-amd64" "$WORK/tools/oha"
[ -x "$WORK/tools/osv-scanner" ] || fetch \
  "https://github.com/google/osv-scanner/releases/download/v$OSV_VERSION/osv-scanner_linux_amd64" \
  "$WORK/tools/osv-scanner"
chmod +x "$WORK/tools/oha" "$WORK/tools/osv-scanner"
if [ ! -x "$WORK/node/bin/node" ]; then
  mkdir -p "$WORK/node"
  fetch "https://nodejs.org/dist/v$NODE_VERSION/node-v$NODE_VERSION-linux-x64.tar.xz" "$WORK/node.tar.xz"
  tar -xJf "$WORK/node.tar.xz" -C "$WORK/node" --strip-components 1
fi

# --- Backstage: create-app as generated, then the template's Dockerfile, step by step.
export PATH="$WORK/node/bin:$PATH" YARN_ENABLE_IMMUTABLE_INSTALLS=false
yarn() { node "$(ls "$bs"/app/.yarn/releases/yarn-*.cjs)" "$@"; }
if [ ! -d "$bs/app" ]; then
  (cd "$bs" && echo app | npx -y "@backstage/create-app@$CREATE_APP" --skip-install)
  cp -r "$bs/app" "$bs/src" # what an adopter keeps, before anything is installed
fi
if [ ! -f "$bs/app/packages/backend/dist/bundle.tar.gz" ]; then
  (cd "$bs/app" && yarn install && yarn tsc && yarn build:backend)
fi
if [ ! -f "$bs/prod/.complete" ]; then
  rm -rf "$bs/prod" && mkdir "$bs/prod"
  (
    cd "$bs/app"
    cp -r .yarn .yarnrc.yml backstage.json yarn.lock package.json examples app-config*.yaml "$bs/prod"
    cd "$bs/prod"
    tar -xzf "$bs/app/packages/backend/dist/skeleton.tar.gz"
    yarn workspaces focus --all --production
    tar -xzf "$bs/app/packages/backend/dist/bundle.tar.gz"
    touch .complete
  )
fi
backstage=$(sed -n 's/.*"version": "\(.*\)".*/\1/p' "$bs/app/backstage.json")
# The published release just before the one under test, for the one-release rollback. Some tags
# (e.g. v0.16.0) were never published; those are skipped by reading the releases list, not tags.
prev=$(gh api 'repos/seikika/seikika/releases?per_page=100' --jq '[.[].tag_name]' |
  python3 -I -c 'import json,sys;from functools import cmp_to_key
tags=json.load(sys.stdin); cur="'"$SEIKIKA_RELEASE"'".lstrip("v")
key=lambda t: list(map(int, t.lstrip("v").split(".")))
older=sorted((t for t in tags if key(t) < key("v"+cur)), key=key)
print(older[-1] if older else "")')
# The oldest published release whose starter the current binary still accepts, for upgrade lines.
oldest=v0.2.1
[ -d "$WORK/backstage/repo" ] || git clone -q --filter=blob:none --no-checkout \
  https://github.com/backstage/backstage "$WORK/backstage/repo"
git -C "$WORK/backstage/repo" fetch -q --tags origin

# --- Postgres 16, private to the benchmark: trust authentication on loopback only.
if ! "$PG_BIN/pg_isready" -q -h 127.0.0.1 -p "$PG_PORT"; then
  as_pg=()
  mkdir -p "$WORK/pg"
  if [ "$(id -u)" = 0 ]; then
    chown postgres "$WORK/pg"
    as_pg=(runuser -u postgres --)
  fi
  [ -f "$WORK/pg/data/PG_VERSION" ] ||
    "${as_pg[@]}" "$PG_BIN/initdb" -D "$WORK/pg/data" -U postgres -A trust >/dev/null
  "${as_pg[@]}" "$PG_BIN/pg_ctl" -D "$WORK/pg/data" -w -l "$WORK/pg/log" \
    -o "-p $PG_PORT -c listen_addresses=127.0.0.1 -c max_connections=300 -k $WORK/pg" start >/dev/null
fi

cat >"$WORK/env.sh" <<ENV
export WORK=$WORK BENCH_PG=postgres://postgres@127.0.0.1:$PG_PORT
export SEIKIKA_RELEASE=$SEIKIKA_RELEASE SEIKIKA=$release/bin/seikika SEIKIKA_IMAGE=$image
export SEIKIKA_OPENFGA_BIN=$release/openfga SEIKIKA_ARCHIVES=$release/archives
export OHA=$WORK/tools/oha OSV_SCANNER=$WORK/tools/osv-scanner
export NODE_HOME=$WORK/node NODE_BIN=$WORK/node/bin
export BACKSTAGE_RELEASE=v$backstage BS_SRC=$bs/src BS_APP=$bs/prod BS_REPO=$WORK/backstage/repo
export CATALOGS=$WORK/catalogs
export SEIKIKA_PREV=$prev SEIKIKA_OLDEST=$oldest
export BS_UPGRADE_FROM=v1.52.0
ENV
python3 - "$WORK/versions.json" <<PY
import json, sys
json.dump({
    "seikika": {"release": "$SEIKIKA_RELEASE",
                "commit": "$(git -C "$root" rev-parse --short "$SEIKIKA_RELEASE^{commit}")",
                "image": "$image", "imageId": "$(docker image inspect -f '{{.Id}}' "$image")",
                "imageSource": "$image_source",
                "openfga": "$("$release/openfga" version 2>&1 | grep -oE 'v[0-9]+\.[0-9]+\.[0-9]+' | head -1)"},
    "backstage": {"release": "v$backstage", "createApp": "$CREATE_APP", "node": "$NODE_VERSION"},
    "tools": {"oha": "$OHA_VERSION", "osvScanner": "$OSV_VERSION",
              "postgres": "$("$PG_BIN/postgres" -V | grep -oE '[0-9.]+' | head -1)"},
    "host": {"kernel": "$(uname -r)", "cpus": $(nproc),
             "cpu": "$(sed -n 's/^model name.*: //p' /proc/cpuinfo | head -1)",
             "memoryMb": $(($(sed -n 's/^MemTotal: *\([0-9]*\).*/\1/p' /proc/meminfo) / 1024))},
}, open(sys.argv[1], "w"), indent=2)
PY
cat "$WORK/versions.json"
echo "ready: $WORK/env.sh"
