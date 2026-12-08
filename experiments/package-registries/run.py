#!/usr/bin/env python3
"""Distribute a Seikika standards package through private npm and OCI registries, next to git.

Starts, on 127.0.0.1 and with no network after the tools are installed:
- Verdaccio, a private npm registry, with htpasswd auth and no uplink;
- two CNCF Distribution registries: a private one with htpasswd auth, and an open mirror;
- a local git remote standing in for GitHub (`SEIKIKA_GIT_URL=file://…`).

Then it publishes `packages/meta-scoring` to each, consumes it three ways per transport (today's
`seikika install` for git; the ecosystem's own client plus a directory include, tier 0; the
prototype resolver in resolve.py, tier 1) and records each check in results.json. Every consumed
copy must pass the package's own `seikika test` and validate in a consumer portal. See README.md
for the question, the setup and what the results mean.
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
import secrets
import shutil
import socket
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import resolve  # noqa: E402

SCOPE = "@seikika-poc"
USER = "poc"


class Run:
    def __init__(self, a: argparse.Namespace):
        self.a = a
        self.work = Path(
            a.work or tempfile.mkdtemp(prefix="seikika-registries-")
        ).resolve()
        self.work.mkdir(parents=True, exist_ok=True)
        self.password = secrets.token_hex(12)
        self.procs: list[subprocess.Popen] = []
        self.logs: list = []
        self.checks: list[dict] = []
        self.facts: dict = {}
        self.env = os.environ | {
            "SEIKIKA_CACHE_DIR": str(self.work / "cache"),
            "DOCKER_CONFIG": str(self.work / "docker"),
            "npm_config_cache": str(self.work / "npm-cache"),
            "SEIKIKA_GIT_URL": f"file://{self.work / 'git'}",
        }

    # --- bookkeeping -----------------------------------------------------------------------------

    def check(self, cid: str, claim: str, ok: bool, observed) -> None:
        self.checks.append(
            {"id": cid, "claim": claim, "ok": bool(ok), "observed": observed}
        )
        print(
            f"{'PASS' if ok else 'FAIL'}  {cid}: {claim}\n      {observed}", flush=True
        )

    def sh(
        self,
        *cmd,
        cwd: Path | None = None,
        env: dict | None = None,
        input: str | None = None,
        ok: bool = True,
    ) -> subprocess.CompletedProcess:
        p = subprocess.run(
            [str(c) for c in cmd],
            cwd=cwd,
            env=env or self.env,
            input=input,
            capture_output=True,
            text=True,
        )
        if ok and p.returncode != 0:
            raise RuntimeError(
                f"{' '.join(map(str, cmd))} failed:\n{p.stdout}\n{p.stderr}"
            )
        return p

    def seikika(self, *args, ok: bool = True) -> subprocess.CompletedProcess:
        return self.sh(self.a.seikika, *args, ok=ok)

    def resolver(self, *args, ok: bool = True) -> subprocess.CompletedProcess:
        """resolve.py with PATH holding neither node, npm nor oras: the consumer's toolchain."""
        env = self.env | {"PATH": "/usr/bin:/bin"}
        assert not any(
            shutil.which(t, path=env["PATH"]) for t in ("node", "npm", "oras")
        )
        return self.sh(sys.executable, "-I", HERE / "resolve.py", *args, env=env, ok=ok)

    def package_passes(self, cid: str, how: str, pkg: Path) -> None:
        """The fetched copy passes its own tests and validates in a consumer portal."""
        t = self.seikika("test", pkg / "tests", ok=False)
        portal = pkg.parent / f"{pkg.name}-consumer"
        portal.mkdir(exist_ok=True)
        (portal / "seikika.yaml").write_text(
            "apiVersion: seikika.com/v1alpha1\n"
            'portal: {name: consumer, owner: group:platform, seikika: "0.2"}\n'
            f"include:\n  - package: {os.path.relpath(pkg, portal)}\n"
            "    with: {owner: group:platform}\n"
        )
        v = self.seikika("validate", portal, ok=False)
        last = (t.stdout.strip().splitlines() or ["(no output)"])[-1]
        self.check(
            cid,
            f"{how}: the fetched package passes its own tests and validates",
            t.returncode == 0 and v.returncode == 0,
            f"test: {last}; validate: {(v.stdout or v.stderr).strip().splitlines()[-1]}",
        )

    # --- servers ---------------------------------------------------------------------------------

    @staticmethod
    def free_port() -> int:
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            return s.getsockname()[1]

    def start(self, cmd: list, log: str) -> None:
        out = (self.work / log).open("w")
        self.logs.append(out)
        self.procs.append(
            subprocess.Popen(
                [str(c) for c in cmd],
                stdout=out,
                stderr=out,
                env=self.env,
                cwd=self.work,
            )
        )

    @staticmethod
    def wait(url: str, codes=(200, 401)) -> None:
        for _ in range(150):
            try:
                urllib.request.urlopen(url, timeout=2)
                return
            except urllib.error.HTTPError as e:
                if e.code in codes:
                    return
            except OSError:
                pass
            time.sleep(0.2)
        raise RuntimeError(f"{url} did not come up")

    def bcrypt(self) -> str:
        js = (
            "const b=require(require.resolve('bcryptjs',{paths:[process.argv[1]]}));"
            "process.stdout.write(b.hashSync(process.argv[2],10))"
        )
        return self.sh("node", "-e", js, self.a.verdaccio_dir, self.password).stdout

    def start_servers(self) -> None:
        # The users file both servers read: a name and a bcrypt hash, never the password.
        users_file = self.work / "htpasswd"
        users_file.write_text(f"{USER}:{self.bcrypt()}\n")
        self.npm_port, self.oci_port, self.mirror_port = (
            self.free_port() for _ in range(3)
        )
        vd = self.work / "verdaccio"
        vd.mkdir(exist_ok=True)
        (vd / "config.yaml").write_text(
            f"storage: {vd / 'storage'}\n"
            f"auth:\n  htpasswd:\n    file: {users_file}\n    max_users: -1\n"
            "uplinks: {}\n"  # no proxy to npmjs.org: a closed, private registry
            "packages:\n"
            f"  '{SCOPE}/*':\n    access: $authenticated\n    publish: $authenticated\n"
            "    unpublish: $authenticated\n"
            "  '**':\n    access: $authenticated\n    publish: $authenticated\n"
            "log: {type: stdout, format: pretty, level: warn}\n"
        )
        self.start(
            [
                Path(self.a.verdaccio_dir) / "node_modules/.bin/verdaccio",
                "--config",
                vd / "config.yaml",
                "--listen",
                f"127.0.0.1:{self.npm_port}",
            ],
            "verdaccio.log",
        )
        for name, port, auth in (
            ("oci", self.oci_port, True),
            ("mirror", self.mirror_port, False),
        ):
            d = self.work / name
            d.mkdir(exist_ok=True)
            conf = (
                f"version: 0.1\nlog: {{level: warn}}\n"
                f"storage:\n  filesystem: {{rootdirectory: {d / 'data'}}}\n"
                f"  delete: {{enabled: true}}\nhttp:\n  addr: 127.0.0.1:{port}\n"
            )
            if auth:
                conf += f"auth:\n  htpasswd: {{realm: poc, path: {users_file}}}\n"
            (d / "config.yml").write_text(conf)
            self.start([self.a.registry, "serve", d / "config.yml"], f"{name}.log")
        self.npm_url = f"http://127.0.0.1:{self.npm_port}/"
        self.oci = f"127.0.0.1:{self.oci_port}"
        self.mirror = f"127.0.0.1:{self.mirror_port}"
        self.wait(self.npm_url + "-/ping")
        self.wait(f"http://{self.oci}/v2/")
        self.wait(f"http://{self.mirror}/v2/")

    # --- the package -----------------------------------------------------------------------------

    def meta(self) -> tuple[str, str]:
        text = (self.a.package / "seikika-package.yaml").read_text()
        name = re.search(r"^name:\s*(\S+)", text, re.M).group(1)
        version = re.search(r"^version:\s*(\S+)", text, re.M).group(1)
        return name, version

    def stage(self, version: str, tag: str, tamper: bool = False) -> Path:
        """A copy of the package at `version`; `tamper` edits a fragment as an attacker might."""
        d = self.work / "stage" / tag / self.name
        if d.exists():
            shutil.rmtree(d)
        shutil.copytree(self.a.package, d)
        m = d / "seikika-package.yaml"
        m.write_text(
            re.sub(
                r"^version:.*$",
                f"version: {version}",
                m.read_text(),
                count=1,
                flags=re.M,
            )
        )
        if tamper:
            frag = sorted((d / "fragments").glob("*.yaml"))[0]
            frag.write_text(frag.read_text() + "# tampered after release\n")
        return d

    # --- git baseline (today's seikika install) --------------------------------------------------

    def git_baseline(self) -> None:
        src = self.work / "git-src"
        shutil.copytree(self.a.package, src / self.name)
        g = ["git", "-c", "user.name=poc", "-c", "user.email=poc@example.invalid"]
        self.sh(*g, "init", "-q", src)
        self.sh(*g, "-C", src, "add", ".")
        self.sh(*g, "-C", src, "commit", "-qm", f"{self.name} {self.version}")
        self.sh(*g, "-C", src, "tag", f"v{self.version}")
        self.sh(
            "git", "clone", "-q", "--bare", src, self.work / "git/poc/standards.git"
        )
        self.git_spec = f"github:poc/standards/{self.name}@{self.version}"
        portal = self.work / "consumers/git"
        portal.mkdir(parents=True)
        (portal / "seikika.yaml").write_text(
            "apiVersion: seikika.com/v1alpha1\n"
            'portal: {name: consumer, owner: group:platform, seikika: "0.2"}\n'
            f"include:\n  - package: {self.git_spec}\n    with: {{owner: group:platform}}\n"
        )
        t0 = time.perf_counter()
        self.seikika("install", portal)
        secs = round(time.perf_counter() - t0, 3)
        self.git_lock = portal / "seikika.lock"
        self.h_git = json.loads(self.git_lock.read_text())["packages"][self.git_spec]
        self.facts["git"] = {"contentHash": self.h_git, "installSeconds": secs}
        self.check(
            "git-pin",
            "seikika install pins the git package's content hash",
            self.h_git == resolve.content_hash(self.a.package),
            self.h_git,
        )
        checkout = (
            self.work / f"cache/packages/poc/standards/{self.version}/{self.name}"
        )
        self.package_passes("git-use", "git (seikika install)", checkout)

    def basic(self) -> str:
        return "Basic " + base64.b64encode(f"{USER}:{self.password}".encode()).decode()

    # --- npm -------------------------------------------------------------------------------------

    def npm_login(self) -> None:
        body = json.dumps({"name": USER, "password": self.password}).encode()
        # With registration off (max_users: -1) Verdaccio answers 409 unless the PUT carries
        # Basic credentials, as npm's own login retries with.
        req = urllib.request.Request(
            f"{self.npm_url}-/user/org.couchdb.user:{USER}",
            body,
            {"Content-Type": "application/json", "Authorization": self.basic()},
            method="PUT",
        )
        token = json.loads(urllib.request.urlopen(req).read())["token"]
        host = self.npm_url.split("://", 1)[1]
        self.npmrc = self.work / "npmrc"
        self.npmrc.write_text(
            f"{SCOPE}:registry={self.npm_url}\n//{host}:_authToken={token}\n"
        )

    def npm_wrap(self, d: Path, scripts: dict | None = None) -> None:
        """npm needs a package.json beside seikika-package.yaml: the name and version again."""
        version = re.search(
            r"^version:\s*(\S+)", (d / "seikika-package.yaml").read_text(), re.M
        ).group(1)
        pj = {
            "name": f"{SCOPE}/{d.name}",
            "version": version,
            "license": "MIT",
            "description": f"Seikika standards package {d.name}",
            "keywords": ["seikika-package"],
            "seikika": {"package": d.name},
        }
        if scripts:
            pj["scripts"] = scripts
        (d / "package.json").write_text(json.dumps(pj, indent=2) + "\n")

    def npm(self, *args, cwd: Path | None = None, ok: bool = True):
        return self.sh(
            "npm",
            *args,
            "--userconfig",
            self.npmrc,
            "--no-audit",
            "--no-fund",
            cwd=cwd,
            ok=ok,
        )

    def npm_publish(self) -> None:
        self.npm_login()
        d = self.stage(self.version, "npm")
        self.npm_wrap(d)
        # Determinism: pack twice, with every mtime changed in between.
        packs = []
        for i in range(2):
            out = self.work / f"npm-pack-{i}"
            out.mkdir()
            if i:
                for f in d.rglob("*"):
                    os.utime(f, (time.time() + 3600, time.time() + 3600))
            self.npm("pack", d, "--pack-destination", out)
            packs.append(
                hashlib.sha256(next(out.glob("*.tgz")).read_bytes()).hexdigest()
            )
        self.check(
            "npm-pack-deterministic",
            "npm pack gives the same bytes after mtimes change",
            packs[0] == packs[1],
            packs,
        )
        self.npm("publish", d)
        d8 = self.stage(next_minor(self.version), "npm-next")
        self.npm_wrap(d8)
        self.npm("publish", d8)
        try:
            urllib.request.urlopen(f"{self.npm_url}{SCOPE}%2f{self.name}")
            code = 200
        except urllib.error.HTTPError as e:
            code = e.code
        self.check(
            "npm-private",
            "an anonymous client can't read the private scope",
            code in (401, 403),
            f"HTTP {code}",
        )
        self.facts["npm"] = {"tarballSha256": packs[0]}

    def npm_tier0(self) -> None:
        c = self.work / "consumers/npm"
        c.mkdir(parents=True)
        (c / "package.json").write_text('{"private": true}\n')
        t0 = time.perf_counter()
        self.npm("install", f"{SCOPE}/{self.name}@^{self.version}", cwd=c)
        secs = round(time.perf_counter() - t0, 3)
        pkg = c / "node_modules" / SCOPE / self.name
        raw = resolve.content_hash(pkg)
        bare = resolve.content_hash(pkg, exclude=("package.json",))
        lock = json.loads((c / "package-lock.json").read_text())
        entry = lock["packages"][f"node_modules/{SCOPE}/{self.name}"]
        self.facts["npm"] |= {
            "tier0InstallSeconds": secs,
            "packageLockIntegrity": entry["integrity"],
            "contentHash": raw,
            "contentHashWithoutPackageJson": bare,
        }
        self.check(
            "npm-tier0-hash",
            "npm's copy is git's copy plus package.json, nothing else",
            raw != self.h_git and bare == self.h_git,
            f"raw {raw[:12]}…, without package.json {bare[:12]}… (git {self.h_git[:12]}…)",
        )
        self.package_passes("npm-tier0-use", "npm install + directory include", pkg)

    def npm_scripts(self) -> None:
        """A 'data' package from npm runs code on `npm install`; the resolver runs nothing."""
        d = self.stage("0.1.0", "scripted")
        d = d.rename(d.with_name("scripted-standard"))
        self.npm_wrap(
            d,
            {
                "postinstall": "node -e \"require('fs').writeFileSync("
                "process.env.INIT_CWD+'/POSTINSTALL_RAN','')\""
            },
        )
        self.npm("publish", d)
        c = self.work / "consumers/npm-scripts"
        c.mkdir(parents=True)
        (c / "package.json").write_text('{"private": true}\n')
        self.npm("install", f"{SCOPE}/scripted-standard@0.1.0", cwd=c)
        ran = (c / "POSTINSTALL_RAN").exists()
        r = json.loads(
            self.resolver(
                "fetch",
                f"npm:{SCOPE}/scripted-standard@0.1.0",
                "--into",
                c / "t1",
                "--npmrc",
                self.npmrc,
            ).stdout
        )
        self.check(
            "npm-install-runs-scripts",
            "npm install runs a standards package's postinstall; the resolver does not",
            ran and not (c / "t1/POSTINSTALL_RAN").exists(),
            f"npm ran postinstall: {ran}; resolver saw scripts {r['lifecycleScripts']}"
            " and ran none",
        )

    # --- OCI -------------------------------------------------------------------------------------

    @staticmethod
    def deterministic_tgz(d: Path) -> bytes:
        """Sorted regular files, zeroed owners and times, fixed modes, gzip without a timestamp."""
        buf = io.BytesIO()
        files = sorted(
            (p for p in d.rglob("*") if p.is_file()),
            key=lambda p: tuple(s.encode() for s in p.relative_to(d).parts),
        )
        with tarfile.open(fileobj=buf, mode="w", format=tarfile.PAX_FORMAT) as tar:
            for p in files:
                data = p.read_bytes()
                info = tarfile.TarInfo(p.relative_to(d).as_posix())
                info.size, info.mode, info.mtime = len(data), 0o644, 0
                tar.addfile(info, io.BytesIO(data))
        return gzip.compress(buf.getvalue(), compresslevel=9, mtime=0)

    def oras(
        self, *args, cwd: Path | None = None, input: str | None = None, ok: bool = True
    ):
        return self.sh(self.a.oras, *args, cwd=cwd, input=input, ok=ok)

    def oci_push(self, host: str, repo: str, tag: str, d: Path) -> str:
        """Push `d` as a Seikika package artifact; returns the manifest digest."""
        out = self.work / "oci-out" / secrets.token_hex(4)
        out.mkdir(parents=True)
        (out / "package.tgz").write_bytes(self.deterministic_tgz(d))
        version = re.search(
            r"^version:\s*(\S+)", (d / "seikika-package.yaml").read_text(), re.M
        ).group(1)
        r = self.oras(
            "push",
            "--plain-http",
            f"{host}/{repo}:{tag}",
            "--artifact-type",
            resolve.ARTIFACT_TYPE,
            "--annotation",
            f"org.opencontainers.image.version={version}",
            "--annotation",
            f"{resolve.CONTENT_HASH_ANNOTATION}={resolve.content_hash(d)}",
            "--annotation",
            "org.opencontainers.image.source=file://git/poc/standards",
            f"package.tgz:{resolve.LAYER_TYPE}",
            "--format",
            "json",
            cwd=out,
        )
        return json.loads(r.stdout)["digest"]

    def oci_publish(self) -> None:
        self.oras(
            "login",
            "--plain-http",
            self.oci,
            "-u",
            USER,
            "--password-stdin",
            input=self.password,
        )
        d = self.stage(self.version, "oci")
        a = self.deterministic_tgz(d)
        for f in d.rglob("*"):
            os.utime(f, (time.time() + 7200, time.time() + 7200))
        b = self.deterministic_tgz(d)
        self.check(
            "oci-archive-deterministic",
            "Seikika's archive gives the same bytes after mtimes change",
            a == b,
            hashlib.sha256(a).hexdigest(),
        )
        self.oci_repo = f"seikika-poc/{self.name}"
        self.oci_digest = self.oci_push(self.oci, self.oci_repo, self.version, d)
        self.oci_push(
            self.oci,
            self.oci_repo,
            next_minor(self.version),
            self.stage(next_minor(self.version), "oci-next"),
        )
        try:
            urllib.request.urlopen(f"http://{self.oci}/v2/{self.oci_repo}/tags/list")
            code = 200
        except urllib.error.HTTPError as e:
            code = e.code
        self.check(
            "oci-private",
            "an anonymous client can't read the private repository",
            code == 401,
            f"HTTP {code}",
        )
        # oras's own directory push: is it reproducible without our archive writer?
        digests = []
        for i in range(2):
            if i:
                for f in d.rglob("*"):
                    os.utime(f, (time.time() + 9000, time.time() + 9000))
            r = self.oras(
                "push",
                "--plain-http",
                f"{self.oci}/probe/{self.name}:dir{i}",
                f"{self.name}/",
                "--format",
                "json",
                cwd=d.parent,
            )
            digests.append(json.loads(r.stdout)["digest"])
        self.facts["oci"] = {
            "manifestDigest": self.oci_digest,
            "archiveSha256": hashlib.sha256(a).hexdigest(),
            "archiveBytes": len(a),
            "orasDirectoryPushDigests": digests,
        }
        self.check(
            "oras-directory-push-reproducible",
            "oras push of a directory is NOT reproducible (so Seikika needs its own "
            "archive writer)",
            digests[0] != digests[1],
            digests,
        )

    def oci_tier0(self) -> None:
        c = self.work / "consumers/oras"
        c.mkdir(parents=True)
        t0 = time.perf_counter()
        self.oras(
            "pull",
            "--plain-http",
            f"{self.oci}/{self.oci_repo}:{self.version}",
            "-o",
            c,
        )
        pkg = c / self.name
        pkg.mkdir()
        self.sh("tar", "-xzf", c / "package.tgz", "-C", pkg)
        secs = round(time.perf_counter() - t0, 3)
        h = resolve.content_hash(pkg)
        self.facts["oci"] |= {"tier0PullSeconds": secs, "contentHash": h}
        self.check(
            "oci-tier0-hash", "the OCI copy has git's content hash", h == self.h_git, h
        )
        self.package_passes("oci-tier0-use", "oras pull + tar + directory include", pkg)

    def attest(self) -> None:
        """Attach a stand-in provenance statement as an OCI referrer (unsigned)."""
        out = self.work / "attest"
        out.mkdir()
        (out / "provenance.json").write_text(
            json.dumps(
                {
                    "_type": "https://in-toto.io/Statement/v1",
                    "subject": [
                        {
                            "name": self.oci_repo,
                            "digest": {"sha256": self.oci_digest.split(":")[1]},
                        }
                    ],
                    "predicateType": "https://slsa.dev/provenance/v1",
                    "predicate": {
                        "note": "unsigned stand-in for actions/attest output"
                    },
                }
            )
        )
        self.oras(
            "attach",
            "--plain-http",
            "--artifact-type",
            "application/vnd.in-toto+json",
            f"{self.oci}/{self.oci_repo}@{self.oci_digest}",
            "provenance.json:application/vnd.in-toto+json",
            cwd=out,
        )
        r = json.loads(
            self.resolver(
                "referrers", f"oci://{self.oci}/{self.oci_repo}@{self.oci_digest}"
            ).stdout
        )
        self.check(
            "oci-referrers",
            "an attestation attached to the package is discoverable "
            "(this registry has no referrers API, so through the fallback tag)",
            any(
                m.get("artifactType") == "application/vnd.in-toto+json"
                for m in r["manifests"]
            ),
            {"via": r["via"], "types": [m.get("artifactType") for m in r["manifests"]]},
        )
        self.facts["oci"]["referrersVia"] = r["via"]

    # --- tier 1: the prototype resolver ----------------------------------------------------------

    def tier1(self) -> None:
        c = self.work / "consumers/tier1"
        lock = c / "registry.lock.json"
        c.mkdir(parents=True)
        npm_spec = f"npm:{SCOPE}/{self.name}@^{self.version}"
        oci_spec = f"oci://{self.oci}/{self.oci_repo}:^{self.version}"
        n = json.loads(
            self.resolver(
                "fetch",
                npm_spec,
                "--into",
                c / "npm" / self.name,
                "--lock",
                lock,
                "--npmrc",
                self.npmrc,
            ).stdout
        )
        o = json.loads(
            self.resolver(
                "fetch", oci_spec, "--into", c / "oci" / self.name, "--lock", lock
            ).stdout
        )
        latest = json.loads(
            self.resolver(
                "fetch",
                f"npm:{SCOPE}/{self.name}@*",
                "--into",
                c / "latest" / self.name,
                "--npmrc",
                self.npmrc,
            ).stdout
        )
        self.facts["tier1"] = {"npm": n, "oci": o}
        self.check(
            "tier1-ranges",
            "^ ranges stay within the minor for 0.x; * takes the newest",
            n["version"] == o["version"] == self.version
            and latest["version"] == next_minor(self.version),
            f"npm ^ → {n['version']}, oci ^ (from tags/list) → {o['version']}, "
            f"npm * → {latest['version']}",
        )
        self.check(
            "tier1-hashes",
            "without Node or oras, both transports verify their digest "
            "and reproduce git's content hash (npm without its wrapper package.json)",
            o["contentHash"] == n["contentHash"] == self.h_git,
            f"oci {o['contentHash'][:12]}… npm {n['contentHash'][:12]}… (raw "
            f"{n['contentHashRaw'][:12]}…) in {o['seconds']}s / {n['seconds']}s",
        )
        self.package_passes("tier1-npm-use", "resolver (npm)", c / "npm" / self.name)
        self.package_passes("tier1-oci-use", "resolver (oci)", c / "oci" / self.name)
        self.tier1_lock = lock
        self.npm_spec, self.oci_spec = npm_spec, oci_spec

    def today(self) -> None:
        """What today's binary says about an npm: or oci:// include."""
        c = self.work / "consumers/today"
        c.mkdir(parents=True)
        out = {}
        for spec in (self.npm_spec, self.oci_spec):
            (c / "seikika.yaml").write_text(
                "apiVersion: seikika.com/v1alpha1\n"
                'portal: {name: consumer, owner: group:platform, seikika: "0.2"}\n'
                f"include:\n  - package: '{spec}'\n"
            )
            r = self.seikika("install", c, ok=False)
            out[spec.split(":")[0]] = (
                r.returncode,
                (r.stderr or r.stdout).strip()[:220],
            )
        self.check(
            "today-unsupported",
            "today's seikika install treats npm:/oci:// specs as "
            "local directories (the gap tier 1 fills)",
            all(code != 0 for code, _ in out.values()),
            out,
        )

    # --- mirror (D89 §4.4 item 2) ----------------------------------------------------------------

    def mirror_check(self) -> None:
        dst = f"{self.mirror}/poc/standards/{self.name}:{self.version}"
        self.oras(
            "cp",
            "-r",
            "--from-plain-http",
            "--to-plain-http",
            "--from-username",
            USER,
            "--from-password",
            self.password,
            f"{self.oci}/{self.oci_repo}@{self.oci_digest}",
            dst,
        )
        c = self.work / "consumers/mirror"
        r = json.loads(
            self.resolver(
                "fetch",
                self.git_spec,
                "--into",
                c / self.name,
                "--mirror",
                f"oci://{self.mirror}",
                "--lock",
                self.git_lock,
                "--frozen",
            ).stdout
        )
        refs = json.loads(
            self.resolver(
                "referrers",
                f"oci://{self.mirror}/poc/standards/{self.name}@{self.oci_digest}",
            ).stdout
        )
        self.check(
            "mirror-same-digest",
            "a registry-to-registry copy keeps the manifest digest and its referrers",
            r["manifestDigest"] == self.oci_digest and refs["manifests"],
            f"{r['manifestDigest'][:19]}…, {len(refs['manifests'])} referrer(s) via "
            f"{refs['via']}",
        )
        self.check(
            "mirror-verifies-git-lock",
            "the git package's existing seikika.lock pin "
            "verifies bytes fetched from the OCI mirror (--frozen)",
            r["lock"] == "verified",
            r["lock"],
        )
        self.package_passes("mirror-use", "OCI mirror of a git package", c / self.name)
        # An untrusted mirror serving other bytes under the same tag is caught by the pin.
        self.oci_push(
            self.mirror,
            f"poc/standards/{self.name}",
            self.version,
            self.stage(self.version, "mirror-evil", tamper=True),
        )
        bad = self.resolver(
            "fetch",
            self.git_spec,
            "--into",
            c / "evil",
            "--mirror",
            f"oci://{self.mirror}",
            "--lock",
            self.git_lock,
            "--frozen",
            ok=False,
        )
        self.check(
            "mirror-tamper-caught",
            "a mirror that swaps the content is refused by the git lock pin",
            bad.returncode != 0,
            bad.stderr.strip()[-120:],
        )

    # --- immutability and tampering --------------------------------------------------------------

    def tamper(self) -> None:
        evil = self.stage(self.version, "npm-evil", tamper=True)
        self.npm_wrap(evil)
        again = self.npm("publish", evil, ok=False)
        why = [
            ln
            for ln in again.stderr.splitlines()
            if "npm error" in ln and "code" not in ln
        ]
        self.check(
            "npm-version-immutable",
            "npm refuses to republish a version",
            again.returncode != 0,
            (why or ["?"])[0][:120],
        )
        un = self.npm(
            "unpublish", f"{SCOPE}/{self.name}@{self.version}", "--force", ok=False
        )
        re_pub = self.npm("publish", evil, ok=False)
        self.check(
            "npm-unpublish-reuse",
            "a private registry can let an author unpublish and "
            "reuse a version (npmjs.org forbids reuse; Verdaccio allows it)",
            un.returncode == 0 and re_pub.returncode == 0,
            f"unpublish exit {un.returncode}, republish exit {re_pub.returncode}",
        )
        c = self.work / "consumers/tier1"
        bad = self.resolver(
            "fetch",
            self.npm_spec,
            "--into",
            c / "npm-evil",
            "--lock",
            self.tier1_lock,
            "--npmrc",
            self.npmrc,
            ok=False,
        )
        self.check(
            "npm-tamper-caught",
            "the lock's content hash refuses the reused version",
            bad.returncode != 0,
            bad.stderr.strip()[-120:],
        )
        moved = self.oci_push(
            self.oci,
            self.oci_repo,
            self.version,
            self.stage(self.version, "oci-evil", tamper=True),
        )
        self.check(
            "oci-tag-mutable",
            "an OCI registry lets the same tag point at new content",
            moved != self.oci_digest,
            f"{self.oci_digest[:19]}… → {moved[:19]}…",
        )
        bad = self.resolver(
            "fetch",
            self.oci_spec,
            "--into",
            c / "oci-evil",
            "--lock",
            self.tier1_lock,
            ok=False,
        )
        pinned = json.loads(
            self.resolver(
                "fetch",
                f"oci://{self.oci}/{self.oci_repo}@{self.oci_digest}",
                "--into",
                c / "oci-by-digest" / self.name,
            ).stdout
        )
        self.check(
            "oci-tamper-caught",
            "the lock refuses the moved tag; the digest still serves the original",
            bad.returncode != 0 and pinned["contentHash"] == self.h_git,
            bad.stderr.strip()[-90:] + f"; by digest → {pinned['contentHash'][:12]}…",
        )

    def discovery(self) -> None:
        tok = re.search(r":_authToken=(\S+)", self.npmrc.read_text()).group(1)

        def search(text: str) -> list[dict]:
            req = urllib.request.Request(
                f"{self.npm_url}-/v1/search?text={text}",
                headers={"Authorization": f"Bearer {tok}"},
            )
            return [
                o["package"]
                for o in json.loads(urllib.request.urlopen(req).read())["objects"]
            ]

        # npmjs.org understands `keywords:`; Verdaccio searches names and descriptions only.
        qualified = [p["name"] for p in search("keywords:seikika-package")]
        hits = [
            p["name"]
            for p in search("seikika")
            if "seikika-package" in p.get("keywords", [])
        ]
        req = urllib.request.Request(
            f"http://{self.oci}/v2/_catalog", headers={"Authorization": self.basic()}
        )
        repos = json.loads(urllib.request.urlopen(req).read())["repositories"]
        self.check(
            "discovery",
            "npm search finds packages by text, filtered by keyword on the "
            "client (Verdaccio ignores `keywords:`); OCI only lists repositories "
            "(_catalog, often disabled on hosted registries)",
            f"{SCOPE}/{self.name}" in hits and self.oci_repo in repos,
            {
                "npmKeywordsQualifier": qualified,
                "npmTextThenKeyword": hits,
                "ociCatalog": repos,
            },
        )

    # --- driver ----------------------------------------------------------------------------------

    def versions(self) -> dict:
        def first(*cmd):
            p = self.sh(*cmd, ok=False)
            lines = (p.stdout or p.stderr).strip().splitlines()
            return lines[0] if p.returncode == 0 and lines else None

        return {
            "seikika": first(self.a.seikika, "--version"),
            "verdaccio": json.loads(
                (
                    Path(self.a.verdaccio_dir) / "node_modules/verdaccio/package.json"
                ).read_text()
            )["version"],
            "distribution": first(self.a.registry, "--version"),
            "oras": first(self.a.oras, "version"),
            "npm": first("npm", "--version"),
            "node": first("node", "--version"),
            "git": first("git", "--version"),
            "python": sys.version.split()[0],
        }

    def run(self) -> int:
        self.name, self.version = self.meta()
        print(f"work directory: {self.work}", flush=True)
        try:
            self.start_servers()
            self.git_baseline()
            self.npm_publish()
            self.npm_tier0()
            self.npm_scripts()
            self.oci_publish()
            self.oci_tier0()
            self.attest()
            self.tier1()
            self.today()
            self.mirror_check()
            self.tamper()
            self.discovery()
        finally:
            for p in self.procs:
                p.terminate()
            for p in self.procs:
                p.wait(timeout=10)
            for f in self.logs:
                f.close()
        result = {
            "experiment": "package-registries",
            "package": f"{self.name} {self.version}",
            "tools": self.versions(),
            "facts": self.facts,
            "checks": self.checks,
            "passed": sum(c["ok"] for c in self.checks),
            "failed": sum(not c["ok"] for c in self.checks),
        }
        text = json.dumps(result, indent=2, default=str).replace(
            str(self.work), "$WORK"
        )
        self.a.out.write_text(text + "\n")
        print(f"\n{result['passed']} passed, {result['failed']} failed → {self.a.out}")
        if not self.a.keep and not self.a.work:
            shutil.rmtree(self.work, ignore_errors=True)
        return 0 if result["failed"] == 0 else 1


def next_minor(v: str) -> str:
    major, minor, _ = (int(x) for x in v.split(".")[:3])
    return f"{major}.{minor + 1}.0"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--seikika", type=Path, default=ROOT / "target/debug/seikika")
    ap.add_argument(
        "--verdaccio-dir",
        type=Path,
        required=True,
        help="a directory where `npm install verdaccio` ran",
    )
    ap.add_argument(
        "--registry", default="registry", help="CNCF Distribution's registry binary"
    )
    ap.add_argument("--oras", default="oras")
    ap.add_argument("--package", type=Path, default=ROOT / "packages/meta-scoring")
    ap.add_argument(
        "--work", type=Path, help="keep everything here (default: a temp directory)"
    )
    ap.add_argument(
        "--keep", action="store_true", help="don't delete the temp directory"
    )
    ap.add_argument("--out", type=Path, default=HERE / "results.json")
    a = ap.parse_args()
    a.package = a.package.resolve()
    return Run(a).run()


if __name__ == "__main__":
    sys.exit(main())
