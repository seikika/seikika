#!/usr/bin/env python3
"""Check a Linux Seikika build's PORT authentication and confinement fallback."""

import ctypes
import errno
import json
import os
from pathlib import Path
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from urllib.error import HTTPError
from urllib.request import ProxyHandler, Request, build_opener


def without_landlock():
    """Give the child an older kernel's answer to Landlock setup."""
    seccomp = ctypes.CDLL("libseccomp.so.2")
    seccomp.seccomp_init.argtypes = [ctypes.c_uint32]
    seccomp.seccomp_init.restype = ctypes.c_void_p
    seccomp.seccomp_syscall_resolve_name.argtypes = [ctypes.c_char_p]
    seccomp.seccomp_rule_add.argtypes = [
        ctypes.c_void_p, ctypes.c_uint32, ctypes.c_int, ctypes.c_uint,
    ]
    seccomp.seccomp_load.argtypes = [ctypes.c_void_p]
    seccomp.seccomp_release.argtypes = [ctypes.c_void_p]
    seccomp.seccomp_release.restype = None
    allow, return_errno = 0x7FFF0000, 0x00050000
    ruleset = seccomp.seccomp_init(allow)
    if not ruleset:
        raise RuntimeError("could not create the smoke test seccomp filter")
    try:
        syscall = seccomp.seccomp_syscall_resolve_name(b"landlock_create_ruleset")
        if syscall < 0 or seccomp.seccomp_rule_add(ruleset, return_errno | errno.ENOSYS, syscall, 0):
            raise RuntimeError("could not simulate unavailable Landlock")
        if seccomp.seccomp_load(ruleset):
            raise RuntimeError("could not install the smoke test seccomp filter")
    finally:
        seccomp.seccomp_release(ruleset)


def free_port():
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


def request(port, path, *, body=None, token=None):
    headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    req = Request(f"http://127.0.0.1:{port}{path}", data=body, headers=headers)
    try:
        with build_opener(ProxyHandler({})).open(req, timeout=2) as response:
            return response.status, response.read()
    except HTTPError as response:
        with response:
            return response.code, response.read()


def wait_ready(server, port, expected):
    deadline = time.monotonic() + 20
    last = None
    while time.monotonic() < deadline and server.poll() is None:
        try:
            status, data = request(port, "/readyz")
            if status == 200:
                last = json.loads(data)["connectors"]
                if last == expected:
                    return
        except OSError:
            pass
        time.sleep(0.1)
    raise AssertionError(f"expected connector readiness {expected}, got {last}")


def check_port_mode(command, env, directory, mode, token):
    port = free_port()
    # git-files and the two connectors the core adds to every portal (reserved kinds): without
    # Landlock, required confinement refuses all three and best-effort runs all three unconfined.
    connectors = 3
    expected = {"confinement": mode, "refused": connectors * (mode == "required"),
                "unconfined": connectors * (mode == "best-effort"),
                # A refused connector never reads, so it must not count as one that still does.
                "reading": 0}
    with (directory / f"{mode}.log").open("w+") as log:
        server = subprocess.Popen(
            command, env={**env, "PORT": str(port), "SEIKIKA_CONNECTOR_CONFINEMENT": mode},
            stdout=log, stderr=log, preexec_fn=without_landlock,
        )
        try:
            wait_ready(server, port, expected)
            assert request(port, "/v1/me")[0] == 401, "anonymous REST request must be refused"
            body = b'{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}'
            assert request(port, "/mcp", body=body)[0] == 401, "anonymous MCP request must be refused"
            status, identity = request(port, "/v1/me", token=token)
            assert status == 200 and json.loads(identity)["user"] == "user:smoke", "valid token must authenticate"
            log.seek(0)
            startup = log.read()
            assert f"0.0.0.0:{port}" in startup, "PORT must bind all interfaces"
            assert '"Token" auth' in startup, "PORT must default to token authentication"
        except Exception:
            log.seek(0)
            print(log.read(), file=sys.stderr)
            raise
        finally:
            if server.poll() is None:
                server.terminate()
                try:
                    server.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    server.kill()
                    server.wait()
    print(f"PASS PORT authentication and connector readiness ({mode})")


def main(binary):
    root = Path(__file__).resolve().parents[1]
    openfga = os.environ.get("SEIKIKA_OPENFGA_BIN") or shutil.which("openfga")
    if not openfga:
        raise SystemExit("set SEIKIKA_OPENFGA_BIN to the pinned OpenFGA binary")
    with tempfile.TemporaryDirectory(prefix="seikika-security-") as tmp:
        directory = Path(tmp)
        repositories = directory / "repositories"
        repositories.mkdir()
        shutil.copyfile(root / "examples/reference-portal/authz/model.fga", directory / "model.fga")
        manifest = {
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "security-smoke", "owner": "group:maintainers", "seikika": "0.1"},
            "authz": {"model": "model.fga", "tuples": []},
            "kinds": [{
                "name": "Repository", "identityFrom": ["connector:git-files"],
                "fields": {}, "sources": {"default": ["connector:git-files"]},
                "map": [{"from": "git-files/catalog-info", "id": "'repository:' + record.repo", "set": "{}"}],
            }],
            "connectors": [{
                "name": "git-files", "package": "builtin:git-files", "runtime": "in-image",
                "config": {"org": "local", "root": str(repositories)}, "records": ["catalog-info"],
            }],
        }
        (directory / "seikika.yaml").write_text(json.dumps(manifest), encoding="utf-8")
        command = [Path(binary).resolve(), "serve", directory]
        token = f"tbx_{secrets.token_urlsafe(24)}"
        env = {
            "PATH": os.environ.get("PATH", os.defpath),
            "SEIKIKA_OPENFGA_BIN": openfga,
            "SEIKIKA_STATE_DIR": str(directory / "state"),
            "SEIKIKA_PATS": f"smoke={token}",
            "RUST_LOG": "info",
        }
        refused = subprocess.run(
            command, env={**env, "PORT": str(free_port()), "SEIKIKA_AUTH_MODE": "dev"},
            capture_output=True, text=True, timeout=20,
        )
        assert refused.returncode == 2 and "SEIKIKA_ALLOW_DEV_AUTH_OFF_LOOPBACK" in refused.stderr, refused.stderr
        print("PASS unacknowledged off-loopback development authentication is refused")
        for mode in ("required", "best-effort"):
            check_port_mode(command, env, directory, mode, token)

        del manifest["authz"]
        (directory / "seikika.yaml").write_text(json.dumps(manifest), encoding="utf-8")
        no_model = {**env, "SEIKIKA_OPENFGA_BIN": str(directory / "absent")}
        refused = subprocess.run(command, env={**no_model, "PORT": str(free_port())},
                                 capture_output=True, text=True, timeout=20)
        assert refused.returncode == 2 and "SEIKIKA_ALLOW_UNRESTRICTED" in refused.stderr, refused.stderr
        check_port_mode(command, {**no_model, "SEIKIKA_ALLOW_UNRESTRICTED": "1"},
                        directory, "best-effort", token)
        print("PASS model-free shared serving requires explicit unrestricted access")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(f"usage: {sys.argv[0]} SEIKIKA_BINARY, for example target/debug/seikika")
    main(sys.argv[1])
