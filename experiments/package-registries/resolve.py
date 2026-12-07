#!/usr/bin/env python3
"""Prototype resolver: fetch a Seikika standards package from an npm or OCI registry.

This is the consumer side of the experiment (README.md, tier 1). It uses only the Python standard
library, to show what the `seikika` binary would have to do itself: speak the npm registry and OCI
distribution HTTP APIs, authenticate with the credentials those ecosystems already store, verify
the transport's digest, unpack safely, and check the transport-independent content hash that
`seikika install` already pins for git packages in `seikika.lock`.

Specs:
  npm:@scope/name@RANGE                    registry and token from an .npmrc (scope mapping)
  oci://HOST[:PORT]/REPO:TAG-OR-RANGE      credentials from $DOCKER_CONFIG/config.json
  oci://HOST[:PORT]/REPO@sha256:DIGEST
  github:OWNER/REPO[/SUBDIR]@VERSION        with --mirror oci://HOST[:PORT]: fetch the git
                                           package's bytes from an OCI mirror (D89 §4.4 item 2)

Usage:
  resolve.py fetch SPEC --into DIR [--lock FILE] [--frozen] [--npmrc FILE] [--mirror URL]
  resolve.py hash DIR
  resolve.py referrers oci://HOST/REPO@sha256:DIGEST
"""

from __future__ import annotations

import argparse
import base64
import gzip
import hashlib
import io
import json
import os
import re
import shutil
import sys
import tarfile
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

ARTIFACT_TYPE = "application/vnd.seikika.package.v0"
LAYER_TYPE = "application/vnd.seikika.package.layer.v0.tar+gzip"
MANIFEST_TYPES = ", ".join(
    [
        "application/vnd.oci.image.manifest.v1+json",
        "application/vnd.oci.image.index.v1+json",
    ]
)
CONTENT_HASH_ANNOTATION = "com.seikika.package.content-hash"


class ResolveError(Exception):
    pass


# --- content hash: the same algorithm as seikika_model::package::content_hash -------------------


def content_hash(root: Path, exclude: tuple[str, ...] = ()) -> str:
    """SHA-256 over sorted relative paths and contents, skipping `.git`, as seikika.lock pins.

    Rust sorts `PathBuf`s component by component, so the sort key is the tuple of parts, not the
    string ('a/x' sorts before 'a-b/x'). `exclude` drops top-level wrapper files (npm's
    package.json) to compare a registry copy with its git source.
    """
    files = []
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d != ".git"]
        for f in filenames:
            if f == ".git":
                continue
            rel = Path(dirpath, f).relative_to(root)
            if rel.as_posix() in exclude:
                continue
            files.append(rel)
    files.sort(key=lambda p: tuple(s.encode() for s in p.parts))
    h = hashlib.sha256()
    for rel in files:
        h.update(rel.as_posix().encode())
        h.update(b"\0")
        h.update((root / rel).read_bytes())
    return h.hexdigest()


# --- semver: enough of npm's range grammar for the experiment -----------------------------------

SEMVER = re.compile(
    r"^v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$"
)


def parse_version(v: str):
    m = SEMVER.match(v)
    if not m:
        return None
    major, minor, patch, pre = m.groups()
    # A release sorts after its prereleases.
    return (int(major), int(minor), int(patch), (1, "") if pre is None else (0, pre))


def is_range(ref: str) -> bool:
    return (
        ref in ("*", "latest")
        or ref[:1] in ("^", "~")
        or ".x" in ref
        or ref.endswith(".*")
    )


def satisfies(version: str, rng: str) -> bool:
    v = parse_version(version)
    if v is None or v[3][0] == 0:  # no prereleases from a range
        return False
    if rng in ("*", "latest", "x"):
        return True
    if rng[:1] in "^~":
        base = parse_version(rng[1:])
        if base is None:
            return False
        if v[:3] < base[:3]:
            return False
        if rng[0] == "~":
            return v[:2] == base[:2]
        if base[0] > 0:
            return v[0] == base[0]
        if base[1] > 0:
            return v[:2] == base[:2]
        return v[:3] == base[:3]
    parts = rng.replace(".*", ".x").split(".")
    want = [p for p in parts if p not in ("x", "X")]
    return [str(n) for n in v[: len(want)]] == want


def pick(versions: list[str], rng: str) -> str:
    if not is_range(rng):
        if rng not in versions:
            raise ResolveError(
                f"version {rng} not found (have {', '.join(versions) or 'none'})"
            )
        return rng
    ok = [v for v in versions if satisfies(v, rng)]
    if not ok:
        raise ResolveError(
            f"no version satisfies {rng} (have {', '.join(versions) or 'none'})"
        )
    return max(ok, key=parse_version)


# --- HTTP ----------------------------------------------------------------------------------------


class SameHostAuth(urllib.request.HTTPRedirectHandler):
    """Follow redirects, but drop credentials when one leaves the host.

    Hosted registries redirect blob reads to object storage on another host (GHCR does), and
    urllib would otherwise forward the registry's Authorization header there.
    """

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        new = super().redirect_request(req, fp, code, msg, headers, newurl)
        if new is not None and not same_host(req.full_url, newurl):
            new.remove_header("Authorization")
        return new


OPENER = urllib.request.build_opener(SameHostAuth)


def same_host(a: str, b: str) -> bool:
    pa, pb = urllib.parse.urlsplit(a), urllib.parse.urlsplit(b)
    return (pa.scheme, pa.netloc) == (pb.scheme, pb.netloc)


def http(
    url: str, headers: dict[str, str] | None = None
) -> tuple[bytes, dict[str, str]]:
    req = urllib.request.Request(url, headers=headers or {})
    with OPENER.open(req, timeout=30) as r:
        return r.read(), {k.lower(): v for k, v in r.headers.items()}


# --- safe unpacking ------------------------------------------------------------------------------


def unpack(archive: bytes, into: Path, strip: str = "") -> int:
    """Unpack regular files only; refuse links, devices and paths that leave `into`."""
    if into.exists():
        shutil.rmtree(into)
    into.mkdir(parents=True)
    n = 0
    with tarfile.open(fileobj=io.BytesIO(archive), mode="r:*") as tar:
        for m in tar.getmembers():
            name = m.name
            if strip:
                if not name.startswith(strip):
                    raise ResolveError(f"archive entry {name!r} is outside {strip!r}")
                name = name[len(strip) :]
            if m.isdir() or not name:
                continue
            if not m.isfile():
                raise ResolveError(f"archive entry {m.name!r} is not a regular file")
            dest = (into / name).resolve()
            if not dest.is_relative_to(into.resolve()):
                raise ResolveError(
                    f"archive entry {m.name!r} escapes the package directory"
                )
            dest.parent.mkdir(parents=True, exist_ok=True)
            src = tar.extractfile(m)
            dest.write_bytes(src.read() if src else b"")
            n += 1
    return n


# --- npm -----------------------------------------------------------------------------------------


def read_npmrc(path: Path | None) -> dict[str, str]:
    conf: dict[str, str] = {}
    if path and path.is_file():
        for line in path.read_text().splitlines():
            line = line.strip()
            if line and not line.startswith(("#", ";")) and "=" in line:
                k, v = line.split("=", 1)
                conf[k.strip()] = os.path.expandvars(v.strip())
    return conf


def npm_registry_and_token(name: str, conf: dict[str, str]) -> tuple[str, str | None]:
    scope = name.split("/")[0] if name.startswith("@") else ""
    registry = (
        conf.get(f"{scope}:registry")
        or conf.get("registry")
        or "https://registry.npmjs.org/"
    )
    registry = registry.rstrip("/") + "/"
    # npm matches `//host/path/:_authToken` against the registry URL without its scheme.
    nerf = "//" + registry.split("://", 1)[1]
    return registry, conf.get(f"{nerf}:_authToken")


def fetch_npm(spec: str, into: Path, npmrc: Path | None) -> dict:
    body = spec[len("npm:") :]
    at = body.rfind("@")
    name, rng = (body[:at], body[at + 1 :]) if at > 0 else (body, "latest")
    registry, token = npm_registry_and_token(name, read_npmrc(npmrc))
    headers = {"Accept": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    packument, _ = http(registry + urllib.parse.quote(name, safe="@"), headers)
    doc = json.loads(packument)
    tags = doc.get("dist-tags", {})
    version = (
        tags.get(rng) if rng in tags else pick(sorted(doc.get("versions", {})), rng)
    )
    meta = doc["versions"][version]
    dist = meta["dist"]
    # npm sends the token only to the registry it belongs to; a packument can name any host.
    tarball_headers = headers if same_host(registry, dist["tarball"]) else {}
    tarball, _ = http(dist["tarball"], tarball_headers)
    algo, b64 = dist["integrity"].split("-", 1)
    got = base64.b64encode(hashlib.new(algo, tarball).digest()).decode()
    if got != b64:
        raise ResolveError(
            f"{spec}: tarball {algo} {got} doesn't match the registry's {b64}"
        )
    files = unpack(tarball, into, strip="package/")
    return {
        "transport": "npm",
        "registry": registry,
        "name": name,
        "version": version,
        "integrity": dist["integrity"],
        "archiveBytes": len(tarball),
        "files": files,
        # Lifecycle scripts never run here; `npm install` would run them.
        "lifecycleScripts": sorted(meta.get("scripts", {})),
    }


# --- OCI -----------------------------------------------------------------------------------------


def parse_oci(ref: str) -> tuple[str, str, str]:
    """`oci://host/repo:tag` or `oci://host/repo@sha256:…` → (host, repo, reference)."""
    rest = ref[len("oci://") :]
    host, _, path = rest.partition("/")
    if "@" in path:
        repo, _, reference = path.partition("@")
    else:
        repo, _, reference = path.rpartition(":")
        if not repo:
            repo, reference = path, "latest"
    return host, repo, reference


def docker_auth(host: str) -> str | None:
    """Base64 user:password for `host` from $DOCKER_CONFIG/config.json, as `oras login` writes."""
    conf = (
        Path(os.environ.get("DOCKER_CONFIG", Path.home() / ".docker")) / "config.json"
    )
    if not conf.is_file():
        return None
    entry = json.loads(conf.read_text()).get("auths", {}).get(host, {})
    return entry.get("auth")


class Oci:
    """A minimal OCI distribution client: Basic auth, or the Bearer token challenge."""

    def __init__(self, host: str, plain_http: bool = True):
        self.base = f"{'http' if plain_http else 'https'}://{host}/v2/"
        self.host = host
        self.auth: str | None = None

    def get(self, path: str, accept: str | None = None) -> tuple[bytes, dict[str, str]]:
        headers = {"Accept": accept} if accept else {}
        if self.auth:
            headers["Authorization"] = self.auth
        try:
            return http(self.base + path, headers)
        except urllib.error.HTTPError as e:
            if e.code != 401 or self.auth:
                raise
            self.auth = self.challenge(e.headers.get("WWW-Authenticate", ""), path)
            if not self.auth:
                raise
            headers["Authorization"] = self.auth
            return http(self.base + path, headers)

    def challenge(self, header: str, path: str) -> str | None:
        basic = docker_auth(self.host)
        if header.lower().startswith("basic"):
            return f"Basic {basic}" if basic else None
        if header.lower().startswith("bearer"):
            # Not exercised by the local registry (htpasswd is Basic); GHCR, Harbor and Docker
            # Hub answer this way. Untested here.
            params = dict(re.findall(r'(\w+)="([^"]*)"', header))
            repo = path.split("/manifests/")[0].split("/blobs/")[0].split("/tags/")[0]
            q = urllib.parse.urlencode(
                {
                    "service": params.get("service", ""),
                    "scope": f"repository:{repo}:pull",
                }
            )
            h = {"Authorization": f"Basic {basic}"} if basic else {}
            body, _ = http(f"{params['realm']}?{q}", h)
            tok = json.loads(body)
            return f"Bearer {tok.get('token') or tok.get('access_token')}"
        return None

    def tags(self, repo: str) -> list[str]:
        body, _ = self.get(f"{repo}/tags/list")
        return json.loads(body).get("tags") or []

    def manifest(self, repo: str, reference: str) -> tuple[dict, str]:
        body, headers = self.get(f"{repo}/manifests/{reference}", MANIFEST_TYPES)
        digest = "sha256:" + hashlib.sha256(body).hexdigest()
        if reference.startswith("sha256:") and digest != reference:
            raise ResolveError(
                f"manifest {digest} doesn't match the requested {reference}"
            )
        if headers.get("docker-content-digest", digest) != digest:
            raise ResolveError(
                "registry's Docker-Content-Digest doesn't match the manifest body"
            )
        return json.loads(body), digest

    def blob(self, repo: str, digest: str) -> bytes:
        body, _ = self.get(f"{repo}/blobs/{digest}")
        got = "sha256:" + hashlib.sha256(body).hexdigest()
        if got != digest:
            raise ResolveError(f"blob {got} doesn't match its descriptor {digest}")
        return body

    def referrers(self, repo: str, digest: str) -> tuple[list[dict], str]:
        """Referrers of `digest`, through the referrers API (OCI distribution 1.1) or, where the
        registry lacks it (CNCF Distribution 3.0), the fallback tag `sha256-<hex>`."""
        index = "application/vnd.oci.image.index.v1+json"
        try:
            body, _ = self.get(f"{repo}/referrers/{digest}", index)
            return json.loads(body).get("manifests") or [], "referrers-api"
        except urllib.error.HTTPError as e:
            if e.code != 404:
                raise
        try:
            body, _ = self.get(f"{repo}/manifests/{digest.replace(':', '-')}", index)
        except urllib.error.HTTPError as e:
            if e.code == 404:
                return [], "none"
            raise
        return json.loads(body).get("manifests") or [], "referrers-tag"


def fetch_oci(ref: str, into: Path) -> dict:
    host, repo, reference = parse_oci(ref)
    oci = Oci(host)
    if is_range(reference):
        reference = pick(oci.tags(repo), reference)
    manifest, digest = oci.manifest(repo, reference)
    if manifest.get("artifactType") != ARTIFACT_TYPE:
        raise ResolveError(
            f"{ref}: artifactType {manifest.get('artifactType')!r}, not a package"
        )
    layers = [
        layer
        for layer in manifest.get("layers", [])
        if layer["mediaType"] == LAYER_TYPE
    ]
    if len(layers) != 1:
        raise ResolveError(
            f"{ref}: expected one {LAYER_TYPE} layer, found {len(layers)}"
        )
    archive = oci.blob(repo, layers[0]["digest"])
    files = unpack(
        gzip.decompress(archive) if archive[:2] == b"\x1f\x8b" else archive, into
    )
    annotations = manifest.get("annotations", {})
    return {
        "transport": "oci",
        "registry": host,
        "repository": repo,
        "version": annotations.get("org.opencontainers.image.version", reference),
        "manifestDigest": digest,
        "layerDigest": layers[0]["digest"],
        "archiveBytes": len(archive),
        "files": files,
        "annotatedContentHash": annotations.get(CONTENT_HASH_ANNOTATION),
    }


def mirror_ref(spec: str, mirror: str) -> str:
    """`github:owner/repo/sub@1.2.0` → `oci://MIRROR/owner/repo/sub:1.2.0` (a naming convention)."""
    body = spec[len("github:") :]
    path, _, version = body.rpartition("@")
    return f"{mirror.rstrip('/')}/{path.lower()}:{version.lstrip('v')}"


# --- lock ----------------------------------------------------------------------------------------


def check_lock(
    lock_file: Path | None, spec: str, got: str, frozen: bool, record: dict
) -> str:
    if lock_file is None:
        return "unpinned"
    lock = (
        json.loads(lock_file.read_text()) if lock_file.is_file() else {"packages": {}}
    )
    pinned = lock.setdefault("packages", {}).get(spec)
    pinned_hash = pinned.get("contentHash") if isinstance(pinned, dict) else pinned
    if pinned_hash is None:
        if frozen:
            raise ResolveError(f"{spec}: not pinned in {lock_file} (--frozen)")
        # The prototype lock records what each transport needs to refetch by digest.
        lock["packages"][spec] = {"contentHash": got} | {
            k: record[k]
            for k in ("transport", "version", "integrity", "manifestDigest")
            if k in record
        }
        lock_file.write_text(json.dumps(lock, indent=2, sort_keys=True) + "\n")
        return "pinned"
    if pinned_hash != got:
        raise ResolveError(
            f"{spec}: content {got} doesn't match {lock_file.name} ({pinned_hash})"
        )
    return "verified"


def fetch(
    spec: str,
    into: Path,
    lock: Path | None,
    frozen: bool,
    npmrc: Path | None,
    mirror: str | None,
) -> dict:
    start = time.perf_counter()
    if spec.startswith("npm:"):
        record = fetch_npm(spec, into, npmrc)
    elif spec.startswith("oci://"):
        record = fetch_oci(spec, into)
    elif spec.startswith("github:") and mirror:
        record = fetch_oci(mirror_ref(spec, mirror), into) | {"mirrorOf": spec}
    else:
        raise ResolveError(
            f"{spec}: not an npm: or oci:// spec (git specs need --mirror)"
        )
    record["seconds"] = round(time.perf_counter() - start, 3)
    record["contentHash"] = content_hash(into)
    wrapper = into / "package.json"
    if record["transport"] == "npm" and "seikika" in json.loads(wrapper.read_text()):
        # The package.json npm requires is transport packaging, not package content: drop it so
        # the pin is the same one git and OCI produce. (A package whose git source has its own
        # package.json would need a declared file list instead; see README.md, gaps.)
        record["contentHashRaw"] = record["contentHash"]
        record["contentHash"] = content_hash(into, exclude=("package.json",))
    want = record.get("annotatedContentHash")
    if want and want != record["contentHash"]:
        raise ResolveError(
            f"{spec}: content {record['contentHash']} doesn't match its annotation"
        )
    record["lock"] = check_lock(lock, spec, record["contentHash"], frozen, record)
    return record


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    f = sub.add_parser("fetch")
    f.add_argument("spec")
    f.add_argument("--into", type=Path, required=True)
    f.add_argument("--lock", type=Path)
    f.add_argument("--frozen", action="store_true")
    f.add_argument("--npmrc", type=Path, default=Path.home() / ".npmrc")
    f.add_argument("--mirror")
    h = sub.add_parser("hash")
    h.add_argument("dir", type=Path)
    r = sub.add_parser("referrers")
    r.add_argument("ref")
    a = ap.parse_args()
    try:
        if a.cmd == "hash":
            print(content_hash(a.dir))
        elif a.cmd == "referrers":
            host, repo, digest = parse_oci(a.ref)
            refs, via = Oci(host).referrers(repo, digest)
            print(json.dumps({"via": via, "manifests": refs}, indent=2))
        else:
            print(
                json.dumps(
                    fetch(a.spec, a.into, a.lock, a.frozen, a.npmrc, a.mirror), indent=2
                )
            )
    except (ResolveError, urllib.error.URLError, KeyError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
