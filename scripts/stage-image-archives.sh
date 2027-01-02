#!/usr/bin/env bash
# Use Bash, tar and a checksum utility. An omitted image directory exits 2 unless listing
# archives. Success exits 0. Other failures exit nonzero.
# Stage the checksummed cargo-dist archives for the Seikika image.
#   stage-image-archives.sh ARCHIVE_DIR IMAGE_DIR [RELEASE_TAG]
#   stage-image-archives.sh --list "" [RELEASE_TAG]    only name the image's programs
set -euo pipefail

archives=${1:?usage: stage-image-archives.sh ARCHIVE_DIR IMAGE_DIR [RELEASE_TAG]}
image=${2-}
if [[ $archives != --list && -z $image ]]; then
  echo "specify the image context" >&2
  exit 2
fi
tag=${3-}

# Releases through 0.16 shipped checkout measurements in the workspace connector.
checkout=seikika-facts
case "$tag" in
  v0.[0-9].* | v0.1[0-6].*) checkout=seikika-connector-workspace ;;
esac
# Every program a portal can name with `builtin:`, so that a portal that runs on a machine also runs
# in a container. tests/shell/image.bats compares this list with what the release builds.
programs=(
  seikika "$checkout" seikika-dx seikika-meta-signals
  seikika-connector-{assessments,federation,git-files,github,runner,scim,tokei}
)
# Images of releases through 0.19 were published without these.
case "$tag" in
  v0.[0-9].* | v0.1[0-9].*) ;;
  *)
    programs+=(
      seikika-connector-{argocd,backstage,cloudflare,gitlab,grafana,http,kubernetes,port,singer}
      seikika-surface-{backstage,port}
    )
    ;;
esac
if [[ $archives == --list ]]; then
  printf '%s\n' "${programs[@]}"
  exit
fi
mkdir -p "$archives"
for pair in amd64:x86_64 arm64:aarch64; do
  arch=${pair%%:*}
  target=${pair##*:}-unknown-linux-gnu
  mkdir -p "$image/bin/$arch"
  for binary in "${programs[@]}"; do
    case "$binary:$tag" in
      seikika-connector-tokei:v0.[0-5].* | seikika-meta-signals:v0.[0-5].*) continue ;;
      # The DX proxy is released after 0.7.0.
      seikika-dx:v0.[0-6].* | seikika-dx:v0.7.0) continue ;;
      # Releases up to 0.6.0 read assessments and child portals with seikika-connector-workspace.
      seikika-connector-assessments:v0.[0-5].* | seikika-connector-federation:v0.[0-5].*) continue ;;
      seikika-connector-assessments:v0.6.0 | seikika-connector-federation:v0.6.0) continue ;;
    esac
    app=$binary
    if [[ $binary == seikika ]]; then
      app=seikika-cli
    fi
    stem=$app-$target
    archive=$stem.tar.xz
    if [[ -n $tag ]]; then
      gh release download --repo "${GITHUB_REPOSITORY:?set GITHUB_REPOSITORY}" \
        --dir "$archives" --pattern "$archive" --pattern "$archive.sha256" --clobber -- "$tag"
    fi
    (
      cd "$archives"
      digest=$(awk 'NR == 1 {print $1}' "$archive.sha256")
      [[ $digest =~ ^[[:xdigit:]]{64}$ ]] || {
        echo "Invalid checksum in $archive.sha256" >&2
        exit 1
      }
      printf '%s  %s\n' "$digest" "$archive" | sha256sum -c -
      tar -xJf "$archive"
    )
    install -m 0755 "$archives/$stem/$binary" "$image/bin/$arch/$binary"
  done
done
