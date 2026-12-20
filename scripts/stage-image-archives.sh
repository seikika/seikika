#!/usr/bin/env bash
# Stage the checksummed cargo-dist archives for the Seikika image.
set -euo pipefail

archives=${1:?usage: stage-image-archives.sh ARCHIVE_DIR IMAGE_DIR [RELEASE_TAG]}
image=${2:?specify the image context}
tag=${3-}

# Releases through 0.16 shipped checkout measurements in the workspace connector.
measurements=()
case "$tag" in
  v0.[0-9].* | v0.1[0-6].*) ;;
  *) measurements=(seikika-file-facts seikika-data-facts seikika-npm-facts seikika-cargo-facts seikika-workflow-facts seikika-betterer seikika-storybook seikika-pnpm-expo) ;;
esac
mkdir -p "$archives"
for pair in amd64:x86_64 arm64:aarch64; do
  arch=${pair%%:*}
  target=${pair##*:}-unknown-linux-gnu
  mkdir -p "$image/bin/$arch"
  for binary in seikika seikika-connector-github seikika-connector-git-files seikika-connector-runner "${measurements[@]}" seikika-connector-workspace \
    seikika-connector-assessments seikika-connector-federation seikika-connector-scim seikika-meta-signals seikika-connector-tokei \
    seikika-dx; do
    case "$binary:$tag" in
      # The standalone checkout connector shipped through 0.16.
      seikika-connector-workspace:v0.[0-9].* | seikika-connector-workspace:v0.1[0-6].*) ;;
      seikika-connector-workspace:*) continue ;;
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
