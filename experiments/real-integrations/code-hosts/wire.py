"""Speak to the git-files connector as a portal does, and count what it asks a host."""

import http.client
import http.server
import json
import os
import ssl
import subprocess
import threading
import urllib.parse

FEATURES = ["open", "retry", "progress", "snapshot_complete", "connector_state"]


class Connector:
    """One running connector. It keeps what it learned between reads, as in a portal."""

    def __init__(self, binary, config, env=None, state=None):
        clean = {k: v for k, v in os.environ.items() if not k.endswith("_TOKEN")}
        clean["SEIKIKA_CONNECTOR_CONFIG"] = json.dumps(config)
        self.process = subprocess.Popen(
            [binary],
            env={**clean, **(env or {})},
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        self.asked = 0
        self.register = self._line()
        welcome = {
            "type": "welcome",
            "protocol": "v1",
            "seikika": "test",
            "features": FEATURES,
        }
        self._send({**welcome, **({"state": state} if state else {})})

    def _line(self):
        line = self.process.stdout.readline()
        if not line:
            raise RuntimeError(f"the connector ended: {self.process.stderr.read()}")
        return json.loads(line)

    def _send(self, message):
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()

    def ask(self, **command):
        """Send a command and collect its answer."""
        self.asked += 1
        head = {
            "type": "command",
            "command_id": f"cmd_{self.asked}",
            "reason": "test",
            "priority": "interactive",
            "deadline": "2099-01-01T00:00:00Z",
        }
        self._send({**head, **command})
        answer = {"records": {}, "logs": [], "closed": [], "missing": [], "state": None}
        while True:
            message = self._line()
            kind = message["type"]
            if kind == "record":
                answer["records"][message["externalId"]] = message["data"]
            elif kind == "log":
                answer["logs"].append(message["message"])
            elif kind == "snapshot_complete":
                answer["closed"].append(message["kind"])
            elif kind == "not_found":
                answer["missing"].append(message["externalId"])
            elif kind == "state":
                answer["state"] = message["cursor"]
            elif kind == "complete":
                answer["status"] = message["status"]
                answer["errors"] = message.get("errors", [])
                return answer

    def resync(self, *kinds, priority="interactive"):
        return self.ask(command="resync", kinds=list(kinds), priority=priority)

    def close(self):
        self.process.kill()
        self.process.wait()


class Counter:
    """A proxy in front of `target`, under the path `/prefix`, that notes each request.

    With `certificate`, a PEM file with a key, it speaks TLS as a server of a company's own does.
    """

    def __init__(self, target, prefix="", certificate=None):
        self.seen = []
        upstream = urllib.parse.urlsplit(target)
        counter = self

        class Handler(http.server.BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def forward(self):
                path = self.path.removeprefix(prefix)
                counter.seen.append(f"{self.command} {path}")
                size = int(self.headers.get("content-length") or 0)
                headers = {k: v for k, v in self.headers.items() if k.lower() != "host"}
                headers["Host"] = upstream.netloc
                link = http.client.HTTPConnection(upstream.netloc, timeout=60)
                link.request(self.command, path, self.rfile.read(size), headers)
                answer = link.getresponse()
                body = answer.read()
                self.send_response(answer.status)
                for name, value in answer.getheaders():
                    if name.lower() not in (
                        "transfer-encoding",
                        "content-length",
                        "connection",
                    ):
                        self.send_header(name, value)
                self.send_header("content-length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            do_GET = do_POST = forward

            def log_message(self, *_):
                pass

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        # A failed read stops asking, and the answers under way have nobody to go to.
        self.server.handle_error = lambda *_: None
        scheme = "http"
        if certificate:
            context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            context.minimum_version = ssl.TLSVersion.TLSv1_2
            context.load_cert_chain(certificate)
            self.server.socket = context.wrap_socket(
                self.server.socket, server_side=True
            )
            scheme = "https"
        self.url = f"{scheme}://localhost:{self.server.server_port}{prefix}"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def take(self):
        """The requests since the last call."""
        seen, self.seen = self.seen, []
        return seen


def check(what, truth, detail=""):
    """Print one line of the result, and stop at the first that is wrong."""
    print(f"{'ok  ' if truth else 'FAIL'} {what}", flush=True)
    if not truth:
        raise SystemExit(f"{what}: {detail}")
