"""Exercise signed dataset recovery on a disposable loopback Garage server.

Use Python 3.11+, OpenSSL, Garage 2.1.0 and AWS CLI 1.46.3 on Linux.
Run the script directly. No external endpoint, bucket or key is accepted.
"""

import http.client
import http.server
import json
import os
from pathlib import Path
import secrets
import shlex
import shutil
import socket
import ssl
import subprocess
import threading
import time
import unittest

import sign


HOST = "127.0.0.1"


def reserve_port():
    with socket.socket() as s:
        s.bind((HOST, 0))
        return s.getsockname()[1]


class Download(http.server.BaseHTTPRequestHandler):
    """Terminate TLS on loopback and optionally cut the real S3 response short."""

    def do_GET(self):
        conn = http.client.HTTPConnection(HOST, self.server.port, timeout=5)
        try:
            conn.request(self.command, self.path, headers=dict(self.headers))
            response = conn.getresponse()
            self.server.responses.append(response.status)
            self.send_response_only(response.status)
            for name, value in response.getheaders():
                if name.lower() not in ("connection", "transfer-encoding"):
                    self.send_header(name, value)
            self.end_headers()
            body = response.read()
            if self.server.interrupt and response.status == 200 and body:
                self.server.cuts += 1
                body = body[: len(body) // 2]
            self.wfile.write(body)
        finally:
            conn.close()

    do_HEAD = do_GET


class Storage(sign.SignedTree):
    """Use the same publisher keys, grants and score checks as the directory test."""

    def report(self, *args):
        if "--dataset" not in args:
            return super().report(*args)
        return subprocess.run(
            [*sign.JOBS, *args],
            cwd=self.root,
            env=self.reader,
            capture_output=True,
            timeout=90,
            text=True,
        )

    def admin(self, *args):
        return subprocess.check_output(
            [*self.garage, *args],
            cwd=self.root,
            env=self.env,
            stderr=subprocess.PIPE,
            timeout=8,
            text=True,
        )

    def credentials(self, name, access):
        output = self.admin("key", "create", name)
        key = dict(
            line.strip().split(": ", 1) for line in output.splitlines() if ": " in line
        )
        self.admin("bucket", "allow", "inventory", access, "--key", name)
        return {
            **self.env,
            "AWS_ACCESS_KEY_ID": key["Key ID"].strip(),
            "AWS_SECRET_ACCESS_KEY": key["Secret key"].strip(),
            "AWS_DEFAULT_REGION": "garage",
            "AWS_EC2_METADATA_DISABLED": "true",
        }

    def upload(self, part, denied=False):
        result = subprocess.run(
            [
                "aws",
                "--endpoint-url",
                f"http://{HOST}:{self.port}",
                "s3",
                "cp",
                str(part),
                "s3://inventory/run-17/",
                "--only-show-errors",
            ],
            cwd=self.root,
            env=self.reader if denied else self.writer,
            capture_output=True,
            timeout=20,
        )
        if denied:
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(b"AccessDenied", result.stderr)
        else:
            self.assertEqual(result.returncode, 0, result.stderr)

    def start_store(self):
        self.env = {
            "PATH": os.environ["PATH"],
            "HOME": str(self.root),
            "RUST_LOG": "error",
        }
        self.port = rpc = reserve_port()
        while rpc == self.port:
            rpc = reserve_port()
        self.garage = ["garage", "-c", str(self.root / "garage.toml")]
        (self.root / "garage.toml").write_text(f"""
metadata_dir = "meta"
data_dir = "blocks"
db_engine = "sqlite"
replication_factor = 1
rpc_bind_addr = "{HOST}:{rpc}"
rpc_public_addr = "{HOST}:{rpc}"
rpc_secret = "{secrets.token_hex(32)}"
[s3_api]
s3_region = "garage"
api_bind_addr = "{HOST}:{self.port}"
""")
        proc = subprocess.Popen([*self.garage, "server"], cwd=self.root, env=self.env)
        self.addCleanup(self.stop_store, proc)
        for _ in range(100):
            self.assertIsNone(proc.poll(), "Garage exited during startup")
            try:
                socket.create_connection((HOST, self.port), timeout=0.1).close()
                break
            except OSError:
                time.sleep(0.05)
        else:
            self.fail("Garage did not start")
        node = self.admin("node", "id").split("@")[0].strip()
        self.admin("layout", "assign", "-z", "local", "-c", "1G", node)
        self.admin("layout", "apply", "--version", "1")
        self.admin("bucket", "create", "inventory")
        self.writer = self.credentials("writer", "--write")
        self.reader = self.credentials("reader", "--read")
        self.start_bridge()

    @staticmethod
    def stop_store(proc):
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
            raise

    def start_bridge(self):
        cert = self.root / "ca.pem"
        key = self.root / "tls.key"
        subprocess.run(
            [
                "openssl",
                "req",
                "-x509",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-keyout",
                key,
                "-out",
                cert,
                "-days",
                "1",
                "-subj",
                f"/CN={HOST}",
                "-addext",
                f"subjectAltName=IP:{HOST}",
            ],
            env=self.env,
            check=True,
            stderr=subprocess.PIPE,
        )
        context = ssl.create_default_context(ssl.Purpose.CLIENT_AUTH)
        context.minimum_version = ssl.TLSVersion.TLSv1_2
        context.load_cert_chain(cert, key)
        server = self.bridge = http.server.HTTPServer((HOST, 0), Download)
        self.addCleanup(server.server_close)
        server.port, server.cuts, server.interrupt = self.port, 0, False
        server.responses = []
        server.socket = context.wrap_socket(server.socket, server_side=True)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.shutdown)
        endpoint = f"https://{HOST}:{server.server_port}"
        (self.root / "origin.json").write_text(
            json.dumps(
                {
                    "kind": "s3",
                    "prefix": "s3://inventory/run-17",
                    "endpoint": endpoint,
                }
            )
        )
        # The adapter intentionally passes no ambient TLS or AWS configuration.
        # Supply the private CA to the actual AWS CLI in this test alone.
        aws = Path(shutil.which("aws")).absolute()
        wrapper = self.root / "bin" / "aws"
        wrapper.parent.mkdir()
        wrapper.write_text(
            "#!/bin/sh\nexec "
            + shlex.join([str(aws), "--ca-bundle", str(cert)])
            + ' "$@"\n'
        )
        wrapper.chmod(0o700)
        self.reader["PATH"] = str(wrapper.parent) + os.pathsep + self.env["PATH"]

    def test_signed_tree(self):
        self.start_store()
        cache = self.root / "cache"
        manifest = self.data / "dataset.json"
        # Signing changes the child manifest. Keep obsolete bytes private.
        names = {
            p["sha256"]
            for raw in (manifest.read_bytes(), self.sales)
            for p in json.loads(raw)["parts"]
        }
        for part in self.data.iterdir():
            if part.stem in names:
                self.upload(part)
        # Publication interrupted before the commit object. Even a reader
        # with the correct pin cannot score from just the uploaded parts.
        self.read("dataset adapter failed")
        self.assertEqual(self.bridge.responses[-1], 404)
        self.assertFalse(list(cache.iterdir()))
        self.upload(manifest)
        self.upload(manifest, denied=True)

        self.bridge.interrupt = True
        self.read("dataset adapter failed")
        self.assertGreater(self.bridge.cuts, 0)
        self.assertFalse(list(cache.iterdir()))
        self.bridge.interrupt = False
        self.read()
        self.assertEqual(cache.stat().st_mode & 0o777, 0o700)
        self.assertEqual({p.stem for p in cache.iterdir()}, names | {self.pin})
        self.bridge.responses.clear()

        # Storage revocation leaves local copies. Recheck publisher authority
        # on every read, including after restoring these same bytes.
        self.admin("bucket", "deny", "inventory", "--read", "--key", "reader")
        self.read()
        self.policy["revokedKeys"].append(self.policy["grants"]["./sales"]["key"])
        self.read("revoked or conflicting")
        self.enroll_sales("replacement.pem")
        self.read()
        self.assertFalse(self.bridge.responses)
        shutil.rmtree(cache)
        self.read("dataset adapter failed")
        self.assertEqual(self.bridge.responses[-1], 403)
        self.admin("bucket", "allow", "inventory", "--read", "--key", "reader")
        self.read()
        print("Refused incomplete uploads, interrupted reads and unauthorized access.")
        print("Rotated the publisher key and recovered after cache removal.")


if __name__ == "__main__":
    unittest.main()
