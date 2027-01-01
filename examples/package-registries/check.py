#!/usr/bin/env python3
"""Publish a standards package every supported way and consume it every supported way.

The registries are local: a private CNCF Distribution registry behind a token service (the
Bearer challenge that GHCR, GitLab, Docker Hub, ACR and Harbor answer with) and an
anonymous one standing in for an internal mirror. Every command that touches a registry is the
command the README tells a person to run, with `--plain-http` because the registries are on
loopback. Each check prints `ok`, `FAIL` or `skip` with what it saw; the exit code is 1 when any
check failed.

Usage:
    python3 examples/package-registries/check.py [--seikika target/debug/seikika]
        [--package packages/file-size] [--json results.json]

Needs `registry`, `oras`, `crane` and `openssl` on PATH (scripts/ci-tools.sh installs the first
three at their pins). Docker is optional: the `docker buildx` path runs only when a daemon answers.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ARTIFACT_TYPE = "application/vnd.seikika.package.v0"
LAYER_TYPE = "application/vnd.seikika.package.layer.v0.tar+gzip"
SERVICE = "seikika-example-registry"
ISSUER = "seikika-example-token-service"
# Who may do what, as a registry's roles would say it: a publisher pushes, a reader only pulls.
USERS = {
    "publisher": ("publish-secret", {"pull", "push"}),
    "reader": ("read-secret", {"pull"}),
}


def b64url(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


class TokenService:
    """The registry token protocol: Basic credentials in, an Ed25519-signed JWT out.

    The registry trusts the key by its `kid` in a JWKS file. Scopes are granted when the user's
    role allows them, the same check a hosted registry makes against IAM or a robot account.
    """

    def __init__(self, work: Path):
        self.key = work / "token-key.pem"
        subprocess.run(
            ["openssl", "genpkey", "-algorithm", "ed25519", "-out", self.key],
            check=True,
        )
        der = subprocess.run(
            ["openssl", "pkey", "-in", self.key, "-pubout", "-outform", "DER"],
            check=True,
            capture_output=True,
        ).stdout
        self.kid = "example-key"
        self.jwks = work / "jwks.json"
        self.jwks.write_text(
            json.dumps(
                {
                    "keys": [
                        {
                            "kty": "OKP",
                            "crv": "Ed25519",
                            "kid": self.kid,
                            "x": b64url(der[-32:]),
                        }
                    ]
                }
            )
        )
        self.issued: list[dict] = []
        # Refresh tokens handed out for `access_type=offline`: what Docker saves as an
        # `identitytoken`, as it does for Azure Container Registry.
        self.refresh: dict[str, str] = {}

    def sign(self, claims: dict) -> str:
        head = b64url(
            json.dumps({"alg": "EdDSA", "typ": "JWT", "kid": self.kid}).encode()
        )
        body = b64url(json.dumps(claims).encode())
        # OpenSSL 3.0 signs Ed25519 in one shot, from a file and not from a pipe.
        with tempfile.NamedTemporaryFile(dir=self.key.parent) as f:
            f.write(f"{head}.{body}".encode())
            f.flush()
            sig = subprocess.run(
                [
                    "openssl",
                    "pkeyutl",
                    "-sign",
                    "-inkey",
                    self.key,
                    "-rawin",
                    "-in",
                    f.name,
                ],
                check=True,
                capture_output=True,
            ).stdout
        return f"{head}.{body}.{b64url(sig)}"

    def grant(self, authorization: str | None, query: dict) -> tuple[int, dict]:
        user = None
        if authorization and authorization.startswith("Basic "):
            name, _, password = (
                base64.b64decode(authorization[6:]).decode().partition(":")
            )
            if name in USERS and USERS[name][0] == password:
                user = name
            else:
                return 401, {"details": "incorrect username or password"}
        if query.get("service", [""])[0] != SERVICE:
            return 400, {"details": "unknown service"}
        access = []
        for scope in query.get("scope", []):
            kind, _, rest = scope.partition(":")
            name, _, actions = rest.rpartition(":")
            allowed = USERS[user][1] if user else set()
            granted = [a for a in actions.split(",") if a in allowed]
            access.append({"type": kind, "name": name, "actions": granted})
        now = int(time.time())
        claims = {
            "iss": ISSUER,
            "sub": user or "",
            "aud": SERVICE,
            "exp": now + 300,
            "nbf": now - 5,
            "iat": now,
            "jti": os.urandom(8).hex(),
            "access": access,
        }
        self.issued.append({"user": user, "access": access})
        self.last_user = user
        return 200, {"token": self.sign(claims), "expires_in": 300}

    def serve(self) -> int:
        service = self

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                # Docker's token client asks for a refresh token with `offline_token=true`.
                query = urllib.parse.parse_qs(urllib.parse.urlsplit(self.path).query)
                code, body = service.grant(self.headers.get("Authorization"), query)
                if (
                    code == 200
                    and query.get("offline_token") == ["true"]
                    and service.last_user
                ):
                    body["refresh_token"] = os.urandom(16).hex()
                    service.refresh[body["refresh_token"]] = service.last_user
                self.reply(code, body)

            def do_POST(self):
                # OAuth2 token requests, which containerd makes and Seikika makes with an
                # identity token: the password grant (with `access_type=offline`, a refresh
                # token too) and the refresh grant.
                size = int(self.headers.get("Content-Length") or 0)
                form = urllib.parse.parse_qs(self.rfile.read(size).decode())
                one = {k: v[0] for k, v in form.items()}
                query = {
                    "service": [one.get("service", "")],
                    "scope": " ".join(form.get("scope", [])).split(),
                }
                grant = one.get("grant_type")
                if grant == "password":
                    basic = f"{one.get('username', '')}:{one.get('password', '')}"
                elif (
                    grant == "refresh_token"
                    and one.get("refresh_token") in service.refresh
                ):
                    user = service.refresh[one["refresh_token"]]
                    basic = f"{user}:{USERS[user][0]}"
                elif grant == "refresh_token":
                    return self.reply(401, {"error": "invalid_grant"})
                else:
                    return self.reply(400, {"error": "unsupported_grant_type"})
                code, body = service.grant(
                    "Basic " + base64.b64encode(basic.encode()).decode(), query
                )
                if code == 200:
                    body["access_token"] = body["token"]
                    if grant == "password" and one.get("access_type") == "offline":
                        body["refresh_token"] = os.urandom(16).hex()
                        service.refresh[body["refresh_token"]] = service.last_user
                self.reply(code, body)

            def reply(self, code: int, body: dict) -> None:
                data = json.dumps(body).encode()
                self.send_response(code)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

            def log_message(self, *args):
                pass

        server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        return server.server_address[1]


class Check:
    def __init__(self, a: argparse.Namespace):
        self.a = a
        self.work = Path(tempfile.mkdtemp(prefix="seikika-registries-"))
        self.procs: list[subprocess.Popen] = []
        self.results: list[dict] = []
        name, self.version = self.meta(a.package)
        self.name = name
        self.home = self.work / "home"
        self.home.mkdir()
        self.bin = self.work / "bin"
        self.bin.mkdir()
        # The consumer's machine: its own Docker config, cache and git base, nothing from the host.
        self.env = {
            "PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}",
            "HOME": str(self.home),
            "DOCKER_CONFIG": str(self.home / ".docker"),
            "XDG_RUNTIME_DIR": str(self.home / "run"),
            "SEIKIKA_GIT_URL": f"file://{self.work / 'git'}",
            "GIT_CONFIG_NOSYSTEM": "1",
            "LANG": "C.UTF-8",
        }

    # --- plumbing ----------------------------------------------------------------------------

    @staticmethod
    def meta(package: Path) -> tuple[str, str]:
        text = (package / "seikika-package.yaml").read_text()
        name = re.search(r"^name:\s*(\S+)", text, re.M).group(1)
        version = re.search(r"^version:\s*['\"]?([^'\"\s]+)", text, re.M).group(1)
        return name, version

    def check(self, cid: str, claim: str, ok: bool | None, observed: str) -> bool:
        status = "skip" if ok is None else "ok" if ok else "FAIL"
        self.results.append(
            {"id": cid, "claim": claim, "status": status, "observed": observed}
        )
        print(f"{status:4}  {cid}  {claim}\n      {observed}", flush=True)
        return bool(ok)

    def sh(self, *cmd, cwd=None, env=None, input=None) -> subprocess.CompletedProcess:
        return subprocess.run(
            [str(c) for c in cmd],
            cwd=cwd,
            env=self.env | (env or {}),
            input=input,
            capture_output=True,
            text=True,
            timeout=300,
        )

    def seikika(self, *args, cwd=None, env=None) -> subprocess.CompletedProcess:
        return self.sh(self.a.seikika, *args, cwd=cwd, env=env)

    @staticmethod
    def said(r: subprocess.CompletedProcess) -> str:
        text = (r.stdout + r.stderr).strip()
        return " | ".join(text.splitlines()[-3:]) or f"exit {r.returncode}"

    def start_registry(self, name: str, auth: str) -> str:
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            port = s.getsockname()[1]
        d = self.work / name
        d.mkdir()
        (d / "config.yml").write_text(
            "version: 0.1\n"
            "log: {level: warn}\n"
            f"storage: {{filesystem: {{rootdirectory: {d / 'data'}}}, delete: {{enabled: true}}}}\n"
            f"http: {{addr: '127.0.0.1:{port}'}}\n" + auth
        )
        log = open(d / "registry.log", "w")
        self.procs.append(
            subprocess.Popen(
                ["registry", "serve", d / "config.yml"], stdout=log, stderr=log
            )
        )
        for _ in range(100):
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{port}/v2/", timeout=1)
                break
            except urllib.error.HTTPError:
                break
            except OSError:
                time.sleep(0.1)
        return f"127.0.0.1:{port}"

    def start(self) -> None:
        self.tokens = TokenService(self.work)
        tport = self.tokens.serve()
        self.realm = f"http://127.0.0.1:{tport}/token"
        self.docker = bool(
            shutil.which("docker")
            and subprocess.run(["docker", "info"], capture_output=True).returncode == 0
        )
        self.registry = self.start_registry(
            "private",
            "auth:\n  token:\n"
            f"    realm: {self.realm}\n"
            f"    service: {SERVICE}\n"
            f"    issuer: {ISSUER}\n"
            f"    jwks: {self.tokens.jwks}\n",
        )
        self.mirror = self.start_registry("mirror", "")

    def stop(self) -> None:
        for p in self.procs:
            p.terminate()
            p.wait(timeout=10)

    def login(self, user: str) -> subprocess.CompletedProcess:
        """`oras login` writes the same config.json entry `docker login` does."""
        return self.sh(
            "oras",
            "login",
            "--plain-http",
            self.registry,
            "-u",
            user,
            "--password-stdin",
            input=USERS[user][0],
        )

    def logout(self) -> None:
        shutil.rmtree(self.home / ".docker", ignore_errors=True)

    def portal(self, name: str, spec: str) -> Path:
        """A consumer portal that includes `spec` with the package's own test parameters and runs
        the package's own tests, so `seikika test` proves the pulled copy works."""
        p = self.work / "consumers" / name
        tests = self.a.package / "tests"
        shutil.copytree(tests, p, ignore=shutil.ignore_patterns("seikika.yaml"))
        manifest = (tests / "seikika.yaml").read_text()
        manifest = re.sub(r"(?m)^  - package: \.\.$", f"  - package: {spec}", manifest)
        assert spec in manifest, (
            "the package's test portal includes it as `package: ..`"
        )
        (p / "seikika.yaml").write_text(manifest)
        return p

    def consume(
        self, name: str, spec: str, *, frozen_from: Path | None = None, env=None
    ):
        """`seikika install` then `seikika test` in a fresh cache; returns (ok, observed, lock)."""
        p = self.portal(name, spec)
        if frozen_from:
            shutil.copy(frozen_from / "seikika.lock", p / "seikika.lock")
        cache = {"SEIKIKA_CACHE_DIR": str(self.work / "cache" / name)} | (env or {})
        args = ["install", p] + (["--frozen"] if frozen_from else [])
        i = self.seikika(*args, env=cache)
        if i.returncode:
            return False, f"install: {self.said(i)}", None
        t = self.seikika("test", p, env=cache)
        lock = (
            json.loads((p / "seikika.lock").read_text())
            if (p / "seikika.lock").exists()
            else {}
        )
        pinned = (lock.get("packages") or {}).get(spec)
        return (
            t.returncode == 0,
            f"install: {self.said(i)}; test: {self.said(t)}",
            pinned,
        )

    # --- the package, as each publisher would lay it out ---------------------------------------

    def stage(self, version: str, tamper: bool = False) -> Path:
        d = (
            self.work
            / "stage"
            / f"{version}{'-tampered' if tamper else ''}"
            / self.name
        )
        shutil.copytree(self.a.package, d, ignore=shutil.ignore_patterns(".git"))
        if tamper:
            frag = sorted((d / "fragments").glob("*.yaml"))[0]
            frag.write_text(frag.read_text() + "# changed after release\n")
        return d

    @staticmethod
    def pin(package: Path) -> str:
        """The package's pin, computed from the reference page and not by Seikika."""
        files = {
            p.relative_to(package).as_posix().encode(): p.read_bytes()
            for p in package.rglob("*")
            if p.is_file()
        }
        listing = b"seikika-package/v2\n" + b"".join(
            hashlib.sha256(files[path]).hexdigest().encode() + b"  " + path + b"\n"
            for path in sorted(files)
        )
        return "v2:sha256:" + hashlib.sha256(listing).hexdigest()

    def tgz(self, d: Path) -> Path:
        """The README's reproducible archive: sorted names, fixed modes, no owners or times, gzip -n.
        `--mode=u=rwX,go=rX` is what the README calls out: without it a different umask changes the
        file bits and so the digest. This list must stay identical to the command in
        `npm/site/src/content/docs/authors/registries.mdx`."""
        out = d.parent / "package.tgz"
        tar = subprocess.run(
            [
                "tar",
                "--sort=name",
                "--owner=0",
                "--group=0",
                "--numeric-owner",
                "--mtime=@0",
                "--mode=u=rwX,go=rX",
                "--pax-option=delete=atime,delete=ctime",
                "-C",
                d,
                "-cf",
                "-",
                ".",
            ],
            check=True,
            capture_output=True,
        ).stdout
        out.write_bytes(
            subprocess.run(
                ["gzip", "-9n"], input=tar, check=True, capture_output=True
            ).stdout
        )
        return out

    def reproducible(self) -> None:
        """The README promises the archive's digest is the same whatever your umask, because
        `--mode` normalizes the file bits. Prove it: build the same tree twice with the files at two
        different modes and compare the digests. Without `--mode` in tgz() these would differ, so this
        guards both tgz() and the documented command it mirrors. Local only — no registry needed."""
        d = self.stage("reproducible")
        files = [p for p in d.rglob("*") if p.is_file()]
        digests = []
        for mode in (0o644, 0o664):
            for p in files:
                p.chmod(mode)
            digests.append(hashlib.sha256(self.tgz(d).read_bytes()).hexdigest())
        self.check(
            "package.reproducible",
            "the archive digest is the same whatever the files' mode (the --mode flag the guide calls out)",
            len(set(digests)) == 1,
            f"0644={digests[0][:12]} 0664={digests[1][:12]}",
        )

    def dockerfile(self) -> Path:
        """The guide's two-line Dockerfile: the build context's files at the image root."""
        f = self.work / "Dockerfile"
        f.write_text("FROM scratch\nCOPY . /\n")
        return f

    def ref(self, repo: str, tag: str | None = None) -> str:
        return f"{self.registry}/standards/{repo}:{tag or self.version}"

    # --- publish paths -------------------------------------------------------------------------

    def publish(self) -> dict[str, str]:
        """Returns the `oci://` spec each path published, keyed by path id."""
        specs: dict[str, str] = {}
        d = self.stage(self.version)
        self.login("reader")
        archive = self.tgz(d)
        r = self.sh(
            "oras",
            "push",
            "--plain-http",
            self.ref(self.name),
            "--artifact-type",
            ARTIFACT_TYPE,
            f"package.tgz:{LAYER_TYPE}",
            cwd=archive.parent,
        )
        self.check(
            "auth.reader-cannot-push",
            "a pull-only identity (a reader role or robot) is refused a push",
            r.returncode != 0,
            self.said(r),
        )

        self.login("publisher")
        # P1: an ORAS artifact with Seikika's own media types (the recommended way).
        r = self.sh(
            "oras",
            "push",
            "--plain-http",
            self.ref(self.name),
            "--artifact-type",
            ARTIFACT_TYPE,
            "--annotation",
            f"org.opencontainers.image.version={self.version}",
            "--annotation",
            "org.opencontainers.image.source=https://example.com/standards",
            f"package.tgz:{LAYER_TYPE}",
            "--format",
            "json",
            cwd=archive.parent,
        )
        if self.check(
            "publish.oras-artifact",
            "oras push of the archive as a Seikika artifact",
            r.returncode == 0,
            self.said(r),
        ):
            self.digest = json.loads(r.stdout)["digest"]
            specs["publish.oras-artifact"] = f"oci://{self.ref(self.name)}"
            specs["publish.oras-artifact@digest"] = (
                f"oci://{self.registry}/standards/{self.name}@{self.digest}"
            )

        # P2: an ORAS push of the directory itself (oras tars it under its own name).
        r = self.sh(
            "oras",
            "push",
            "--plain-http",
            self.ref(f"{self.name}-dir"),
            "--artifact-type",
            ARTIFACT_TYPE,
            f"{self.name}/",
            cwd=d.parent,
        )
        if self.check(
            "publish.oras-directory",
            "oras push of the package directory",
            r.returncode == 0,
            self.said(r),
        ):
            specs["publish.oras-directory"] = f"oci://{self.ref(self.name + '-dir')}"

        # P3: a plain one-layer image with crane (no daemon, no Dockerfile).
        r = self.sh(
            "crane",
            "append",
            "--insecure",
            "-f",
            archive,
            "-t",
            self.ref(f"{self.name}-image"),
        )
        if self.check(
            "publish.crane-image",
            "crane append: an ordinary one-layer image",
            r.returncode == 0,
            self.said(r),
        ):
            specs["publish.crane-image"] = f"oci://{self.ref(self.name + '-image')}"

        # P4: docker buildx with the example Dockerfile (FROM scratch, COPY . /).
        if not self.docker:
            self.check(
                "publish.docker-buildx",
                "docker buildx build --push (FROM scratch)",
                None,
                "no Docker daemon here; the image path is covered by crane",
            )
        else:
            r = self.sh(
                "docker",
                "buildx",
                "build",
                "--push",
                "-f",
                self.dockerfile(),
                "-t",
                self.ref(f"{self.name}-docker"),
                d,
            )
            # buildx's defaults wrap the image in an index with a provenance attestation
            # (platform unknown/unknown); Seikika picks the image, so both shapes are covered.
            m = self.sh(
                "crane", "manifest", "--insecure", self.ref(f"{self.name}-docker")
            )
            shape = (
                json.loads(m.stdout).get("mediaType", "?") if m.returncode == 0 else "?"
            )
            if self.check(
                "publish.docker-buildx",
                "docker buildx build --push (FROM scratch), default attestations on",
                r.returncode == 0,
                f"{self.said(r)}; pushed {shape}",
            ):
                specs["publish.docker-buildx"] = (
                    f"oci://{self.ref(self.name + '-docker')}"
                )
        return specs

    # --- consume paths -------------------------------------------------------------------------

    def run(self) -> int:
        self.reproducible()
        self.start()
        try:
            specs = self.publish()
            self.login("reader")
            self.hashes = {}
            first = None
            for pid, spec in specs.items():
                ok, seen, pinned = self.consume(pid.replace("publish.", ""), spec)
                self.hashes[pid] = pinned
                self.check(
                    f"consume.{pid.removeprefix('publish.')}",
                    f"seikika install + test on {spec.split('/standards/')[1]}",
                    ok,
                    seen,
                )
                first = first or (pid.replace("publish.", ""), spec)
            if first:
                self.frozen(*first)
                self.moved_tag(*first)
            self.helper(specs.get("publish.oras-artifact"))
            self.auth_files(specs.get("publish.oras-artifact"))
            self.no_credentials(specs.get("publish.oras-artifact"))
            self.tier0()
            self.mirror_paths()
            distinct = set(self.hashes.values())
            self.check(
                "consume.pin-from-the-reference",
                "the pin is the digest that docs/reference/package-identity.md specifies",
                distinct == {self.pin(self.a.package)},
                self.pin(self.a.package),
            )
            self.check(
                "consume.same-content",
                "every path, git included, pins the same content hash in seikika.lock",
                len(distinct) == 1 and None not in distinct,
                json.dumps(self.hashes),
            )
            self.vendor(specs.get("publish.oras-artifact"))
        finally:
            self.stop()
        if self.a.json:
            Path(self.a.json).write_text(json.dumps(self.results, indent=2) + "\n")
        failed = [r["id"] for r in self.results if r["status"] == "FAIL"]
        print(
            f"\n{len(self.results) - len(failed)} of {len(self.results)} checks passed or "
            f"skipped{'; failed: ' + ', '.join(failed) if failed else ''}"
        )
        if not failed:
            shutil.rmtree(self.work, ignore_errors=True)
        else:
            print(f"work directory kept: {self.work}")
        return 1 if failed else 0

    def frozen(self, name: str, spec: str) -> None:
        """CI: a committed lock and `install --frozen` in a fresh cache."""
        pinned = self.work / "consumers" / name
        ok, seen, _ = self.consume(f"{name}-frozen", spec, frozen_from=pinned)
        self.check(
            "consume.frozen",
            "install --frozen with the committed seikika.lock (what CI runs)",
            ok,
            seen,
        )

    def moved_tag(self, name: str, spec: str) -> None:
        """Republish the tag with changed content: the lock refuses it."""
        pinned = self.work / "consumers" / name
        d = self.stage(self.version, tamper=True)
        archive = self.tgz(d)
        self.login("publisher")
        r = self.sh(
            "oras",
            "push",
            "--plain-http",
            self.ref(self.name),
            "--artifact-type",
            ARTIFACT_TYPE,
            f"package.tgz:{LAYER_TYPE}",
            cwd=archive.parent,
        )
        self.login("reader")
        if r.returncode:
            self.check(
                "consume.moved-tag-refused",
                "a moved tag fails the lock",
                False,
                f"republish: {self.said(r)}",
            )
            return
        ok, seen, _ = self.consume("moved-tag", spec, frozen_from=pinned)
        self.check(
            "consume.moved-tag-refused",
            "a tag republished with other content fails the content hash in the lock",
            not ok and "match seikika.lock" in seen,
            seen,
        )

    def helper(self, spec: str | None) -> None:
        """credHelpers, as `gcloud auth configure-docker` and amazon-ecr-credential-helper set."""
        if not spec:
            return
        self.logout()
        helper = self.bin / "docker-credential-example"
        user, (password, _) = "reader", USERS["reader"]
        helper.write_text(
            "#!/bin/sh\n"
            "# `get`: the server on stdin, a JSON credential on stdout\n"
            '[ "$1" = get ] || exit 1\n'
            "read -r server\n"
            f'printf \'{{"ServerURL":"%s","Username":"{user}","Secret":"{password}"}}\''
            ' "$server"\n'
        )
        helper.chmod(0o755)
        (self.home / ".docker").mkdir()
        (self.home / ".docker" / "config.json").write_text(
            json.dumps({"credHelpers": {self.registry: "example"}})
        )
        ok, seen, _ = self.consume("helper", spec)
        self.check(
            "auth.credential-helper",
            "credHelpers in config.json (the gcloud / ecr-login / acr-env pattern)",
            ok,
            seen,
        )
        self.logout()

    def auth_files(self, spec: str | None) -> None:
        """Podman's auth.json, and the Docker identity token Seikika can't use yet."""
        if not spec:
            return
        self.logout()
        user, (password, _) = "reader", USERS["reader"]
        auth = base64.b64encode(f"{user}:{password}".encode()).decode()
        podman = self.work / "podman-auth.json"
        podman.write_text(json.dumps({"auths": {self.registry: {"auth": auth}}}))
        ok, seen, _ = self.consume(
            "podman", spec, env={"REGISTRY_AUTH_FILE": str(podman)}
        )
        self.check(
            "auth.podman-auth-json",
            "Podman's auth.json (podman login, buildah, skopeo; REGISTRY_AUTH_FILE)",
            ok,
            seen,
        )
        # An identity token, as `az acr login` leaves one: `docker login` when a daemon answers
        # (Docker saves the refresh token the token service returns), else the same request.
        self.identity_login()
        stored = json.loads((self.home / ".docker" / "config.json").read_text())
        how = self.identity_how
        has = "identitytoken" in stored.get("auths", {}).get(self.registry, {})
        ok, seen, _ = self.consume("identity-token", spec) if has else (False, "", None)
        self.check(
            "auth.identity-token",
            f"an identitytoken entry ({how}) is exchanged for a pull token",
            has and ok,
            seen or f"config.json after {how}: {json.dumps(stored)[:200]}",
        )
        stored["auths"][self.registry]["identitytoken"] = "expired-or-revoked"
        (self.home / ".docker" / "config.json").write_text(json.dumps(stored))
        p = self.portal("identity-token-revoked", spec)
        r = self.seikika(
            "install", p, env={"SEIKIKA_CACHE_DIR": str(self.work / "cache/revoked")}
        )
        self.check(
            "auth.identity-token-revoked",
            "a revoked identity token fails with a message to log in again",
            r.returncode != 0 and "log in again" in r.stderr,
            self.said(r),
        )
        self.logout()

    def identity_login(self) -> None:
        self.logout()
        if self.docker:
            r = self.sh(
                "docker",
                "login",
                self.registry,
                "-u",
                "reader",
                "--password-stdin",
                input=USERS["reader"][0],
            )
            self.identity_how = "docker login"
            if r.returncode == 0:
                return
        body = urllib.parse.urlencode(
            {
                "grant_type": "password",
                "username": "reader",
                "password": USERS["reader"][0],
                "service": SERVICE,
                "access_type": "offline",
                "client_id": "example",
            }
        ).encode()
        with urllib.request.urlopen(f"{self.realm}", data=body) as resp:
            token = json.load(resp)["refresh_token"]
        (self.home / ".docker").mkdir(exist_ok=True)
        (self.home / ".docker" / "config.json").write_text(
            json.dumps({"auths": {self.registry: {"identitytoken": token}}})
        )
        self.identity_how = "an OAuth2 password grant with access_type=offline"

    def no_credentials(self, spec: str | None) -> None:
        if not spec:
            return
        self.logout()
        p = self.portal("anonymous", spec)
        r = self.seikika(
            "install", p, env={"SEIKIKA_CACHE_DIR": str(self.work / "cache/anon")}
        )
        self.check(
            "auth.no-credentials-hint",
            "without credentials, install fails and says how to log in",
            r.returncode != 0 and "docker login" in r.stderr,
            self.said(r),
        )
        self.login("reader")

    def tier0(self) -> None:
        """No Seikika registry support at all: `oras pull` a directory push, include the path."""
        out = self.work / "tier0"
        out.mkdir()
        r = self.sh(
            "oras", "pull", "--plain-http", self.ref(f"{self.name}-dir"), "-o", out
        )
        if r.returncode:
            self.check(
                "consume.oras-pull-directory",
                "oras pull, then a directory include",
                False,
                self.said(r),
            )
            return
        ok, seen, _ = self.consume("tier0", str(out / self.name))
        self.check(
            "consume.oras-pull-directory",
            "oras pull of a directory push, then include the path (no install step)",
            ok,
            seen,
        )

    def mirror_paths(self) -> None:
        """git stays the source; a registry serves pinned packages and copies between registries."""
        # The package in a git repository, tagged, as `github:example/standards/file-size@vX`.
        tag = f"v{self.version}"
        repo = self.work / "git" / "example" / "standards.git"
        repo.mkdir(parents=True)
        shutil.copytree(self.a.package, repo / self.name)
        git = [
            "git",
            "-C",
            repo,
            "-c",
            "user.name=example",
            "-c",
            "user.email=e@example.com",
        ]
        for cmd in (
            ["init", "-q", "-b", "main"],
            ["add", "-A"],
            ["commit", "-qm", "release"],
            ["tag", tag],
        ):
            self.sh(*git, *cmd)
        spec = f"github:example/standards/{self.name}@{tag}"
        ok, seen, self.hashes["git"] = self.consume("git", spec)
        self.check(
            "consume.github-git", "github: from git (pinned by the lock)", ok, seen
        )

        # Publish that tag to the mirror under the name SEIKIKA_PACKAGE_MIRROR looks for.
        # The same archive as the oci:// paths: the package directory exactly as the tag has it.
        archive = self.tgz(self.stage(f"git-{tag}"))
        # The tag is the version without its leading `v`, as in Seikika's cache.
        mref = f"{self.mirror}/example/standards/{self.name}:{self.version}"
        r = self.sh(
            "oras",
            "push",
            "--plain-http",
            mref,
            "--artifact-type",
            ARTIFACT_TYPE,
            f"package.tgz:{LAYER_TYPE}",
            cwd=archive.parent,
        )
        self.check(
            "publish.mirror",
            "oras push to the mirror as MIRROR/OWNER/REPO/SUBDIR:VERSION (no leading v)",
            r.returncode == 0,
            self.said(r),
        )
        mirror = {
            "SEIKIKA_PACKAGE_MIRROR": f"oci://{self.mirror}",
            "SEIKIKA_GIT_URL": "file:///nonexistent",
        }
        ok, seen, _ = self.consume(
            "git-mirror", spec, frozen_from=self.work / "consumers/git", env=mirror
        )
        self.check(
            "consume.mirror-pinned",
            "SEIKIKA_PACKAGE_MIRROR serves a pinned github: package with git unreachable",
            ok,
            seen,
        )
        p = self.portal("git-mirror-unpinned", spec)
        r = self.seikika(
            "install",
            p,
            env=mirror | {"SEIKIKA_CACHE_DIR": str(self.work / "cache/unpinned")},
        )
        self.check(
            "consume.mirror-unpinned-refused",
            "the mirror is untrusted: an unpinned package is refused",
            r.returncode != 0 and "pin" in r.stderr,
            self.said(r),
        )

        # Registry to registry: oras cp keeps the digest, so a digest pin survives the copy.
        if hasattr(self, "digest"):
            src = f"{self.registry}/standards/{self.name}@{self.digest}"
            dst = f"{self.mirror}/copies/{self.name}:{self.version}"
            r = self.sh(
                "oras", "cp", "-r", "--from-plain-http", "--to-plain-http", src, dst
            )
            ok = r.returncode == 0
            if ok:
                spec = f"oci://{self.mirror}/copies/{self.name}@{self.digest}"
                ok, seen, _ = self.consume("copied", spec)
            else:
                seen = self.said(r)
            self.check(
                "publish.oras-copy",
                "oras cp -r to another registry keeps the digest a consumer pinned",
                ok,
                seen,
            )

    def vendor(self, spec: str | None) -> None:
        if not spec:
            return
        p = self.work / "consumers" / "oras-artifact"
        cache = {"SEIKIKA_CACHE_DIR": str(self.work / "cache" / "oras-artifact")}
        r = self.seikika("vendor", spec, "--portal", p, cwd=p, env=cache)
        if r.returncode:
            self.check(
                "consume.vendor",
                "seikika vendor, then no registry needed",
                False,
                self.said(r),
            )
            return
        m = p / "seikika.yaml"
        m.write_text(m.read_text().replace(spec, f"packages/{self.name}"))
        self.stop()
        self.procs = []
        t = self.seikika(
            "test", p, env={"SEIKIKA_CACHE_DIR": str(self.work / "cache/none")}
        )
        vendored = json.loads(
            (p / "packages" / self.name / "VENDORED.json").read_text()
        )
        self.check(
            "consume.vendor",
            "seikika vendor copies it into the portal; tests pass with the registry down",
            t.returncode == 0 and vendored.get("source") == spec,
            f"{self.said(t)}; VENDORED.json source {vendored.get('source')}",
        )


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seikika", type=Path, default=ROOT / "target/debug/seikika")
    ap.add_argument("--package", type=Path, default=ROOT / "packages/file-size")
    ap.add_argument("--json", help="also write the results to this file")
    a = ap.parse_args()
    a.seikika, a.package = a.seikika.resolve(), a.package.resolve()
    missing = [
        t for t in ("registry", "oras", "crane", "openssl") if not shutil.which(t)
    ]
    if missing:
        print(
            f"missing on PATH: {', '.join(missing)} (scripts/ci-tools.sh DIR oras registry "
            "crane)",
            file=sys.stderr,
        )
        return 2
    if not a.seikika.exists():
        print(
            f"{a.seikika}: build it with `cargo build -p seikika-cli`", file=sys.stderr
        )
        return 2
    return Check(a).run()


if __name__ == "__main__":
    sys.exit(main())
