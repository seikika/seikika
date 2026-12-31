#!/usr/bin/env bash
# Install CI's third-party tools from their releases, SHA-256-pinned, instead of compiling them
# with `go install` on every run (D90: reuse released artifacts). Linux x86_64 only, like CI.
# Usage: scripts/ci-tools.sh <bin-dir> <tool>...
#   (tools: openfga actionlint vale fga scorecard staticcheck osv-scanner rustsec-osv shellcheck shfmt bats zizmor opa promtool mise ocr oras registry crane)
# For the site report preview (pages.yml pins), prefer scripts/regen-site-report.sh, which
# installs actionlint from here plus zizmor==1.32.0, then runs doctor + report.
#
# A tool already installed into <bin-dir> from the same pin is kept: <bin-dir>/.ci-tools/<tool>
# records the URL and SHA-256 (or commit) it came from, and a call skips a tool whose record
# matches. Delete that file, or the whole <bin-dir>, to install it again.
#
# A tool that cannot be installed (a blocked host, a digest that differs) does not stop the others:
# stderr names it with its URL, and the exit status is 1 once every other tool was tried. A copy this
# script installed from an earlier pin is removed, so a stale version cannot pass for the pinned one.
# An unknown tool name ends the run with status 2.
set -euo pipefail
dir=$1
shift
mkdir -p "$dir/.ci-tools"
# In <bin-dir>, so that moving an unpacked file into place is a rename, never a partial copy. A
# single-file download is copied by `install`, which makes it executable only once it is complete.
tmp=$(mktemp -d "$dir/.ci-tools/tmp.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
current() { # true when $tool was installed into $dir from $url and $sha
  [[ -f "$dir/.ci-tools/$tool" && "$(<"$dir/.ci-tools/$tool")" == "$url $sha" ]] || return 1
  echo "kept $tool from $url"
}
unpack() { # archive member strip: a failed extraction leaves nothing in $dir
  mkdir "$tmp/$tool.d"
  tar -xf "$1" -C "$tmp/$tool.d" --strip-components="$3" "$2"
  mv -fT -- "$tmp/$tool.d/${2##*/}" "$dir/${2##*/}"
}
fetch() { # member [strip]: install $tool from the archive at $url
  curl -fsSL --connect-timeout 15 --retry 3 --retry-all-errors -o "$tmp/$tool.tgz" "$url"
  echo "$sha  $tmp/$tool.tgz" | sha256sum -c - >/dev/null
  unpack "$tmp/$tool.tgz" "$1" "${2:-0}"
  echo "installed $tool from $url"
}
# Say which tool failed, and drop the copy an earlier pin left (only one this script recorded).
not_installed() {
  echo "ci-tools: cannot install $tool from $url" >&2
  [[ -f "$dir/.ci-tools/$tool" ]] || return 0
  rm -f -- "$dir/.ci-tools/$tool" "$dir/$tool"
  [[ $tool != rustsec-osv ]] || rm -f -- "$dir/osv-scalibr/crates.io/all.zip"
}
# Install one tool, or keep it. It runs in a subshell, so a failure ends this tool alone.
install_tool() {
  tool=$1
  url="no URL"
  trap '[[ $? -eq 0 ]] || not_installed' EXIT
  case "$tool" in
    openfga)
      url=https://github.com/openfga/openfga/releases/download/v1.23.1/openfga_1.23.1_linux_amd64.tar.gz
      sha=57a3d933d4b1545279b5a5503acc72a45de90a68f915745b8a4e27d4f7f97545
      current && return
      fetch openfga
      ;;
    zizmor)
      url=https://github.com/zizmorcore/zizmor/releases/download/v1.32.0/zizmor-x86_64-unknown-linux-gnu.tar.gz
      sha=bb110cc765eca9cd7efb2e284a956be5974c60027b0970f16397d86208a9957b
      current && return
      fetch zizmor
      ;;
    vale)
      url=https://github.com/vale-cli/vale/releases/download/v3.32.0/vale_3.32.0_Linux_64-bit.tar.gz
      sha=2ef171fe912ba94b3d0c41460920140484704c78d5fcb21207b7279938124252
      current && return
      fetch vale
      ;;
    actionlint)
      url=https://github.com/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_linux_amd64.tar.gz
      sha=8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8
      current && return
      fetch actionlint
      ;;
    cargo-mutants)
      url=https://github.com/sourcefrog/cargo-mutants/releases/download/v27.1.0/cargo-mutants-x86_64-unknown-linux-gnu.tar.gz
      sha=dfe6dc37d0342c891d2829b5a695aa57c2d0edecef7e7d0399a30cc6e206411e
      current && return
      fetch cargo-mutants
      ;;
    fga)
      url=https://github.com/openfga/cli/releases/download/v0.8.2/fga_0.8.2_linux_amd64.tar.gz
      sha=e48c4a73cf68031fe9fc0827f1462a9b2d6981e3d2e9b82f1e1c2e120c293443
      current && return
      fetch fga
      ;;
    gofmt)
      # The archive the go command itself downloads for GOTOOLCHAIN. go.dev refuses cloud sessions.
      url=https://proxy.golang.org/golang.org/toolchain/@v/v0.0.1-go1.27.4.linux-amd64.zip
      sha=7ecd542f86ccbbb5017de33ac529872bc48c71f4edb658d63a18d2206f482b9b
      current && return
      curl -fsSL --connect-timeout 15 --retry 3 --retry-all-errors -o "$tmp/gofmt.zip" "$url"
      echo "$sha  $tmp/gofmt.zip" | sha256sum -c - >/dev/null
      # Python reads the zip, as for rustsec-osv: not every runner image has unzip.
      python3 -I - "$tmp/gofmt.zip" "$tmp/gofmt" <<'EOF'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as archive, open(sys.argv[2], "wb") as out:
    member = next(n for n in archive.namelist() if n.endswith("/bin/gofmt"))
    out.write(archive.read(member))
EOF
      install -m 755 "$tmp/gofmt" "$dir/gofmt"
      echo "installed gofmt from $url"
      ;;
    scorecard)
      url=https://github.com/ossf/scorecard/releases/download/v5.7.0/scorecard_5.7.0_linux_amd64.tar.gz
      sha=3b08ec0a8681806c3e744ec9210742a502c7d66f06f25523b70f7128738235d3
      current && return
      fetch scorecard
      ;;
    staticcheck)
      url=https://github.com/dominikh/go-tools/releases/download/2026.2.2/staticcheck_linux_amd64.tar.gz
      sha=14c081e0f0d05b5a4d4c53fd3d357d4a5af9d20501465fefc9024ee828d3aa5c
      current && return
      fetch staticcheck/staticcheck 1
      ;;
    mise)
      # The version .github/actions/mise-tasks pins, for jobs outside GitHub Actions that run the
      # self-report: its maintainer-task-runner connector lists tasks with `mise tasks ls`.
      url=https://github.com/jdx/mise/releases/download/v2026.11.14/mise-v2026.11.14-linux-x64.tar.gz
      sha=42a3ff51c24b4315d679a07bbc598e299dda12fea0dfc0d6f90a543495834831
      current && return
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
      current && return
      fetch "$tool"
      ;;
    opa)
      url=https://github.com/open-policy-agent/opa/releases/download/v1.4.2/opa_linux_amd64_static
      sha=2c0ccdbbe0b8e2a5d12d9c42d92f1f34f494ffb32d1f3c4ddc36101be637d66f
      current && return
      curl -fsSL --connect-timeout 15 --retry 3 --retry-all-errors -o "$tmp/opa" "$url"
      echo "$sha  $tmp/opa" | sha256sum -c - >/dev/null
      install -T -m 755 "$tmp/opa" "$dir/opa"
      ;;
    promtool)
      # Prometheus's own checker, for the alert rules in ops/alerts.
      url=https://github.com/prometheus/prometheus/releases/download/v3.17.0/prometheus-3.17.0.linux-amd64.tar.gz
      sha=9a73a05033c76ccec9dba2285eabdd897d347186908fa79417356f915fdb9427
      current && return
      fetch "prometheus-3.17.0.linux-amd64/promtool" 1
      ;;
    ocr)
      # Open Code Review, for the open-code-review package's coverage fitting. The release's
      # sha256sum.txt gives this digest; npm's @alibaba-group/open-code-review installs the same binary.
      url=https://github.com/alibaba/open-code-review/releases/download/v1.14.9/opencodereview-linux-amd64
      sha=0aa015188399050504beb5dff362f4ca1932e1a5fc3a035a98c8076a55130617
      current && return
      curl -fsSL --connect-timeout 15 --retry 3 --retry-all-errors -o "$tmp/ocr" "$url"
      echo "$sha  $tmp/ocr" | sha256sum -c - >/dev/null
      install -T -m 755 "$tmp/ocr" "$dir/ocr"
      echo "installed ocr 1.14.9"
      ;;
    osv-scanner)
      url=https://github.com/google/osv-scanner/releases/download/v2.7.1/osv-scanner_linux_amd64
      sha=fb7dab19a8bd9bbe5c3189f09d4b7ee1820c9553a23bac202648a56efd2f6ee8
      current && return
      curl -fsSL --connect-timeout 15 --retry 3 --retry-all-errors -o "$tmp/osv-scanner" "$url"
      echo "$sha  $tmp/osv-scanner" | sha256sum -c - >/dev/null
      install -T -m 755 "$tmp/osv-scanner" "$dir/osv-scanner"
      echo "installed osv-scanner 2.7.1"
      ;;
    shellcheck)
      url=https://github.com/koalaman/shellcheck/releases/download/v0.11.0/shellcheck-v0.11.0.linux.x86_64.tar.xz
      sha=8c3be12b05d5c177a04c29e3c78ce89ac86f1595681cab149b65b97c4e227198
      current && return
      curl -fsSL --connect-timeout 15 --retry 3 --retry-all-errors -o "$tmp/shellcheck.tar.xz" "$url"
      echo "$sha  $tmp/shellcheck.tar.xz" | sha256sum -c -
      unpack "$tmp/shellcheck.tar.xz" shellcheck-v0.11.0/shellcheck 1
      ;;
    shfmt)
      url=https://github.com/mvdan/sh/releases/download/v3.12.0/shfmt_v3.12.0_linux_amd64
      sha=d9fbb2a9c33d13f47e7618cf362a914d029d02a6df124064fff04fd688a745ea
      current && return
      # Some runner caches replay an expired GitHub asset redirect (HTTP 618).
      # Fetch a fresh redirect on failure; both paths must match the same pin.
      if ! curl -fsSL --connect-timeout 15 --retry 3 --retry-all-errors -o "$tmp/shfmt" "$url"; then
        curl -fsSL --connect-timeout 15 --retry 3 --retry-all-errors -o "$tmp/shfmt" "$url?fresh=$(date +%s)"
      fi
      echo "$sha  $tmp/shfmt" | sha256sum -c -
      install -T -m 755 "$tmp/shfmt" "$dir/shfmt"
      ;;
    bats)
      # The npm registry's release tarball: its bin, lib, libexec and install scripts match the
      # v1.12.0 tag file for file, and cloud sessions can reach it (codeload.github.com, which
      # serves the tag's archive, refuses them).
      url=https://registry.npmjs.org/bats/-/bats-1.12.0.tgz
      sha=cf310f0815f74826cfc1bdd9e8f82b975ae2fb8e861aebdb2d4119de40770a5a
      current && return
      curl -fsSL --connect-timeout 15 --retry 3 --retry-all-errors -o "$tmp/bats.tgz" "$url"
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
      current && return
      git init -q "$tmp/advisory-db"
      git -C "$tmp/advisory-db" fetch -q --depth 1 "$url" "$sha"
      git -C "$tmp/advisory-db" checkout -q FETCH_HEAD
      mkdir -p "$dir/osv-scalibr/crates.io"
      python3 - "$tmp/advisory-db/crates" "$tmp/all.zip" <<'EOF'
import pathlib, sys, zipfile
src, out = pathlib.Path(sys.argv[1]), sys.argv[2]
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    for f in sorted(src.glob("*.json")):
        z.write(f, f.name)
EOF
      mv -fT -- "$tmp/all.zip" "$dir/osv-scalibr/crates.io/all.zip"
      echo "installed the RustSec OSV database at $sha"
      ;;
    *)
      echo "unknown tool $tool" >&2
      trap - EXIT
      touch "$tmp/unknown"
      exit 2
      ;;
  esac
  echo "$url $sha" >"$dir/.ci-tools/$tool"
}
failed=()
for name in "$@"; do
  # Not `(…) || failed+=(…)`: Bash ignores errexit inside a command whose status is tested.
  set +e
  (
    set -e
    install_tool "$name"
  )
  status=$?
  set -e
  [[ ! -e "$tmp/unknown" ]] || exit 2
  [[ $status -eq 0 ]] || failed+=("$name")
done
if [[ ${#failed[@]} -gt 0 ]]; then
  echo "ci-tools: not installed: ${failed[*]}" >&2
  exit 1
fi
