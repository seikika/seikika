#!/usr/bin/env bash
# Install released seikika binaries (D90) instead of building from source: download the archives of
# seikika and the connectors this action runs for the runner's platform from a GitHub release,
# check each against its published SHA-256, and unpack them into $SEIKIKA_BIN.
# Usage: SEIKIKA_REPO=owner/repo SEIKIKA_VERSION=0.2.1 SEIKIKA_BIN=dir install.sh
# Public assets use their download URLs. Private repos fall back to `gh` or authenticated curl.
set -euo pipefail
: "${SEIKIKA_REPO:?}" "${SEIKIKA_VERSION:?}" "${SEIKIKA_BIN:?}"
SEIKIKA_VERSION="${SEIKIKA_VERSION#v}"
tag="v${SEIKIKA_VERSION}"
case "${RUNNER_OS:-$(uname -s)}-${RUNNER_ARCH:-$(uname -m)}" in
  Linux-X64 | Linux-x86_64) target=x86_64-unknown-linux-gnu ;;
  Linux-ARM64 | Linux-aarch64) target=aarch64-unknown-linux-gnu ;;
  macOS-ARM64 | Darwin-arm64) target=aarch64-apple-darwin ;;
  macOS-X64 | Darwin-x86_64) target=x86_64-apple-darwin ;;
  Windows-X64) target=x86_64-pc-windows-msvc ;;
  *)
    echo "seikika: no release build for ${RUNNER_OS:-?}-${RUNNER_ARCH:-?}" >&2
    exit 2
    ;;
esac
ext=tar.xz
[ "$target" = x86_64-pc-windows-msvc ] && ext=zip
base="https://github.com/${SEIKIKA_REPO}/releases/download/${tag}"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$SEIKIKA_BIN"
download() {
  local file="$1"
  # Public downloads do not consume the workflow token's API quota. Fetch the small checksum
  # first so a missing optional app never triggers a full archive download.
  if command -v curl >/dev/null 2>&1 &&
    curl -fsL --retry 3 -o "$work/$file.sha256" "$base/$file.sha256" &&
    curl -fsL --retry 3 -o "$work/$file" "$base/$file"; then
    return 0
  fi
  if command -v gh >/dev/null 2>&1; then
    gh release download "$tag" --repo "$SEIKIKA_REPO" --dir "$work" --pattern "$file" --pattern "$file.sha256" --clobber
  else
    local tok="${GH_TOKEN:-${GITHUB_TOKEN:-}}"
    if [ -z "$tok" ]; then
      echo "seikika: could not download $base/$file or its checksum" >&2
      return 1
    fi
    local auth=(-H "Authorization: Bearer ${tok}" -H "Accept: application/octet-stream")
    curl -fsSL --retry 3 "${auth[@]}" -o "$work/$file.sha256" "$base/$file.sha256" &&
      curl -fsSL --retry 3 "${auth[@]}" -o "$work/$file" "$base/$file"
  fi
}
# SEIKIKA_EXTRA names more released apps to install, such as seikika-dx; each must be in the release.
extra=()
for app in ${SEIKIKA_EXTRA:-}; do
  case "$app" in
    seikika-[a-z0-9-]*) extra+=("$app") ;;
    *)
      echo "seikika: $app is not a Seikika app" >&2
      exit 2
      ;;
  esac
done
# Releases through 0.16 shipped checkout measurements in the workspace connector.
measurements=()
case "$tag" in
  v0.[0-9].* | v0.1[0-6].*) ;;
  *) measurements=(seikika-file-facts seikika-data-facts seikika-npm-facts seikika-cargo-facts seikika-workflow-facts seikika-betterer seikika-storybook seikika-pnpm-expo) ;;
esac
for app in seikika-cli seikika-connector-workspace seikika-connector-assessments seikika-connector-federation \
  seikika-connector-runner "${measurements[@]}" seikika-meta-signals seikika-connector-tokei "${extra[@]}"; do
  case "$app:$tag" in
    # The standalone checkout connector shipped through 0.16.
    seikika-connector-workspace:v0.[0-9].* | seikika-connector-workspace:v0.1[0-6].*) ;;
    seikika-connector-workspace:*) continue ;;
    seikika-connector-tokei:v0.[0-5].*) continue ;;
  esac
  file="$app-$target.$ext"
  # Releases before these shipped have no archive for them. A CLI from such a release reads
  # assessments and child portals with seikika-connector-workspace, and only the meta-scoring
  # package misses seikika-meta-signals.
  if [ "$app" = seikika-meta-signals ] || [ "$app" = seikika-connector-assessments ] ||
    [ "$app" = seikika-connector-federation ]; then
    download "$file" 2>/dev/null || {
      echo "seikika: $tag has no $app; skipped" >&2
      continue
    }
  else
    download "$file"
  fi
  want=$(cut -d' ' -f1 "$work/$file.sha256")
  got=$(sha256sum "$work/$file" | cut -d' ' -f1)
  [ "$want" = "$got" ] || {
    echo "seikika: checksum mismatch for $file" >&2
    exit 2
  }
  if [ "$ext" = zip ]; then unzip -q -o "$work/$file" -d "$work"; else tar -xJf "$work/$file" -C "$work"; fi
  find "$work/$app-$target" -maxdepth 1 -type f \( -name 'seikika*' \) -exec cp {} "$SEIKIKA_BIN/" \;
done
chmod +x "$SEIKIKA_BIN"/seikika* 2>/dev/null || true
echo "seikika ${SEIKIKA_VERSION} ($target) from $base"
