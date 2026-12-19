#!/usr/bin/env bash
# Install CI's third-party tools from their releases, SHA-256-pinned, instead of compiling them
# with `go install` on every run (D90: reuse released artifacts). Linux x86_64 only, like CI.
# Usage: scripts/ci-tools.sh <bin-dir> <tool>...
#   (tools: openfga actionlint vale fga scorecard staticcheck osv-scanner rustsec-osv shellcheck shfmt bats zizmor opa mise ocr oras registry crane)
# For the site report preview (pages.yml pins), prefer scripts/regen-site-report.sh, which
# installs actionlint from here plus zizmor==1.32.0, then runs doctor + report.
#
# A tool already installed into <bin-dir> from the same pin is kept: <bin-dir>/.ci-tools/<tool>
# records the URL and SHA-256 (or commit) it came from, and a call skips a tool whose record
# matches. Delete that file, or the whole <bin-dir>, to install it again.
set -euo pipefail
dir=$1
shift
mkdir -p "$dir/.ci-tools"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
current() { # true when $tool was installed into $dir from $url and $sha
  [[ -f "$dir/.ci-tools/$tool" && "$(<"$dir/.ci-tools/$tool")" == "$url $sha" ]] || return 1
  echo "kept $tool from $url"
}
fetch() { # member [strip]: install $tool from the archive at $url
  curl -fsSL --connect-timeout 15 --retry 3 -o "$tmp/$tool.tgz" "$url"
  echo "$sha  $tmp/$tool.tgz" | sha256sum -c - >/dev/null
  tar -xzf "$tmp/$tool.tgz" -C "$dir" --strip-components="${2:-0}" "$1"
  echo "installed $tool from $url"
}
for tool in "$@"; do
  case "$tool" in
    openfga)
      url=https://github.com/openfga/openfga/releases/download/v1.22.1/openfga_1.22.1_linux_amd64.tar.gz
      sha=80d2d4b582762c02dc86b1246f7f6f54d6854259727b36e5b5c43ba90792814a
      current && continue
      fetch openfga
      ;;
    zizmor)
      url=https://github.com/zizmorcore/zizmor/releases/download/v1.32.0/zizmor-x86_64-unknown-linux-gnu.tar.gz
      sha=bb110cc765eca9cd7efb2e284a956be5974c60027b0970f16397d86208a9957b
      current && continue
      fetch zizmor
      ;;
    vale)
      url=https://github.com/vale-cli/vale/releases/download/v3.32.0/vale_3.32.0_Linux_64-bit.tar.gz
      sha=2ef171fe912ba94b3d0c41460920140484704c78d5fcb21207b7279938124252
      current && continue
      fetch vale
      ;;
    actionlint)
      url=https://github.com/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_linux_amd64.tar.gz
      sha=8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8
      current && continue
      fetch actionlint
      ;;
    cargo-mutants)
      url=https://github.com/sourcefrog/cargo-mutants/releases/download/v27.1.0/cargo-mutants-x86_64-unknown-linux-gnu.tar.gz
      sha=dfe6dc37d0342c891d2829b5a695aa57c2d0edecef7e7d0399a30cc6e206411e
      current && continue
      fetch cargo-mutants
      ;;
    fga)
      url=https://github.com/openfga/cli/releases/download/v0.8.2/fga_0.8.2_linux_amd64.tar.gz
      sha=e48c4a73cf68031fe9fc0827f1462a9b2d6981e3d2e9b82f1e1c2e120c293443
      current && continue
      fetch fga
      ;;
    gofmt)
      url=https://go.dev/dl/go1.27.4.linux-amd64.tar.gz
      sha=7226736c2339719cda28fbf3a54d71aa63bcefe376e98cef00034268dab24840
      current && continue
      fetch go/bin/gofmt 2
      ;;
    scorecard)
      url=https://github.com/ossf/scorecard/releases/download/v5.7.0/scorecard_5.7.0_linux_amd64.tar.gz
      sha=3b08ec0a8681806c3e744ec9210742a502c7d66f06f25523b70f7128738235d3
      current && continue
      fetch scorecard
      ;;
    staticcheck)
      url=https://github.com/dominikh/go-tools/releases/download/2026.2.2/staticcheck_linux_amd64.tar.gz
      sha=14c081e0f0d05b5a4d4c53fd3d357d4a5af9d20501465fefc9024ee828d3aa5c
      current && continue
      fetch staticcheck/staticcheck 1
      ;;
    mise)
      # The version .github/actions/mise-tasks pins, for jobs outside GitHub Actions that run the
      # self-report: its maintainer-task-runner connector lists tasks with `mise tasks ls`.
      url=https://github.com/jdx/mise/releases/download/v2026.11.14/mise-v2026.11.14-linux-x64.tar.gz
      sha=42a3ff51c24b4315d679a07bbc598e299dda12fea0dfc0d6f90a543495834831
      current && continue
      fetch mise/bin/mise 2
      ;;
    oras | registry | crane)
      # The OCI package examples (examples/package-registries): ORAS to publish, CNCF Distribution
      # as the private registry, crane to build a plain image. Each digest is the one in the
      # release's own checksums file.
      case "$tool" in
        oras)
          url=https://github.com/oras-project/oras/releases/download/v1.3.0/oras_1.3.0_linux_amd64.tar.gz
          sha=6cdc692f929100feb08aa8de584d02f7bcc30ec7d88bc2adc2054d782db57c64
          ;;
        registry)
          url=https://github.com/distribution/distribution/releases/download/v3.0.0/registry_3.0.0_linux_amd64.tar.gz
          sha=61c9a2c0d5981a78482025b6b69728521fbc78506d68b223d4a2eb825de5ca3d
          ;;
        crane)
          url=https://github.com/google/go-containerregistry/releases/download/v0.20.6/go-containerregistry_Linux_x86_64.tar.gz
          sha=c1d593d01551f2c9a3df5ca0a0be4385a839bd9b86d4a76e18d7b17d16559127
          ;;
      esac
      current && continue
      fetch "$tool"
      ;;
    opa)
      url=https://github.com/open-policy-agent/opa/releases/download/v1.4.2/opa_linux_amd64_static
      sha=2c0ccdbbe0b8e2a5d12d9c42d92f1f34f494ffb32d1f3c4ddc36101be637d66f
      current && continue
      curl -fsSL --connect-timeout 15 --retry 3 -o "$tmp/opa" "$url"
      echo "$sha  $tmp/opa" | sha256sum -c - >/dev/null
      install -m 755 "$tmp/opa" "$dir/opa"
      ;;
    ocr)
      # Open Code Review, for the open-code-review package's coverage fitting. The release's
      # sha256sum.txt gives this digest; npm's @alibaba-group/open-code-review installs the same binary.
      url=https://github.com/alibaba/open-code-review/releases/download/v1.14.9/opencodereview-linux-amd64
      sha=0aa015188399050504beb5dff362f4ca1932e1a5fc3a035a98c8076a55130617
      current && continue
      curl -fsSL --connect-timeout 15 --retry 3 -o "$tmp/ocr" "$url"
      echo "$sha  $tmp/ocr" | sha256sum -c - >/dev/null
      install -m 755 "$tmp/ocr" "$dir/ocr"
      echo "installed ocr 1.14.9"
      ;;
    osv-scanner)
      url=https://github.com/google/osv-scanner/releases/download/v2.7.1/osv-scanner_linux_amd64
      sha=fb7dab19a8bd9bbe5c3189f09d4b7ee1820c9553a23bac202648a56efd2f6ee8
      current && continue
      curl -fsSL --connect-timeout 15 --retry 3 -o "$tmp/osv-scanner" "$url"
      echo "$sha  $tmp/osv-scanner" | sha256sum -c - >/dev/null
      install -m 755 "$tmp/osv-scanner" "$dir/osv-scanner"
      echo "installed osv-scanner 2.7.1"
      ;;
    shellcheck)
      url=https://github.com/koalaman/shellcheck/releases/download/v0.11.0/shellcheck-v0.11.0.linux.x86_64.tar.xz
      sha=8c3be12b05d5c177a04c29e3c78ce89ac86f1595681cab149b65b97c4e227198
      current && continue
      curl -fsSL --connect-timeout 15 --retry 3 -o "$tmp/shellcheck.tar.xz" "$url"
      echo "$sha  $tmp/shellcheck.tar.xz" | sha256sum -c -
      tar -xJf "$tmp/shellcheck.tar.xz" -C "$dir" --strip-components=1 shellcheck-v0.11.0/shellcheck
      ;;
    shfmt)
      url=https://github.com/mvdan/sh/releases/download/v3.12.0/shfmt_v3.12.0_linux_amd64
      sha=d9fbb2a9c33d13f47e7618cf362a914d029d02a6df124064fff04fd688a745ea
      current && continue
      # Some runner caches replay an expired GitHub asset redirect (HTTP 618).
      # Fetch a fresh redirect on failure; both paths must match the same pin.
      if ! curl -fsSL --connect-timeout 15 --retry 3 -o "$tmp/shfmt" "$url"; then
        curl -fsSL --connect-timeout 15 --retry 3 -o "$tmp/shfmt" "$url?fresh=$(date +%s)"
      fi
      echo "$sha  $tmp/shfmt" | sha256sum -c -
      install -m 755 "$tmp/shfmt" "$dir/shfmt"
      ;;
    bats)
      # The npm registry's release tarball: its bin, lib, libexec and install scripts match the
      # v1.12.0 tag file for file, and cloud sessions can reach it (codeload.github.com, which
      # serves the tag's archive, refuses them).
      url=https://registry.npmjs.org/bats/-/bats-1.12.0.tgz
      sha=cf310f0815f74826cfc1bdd9e8f82b975ae2fb8e861aebdb2d4119de40770a5a
      current && continue
      curl -fsSL --connect-timeout 15 --retry 3 -o "$tmp/bats.tgz" "$url"
      echo "$sha  $tmp/bats.tgz" | sha256sum -c -
      tar -xzf "$tmp/bats.tgz" -C "$tmp"
      "$tmp/package/install.sh" "$(cd "$dir" && pwd)/bats-core"
      ln -sfn bats-core/bin/bats "$dir/bats"
      ;;
    rustsec-osv)
      # RustSec's OSV export at one commit, as osv-scanner's offline crates.io database: point
      # OSV_SCANNER_LOCAL_DB_CACHE_DIRECTORY at <bin-dir>. The commit is the pin; findings change
      # only when it moves (D01M885GT32STM506V32XKPP37G).
      url=https://github.com/rustsec/advisory-db
      sha=944cab374a9b34d9607c8b64b5185a1e481125cb
      current && continue
      git init -q "$tmp/advisory-db"
      git -C "$tmp/advisory-db" fetch -q --depth 1 "$url" "$sha"
      git -C "$tmp/advisory-db" checkout -q FETCH_HEAD
      mkdir -p "$dir/osv-scalibr/crates.io"
      python3 - "$tmp/advisory-db/crates" "$dir/osv-scalibr/crates.io/all.zip" <<'EOF'
import pathlib, sys, zipfile
src, out = pathlib.Path(sys.argv[1]), sys.argv[2]
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    for f in sorted(src.glob("*.json")):
        z.write(f, f.name)
EOF
      echo "installed the RustSec OSV database at $sha"
      ;;
    *)
      echo "unknown tool $tool" >&2
      exit 2
      ;;
  esac
  echo "$url $sha" >"$dir/.ci-tools/$tool"
done
