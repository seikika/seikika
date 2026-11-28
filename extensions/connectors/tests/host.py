"""Loopback services for connector simulations. Each caller supplies its portal and child environment."""

from contextlib import contextmanager, suppress
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
import signal
import socket
import subprocess
import sys
import threading
import time
from urllib.error import URLError
from urllib.request import ProxyHandler, Request, build_opener

local_http = build_opener(ProxyHandler({}))


class JsonHandler(BaseHTTPRequestHandler):
    def send_json(self, status, payload):
        body = json.dumps(payload).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        try:
            self.wfile.write(body)
        except (BrokenPipeError, ConnectionResetError):
            # Timeout scenarios intentionally disconnect before the response is ready.
            pass

    def log_message(self, *args):
        pass


@contextmanager
def http_fixture(handler):
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}"
        finally:
            server.shutdown()
            thread.join()


def api(base, path, method="GET"):
    request = Request(base + path, method=method, headers={"x-seikika-user": "reader"})
    with local_http.open(request, timeout=15) as response:
        return json.load(response)


def wait_for(check, timeout=10):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            value = check()
            if value:
                return value
        except (URLError, FileNotFoundError, json.JSONDecodeError):
            pass
        time.sleep(0.1)
    raise AssertionError("host did not reach the expected state before the deadline")


@contextmanager
def serve(cli, portal, work, env):
    """Start the CLI on loopback, wait for HTTP, and reap it on success or failure."""
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        addr = f"127.0.0.1:{sock.getsockname()[1]}"
    base = "http://" + addr
    with (work / "serve.log").open("w+b") as log:
        server = subprocess.Popen(
            [cli, "serve", portal, "--listen", addr],
            cwd=work,
            env=env,
            stdout=log,
            stderr=log,
            start_new_session=os.name == "posix",
        )

        def listening():
            if server.poll() is not None:
                raise RuntimeError(
                    f"seikika serve exited with status {server.returncode}"
                )
            with local_http.open(base + "/healthz", timeout=1) as response:
                return response.status == 200

        try:
            wait_for(listening, 20)
            yield base
        except BaseException:
            log.seek(max(0, log.seek(0, os.SEEK_END) - 3000))
            print(log.read().decode(errors="replace"), file=sys.stderr)
            raise
        finally:
            if os.name == "posix":
                # A host can exit before one of its connector processes.
                with suppress(ProcessLookupError):
                    os.killpg(server.pid, signal.SIGTERM)
                with suppress(subprocess.TimeoutExpired):
                    server.wait(timeout=5)
                with suppress(ProcessLookupError):
                    os.killpg(server.pid, signal.SIGKILL)
            else:
                server.terminate()
                try:
                    server.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    server.kill()
            server.wait()
