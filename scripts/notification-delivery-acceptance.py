#!/usr/bin/env python3
"""Send portal notifications by email and webhook from two instances that share PostgreSQL.

The mail server and the receivers are stand-ins on this machine with a certificate authority made
for the run, so nothing is sent to anyone. Needs openssl, psql and SEIKIKA_OPENFGA_BIN.
Usage: notification-delivery-acceptance.py SEIKIKA_BINARY DISPOSABLE_DATABASE_URL
"""

import base64
from contextlib import contextmanager
from email import message_from_bytes, policy
import hashlib
import hmac
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import signal
import socket
import socketserver
import ssl
import subprocess
import sys
import tempfile
import threading
import time
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

import yaml

REFERENCE = Path(__file__).resolve().parent.parent / "examples/reference-portal"
KEY = b"a key of the acceptance run only"
PASSWORD = "stand-in-password"
DETAIL = "detail-for-the-portal-only"


def wait(condition, message, seconds=60):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        result = condition()
        if result:
            return result
        time.sleep(0.1)
    raise AssertionError(message)


def free_port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def call(url, path, body=None, *, user="dave", connector="idp"):
    headers = {"Content-Type": "application/json", "x-seikika-user": user}
    if path == "/v1/ingest":
        headers["x-seikika-connector"] = connector
    data = None if body is None else json.dumps(body).encode()
    try:
        with urlopen(Request(url + path, data=data, headers=headers), timeout=20) as response:
            return response.status, json.load(response)
    except HTTPError as error:
        return error.code, json.load(error)


def expect(status, answer):
    assert answer[0] == status, answer
    return answer[1]


class Receiver(BaseHTTPRequestHandler):
    """Records every request; `hold` keeps one open and `answers` queues statuses per path."""

    seen: list[tuple[str, dict[str, str], bytes]] = []
    answers: dict[str, list[int]] = {}
    hold = threading.Event()

    def do_POST(self):
        body = self.rfile.read(int(self.headers["content-length"]))
        headers = {k.lower(): v for k, v in self.headers.items()}
        self.seen.append((self.path, headers, body))
        self.hold.wait(18)
        queued = self.answers.get(self.path)
        status = queued.pop(0) if queued else 204
        try:
            self.send_response(status)
            if status == 302:
                self.send_header("location", "/redirected")
            self.end_headers()
        except OSError:
            pass  # the instance was killed

    def log_message(self, *_):
        pass


class Mail(socketserver.StreamRequestHandler):
    """Enough SMTP to log in and take a message."""

    seen: list[tuple[list[str], bytes]] = []
    refusals: list[bytes] = []

    def say(self, line):
        self.wfile.write(line + b"\r\n")

    def handle(self):
        self.say(b"220 stand-in")
        recipients, allowed = [], False
        while line := self.rfile.readline().strip():
            verb = line.split()[0].upper()
            if verb == b"EHLO":
                self.say(b"250-stand-in\r\n250 AUTH PLAIN")
            elif verb == b"AUTH":
                allowed = base64.b64decode(line.split()[2]) == f"\0portal\0{PASSWORD}".encode()
                self.say(b"235 ok" if allowed else b"535 no")
            elif verb == b"RCPT":
                if not allowed or self.refusals:
                    self.say(self.refusals.pop(0) if allowed else b"530 log in first")
                    continue
                recipients.append(line.split(b"<")[1].split(b">")[0].decode())
                self.say(b"250 ok")
            elif verb == b"DATA":
                self.say(b"354 go on")
                lines = []
                while (part := self.rfile.readline()) != b".\r\n":
                    lines.append(part)
                self.seen.append((recipients, b"".join(lines)))
                recipients = []
                self.say(b"250 ok")
            elif verb == b"QUIT":
                self.say(b"221 bye")
                return
            else:
                self.say(b"250 ok")


class Tcp(socketserver.ThreadingTCPServer):
    daemon_threads = True

    def handle_error(self, *_):
        pass  # a connection check closes without a word


class Https(ThreadingHTTPServer):
    def handle_error(self, *_):
        pass


def certificate(work):
    """A certificate authority for this run, and a certificate for 127.0.0.1 and localhost."""
    def run(*args):
        subprocess.run(["openssl", *args], check=True, cwd=work, capture_output=True)

    run("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", "ca.key", "-out", "ca.pem",
        "-days", "2", "-subj", "/CN=stand-in authority")
    run("req", "-newkey", "rsa:2048", "-nodes", "-keyout", "tls.key", "-out", "tls.csr",
        "-subj", "/CN=localhost")
    (work / "san").write_text("subjectAltName=IP:127.0.0.1,DNS:localhost\n"
                              "extendedKeyUsage=serverAuth\n")
    run("x509", "-req", "-in", "tls.csr", "-CA", "ca.pem", "-CAkey", "ca.key", "-CAcreateserial",
        "-days", "2", "-extfile", "san", "-out", "tls.pem")
    context = ssl.create_default_context(ssl.Purpose.CLIENT_AUTH)
    context.minimum_version = ssl.TLSVersion.TLSv1_2
    context.load_cert_chain(work / "tls.pem", work / "tls.key")
    return context


def listen(kind, handler, context):
    server = kind(("127.0.0.1", 0), handler)
    server.socket = context.wrap_socket(server.socket, server_side=True)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server.server_address[1]


def write_portal(work, mail_port):
    portal = work / "portal"
    shutil.copytree(REFERENCE, portal)
    manifest = yaml.safe_load((portal / "seikika.yaml").read_text())
    for connector in manifest["connectors"]:
        if connector["name"] in ("idp", "github"):
            connector["notify"] = True

    def reference(name):
        return "${secret:" + name + "}"

    manifest["notifications"] = {
        "email": {"from": "Portal <portal@acme.example>", "server": f"smtps://127.0.0.1:{mail_port}",
                  "username": "portal", "password": reference("mail-password")},
        "webhooks": [
            {"name": "events", "url": reference("events-url"), "secret": reference("events-key"),
             "inbox": "user:dave", "severity": "low"},
            {"name": "chat", "url": reference("chat-url"), "format": "slack", "inbox": "user:dave"},
            {"name": "inside", "url": reference("inside-url"), "format": "slack",
             "inbox": "user:dave", "severity": "critical"},
            {"name": "unset", "url": reference("unset-url"), "format": "slack", "inbox": "user:dave"},
        ],
    }
    (portal / "seikika.yaml").write_text(yaml.safe_dump(manifest, sort_keys=False))
    model = portal / "authz/model.fga"
    private = "define can_view: member from owner or admin from portal"
    text = model.read_text()
    assert "define can_view: viewer from portal" in text
    model.write_text(text.replace("define can_view: viewer from portal", private))
    return portal


@contextmanager
def instances(binary, portal, work, env, count):
    running = []
    try:
        for index in range(count):
            address = f"127.0.0.1:{free_port()}"
            with (work / f"server-{index}.log").open("a") as log:
                proc = subprocess.Popen([binary, "serve", str(portal), "--listen", address],
                                        env=env, stdout=log, stderr=log, start_new_session=True)
            running.append(("http://" + address, proc))
        for url, proc in running:
            def ready(url=url, proc=proc):
                assert proc.poll() is None, "an instance exited during startup"
                try:
                    return call(url, "/readyz")[0] == 200
                except (URLError, OSError):
                    return False
            wait(ready, "an instance did not become ready", 60)
        yield running
    except BaseException:
        for log in sorted(work.glob("server-*.log")):
            print(f"--- {log.name}\n" + "\n".join(log.read_text().splitlines()[-60:]), file=sys.stderr)
        raise
    finally:
        for _, proc in running:
            kill(proc)


def kill(proc):
    try:
        os.killpg(proc.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    proc.wait(timeout=10)


def notification(key, to, *, entity, severity="high", title=None):
    return {"type": "notification", "id": key, "entity": entity, "to": to, "severity": severity,
            "title": title or f"title {key}", "body": DETAIL, "link": f"https://{DETAIL}.example/"}


def main(binary, database):
    def sql(query):
        return subprocess.run(["psql", database, "-qAtc", query], check=True, capture_output=True,
                              text=True).stdout.split()

    def finished():
        waiting = "SELECT count(*) FROM seikika.notification_deliveries WHERE state IN ('pending', 'sending')"
        behind = ("SELECT count(*) FROM seikika.notification_channels WHERE cursor < "
                  "(SELECT coalesce(max(revision), 0) FROM seikika.notifications)")
        return sql(behind) == ["0"] and sql(waiting) == ["0"]

    def states(key, channel):
        return sql("SELECT d.state FROM seikika.notification_deliveries d JOIN seikika.notifications n "
                   f"USING (id) WHERE n.message->>'title' = 'title {key}' AND channel = '{channel}'")

    def tried(key, channel, count):
        """Whether `count` deliveries of this notification have ended an attempt."""
        ended = sql("SELECT d.id FROM seikika.notification_deliveries d JOIN seikika.notifications n "
                    f"USING (id) WHERE n.message->>'title' = 'title {key}' AND channel = '{channel}' "
                    "AND d.attempts > 0 AND d.state <> 'sending'")
        return len(ended) == count

    def mailed(key):
        return sorted(to for recipients, raw in Mail.seen for to in recipients
                      if f"title {key}\r\n".encode() in raw)

    def posted(path, key):
        return [r for r in Receiver.seen if r[0] == path and f"title {key}".encode() in r[2]]

    with tempfile.TemporaryDirectory(prefix="seikika-delivery-") as directory:
        work = Path(directory)
        context = certificate(work)
        mail_port = listen(Tcp, Mail, context)
        web_port = listen(Https, Receiver, context)
        portal = write_portal(work, mail_port)
        Receiver.hold.set()
        env = {**os.environ, "DATABASE_URL": database, "SEIKIKA_AUTH_MODE": "dev",
               "SEIKIKA_CONNECTORS": "off", "SEIKIKA_STATE_DIR": str(work / "state"),
               "SSL_CERT_FILE": str(work / "ca.pem"),
               "SEIKIKA_PUBLIC_URL": "https://portal.acme.example",
               "SEIKIKA_NOTIFY_INTERNAL": f"127.0.0.1:{web_port}",
               "SEIKIKA_SECRET_MAIL_PASSWORD": PASSWORD,
               "SEIKIKA_SECRET_EVENTS_URL": f"https://127.0.0.1:{web_port}/events",
               "SEIKIKA_SECRET_EVENTS_KEY": "whsec_" + base64.b64encode(KEY).decode(),
               "SEIKIKA_SECRET_CHAT_URL": f"https://127.0.0.1:{web_port}/chat-credential",
               # The same receiver under a name nobody allowed.
               "SEIKIKA_SECRET_INSIDE_URL": f"https://localhost:{web_port}/inside"}
        with instances(binary, portal, work, env, 2) as running:
            first, second = (url for url, _ in running)
            subprocess.run([binary, "push", str(portal), "--url", first], check=True,
                           stdout=subprocess.DEVNULL)
            repo = "repository:payments-api"
            owner = wait(lambda: (call(first, f"/v1/entities/{repo}")[1].get("fields") or {})
                         .get("ownership", {}).get("owner"), "the catalog was not published")
            assert owner == "group:payments", owner
            channels = "SELECT count(*) FROM seikika.notification_channels"
            wait(lambda: sql(channels) == ["4"], "the channels did not start")

            def send(*messages, connector="idp"):
                for url in (first, second):  # A connector's retry may reach the other instance.
                    expect(202, call(url, "/v1/ingest", list(messages), connector=connector))
                wait(finished, "messages were left waiting")

            print("1. only people who may view it, each once, and never the details")
            send(notification("team", ["group:payments"], entity=repo),
                 notification("hidden", ["user:carol", "user:bob"], entity=repo),
                 notification("all", ["everyone"], entity=repo, title="title all <!channel> & co"),
                 notification("quiet", ["owner"], entity=repo, severity="low"))
            assert mailed("team") == ["alice@acme.example", "bob@acme.example"], mailed("team")
            assert mailed("hidden") == ["bob@acme.example"], mailed("hidden")
            assert len(Mail.seen) == 3, Mail.seen
            assert [r[0] for r in Receiver.seen if b"title all" in r[2]].count("/events") == 1
            assert [r[0] for r in Receiver.seen].count("/chat-credential") == 1, Receiver.seen
            everything = [raw for _, raw in Mail.seen] + [body for _, _, body in Receiver.seen]
            assert all(DETAIL.encode() not in raw for raw in everything), everything

            print("2. what a receiver gets")
            _, headers, body = next(r for r in Receiver.seen if r[0] == "/events")
            signed = f"{headers['webhook-id']}.{headers['webhook-timestamp']}.".encode() + body
            signature = base64.b64encode(hmac.new(KEY, signed, hashlib.sha256).digest()).decode()
            assert headers["webhook-signature"] == "v1," + signature, headers
            assert abs(time.time() - int(headers["webhook-timestamp"])) < 60
            data = json.loads(body)["data"]
            assert data["url"] == "https://portal.acme.example/#notifications", data
            _, headers, body = next(r for r in Receiver.seen if r[0] == "/chat-credential")
            text = json.loads(body)["text"]
            assert "&lt;!channel&gt; &amp; co" in text and "<!channel>" not in text, text
            assert "webhook-signature" not in headers
            mail = message_from_bytes(Mail.seen[0][1], policy=policy.default)
            assert mail["subject"].startswith("[Acme developer portal] title"), mail["subject"]
            assert mail["auto-submitted"] == "auto-generated"

            print("3. a muted sender, and email turned off")
            changed = expect(200, call(second, "/v1/notifications/settings", {"mute": ["idp"]}, user="alice"))
            assert changed == {"muted": ["idp"], "email": True}, changed
            expect(200, call(first, "/v1/notifications/settings", {"email": False}, user="bob"))
            assert call(first, "/v1/notifications/settings", {"mute": ["portal"]}, user="bob")[0] == 422
            before = expect(200, call(first, "/v1/notifications/unread", user="alice"))["unread"]
            send(notification("muted", ["owner"], entity=repo))
            assert mailed("muted") == []
            assert expect(200, call(first, "/v1/notifications/unread", user="alice"))["unread"] == before
            inbox = expect(200, call(first, "/v1/notifications", user="alice"))["notifications"]
            assert [n["muted"] for n in inbox if n["title"] == "title muted"] == [True], inbox
            send(notification("other-sender", ["owner"], entity=repo), connector="github")
            assert mailed("other-sender") == ["alice@acme.example"]

            print("4. a receiver that is busy, one that redirects, and an address nobody allowed")
            Mail.refusals.append(b"451 try later")
            Receiver.answers = {"/events": [503], "/chat-credential": [302]}
            for url in (first, second):
                expect(202, call(url, "/v1/ingest",
                                 [notification("busy", ["user:alice", "user:dave"], entity=repo,
                                               severity="critical")], connector="github"))
            # A delivery is also pending before its first attempt, so count the attempts that ended.
            wait(lambda: tried("busy", "webhook:events", 1), "the refusal was not recorded")
            wait(lambda: tried("busy", "email", 2), "the mail refusal was not recorded")
            assert states("busy", "webhook:events") == ["pending"], states("busy", "webhook:events")
            assert sorted(states("busy", "email")) == ["pending", "sent"], states("busy", "email")
            # Each channel advances independently on either instance.
            for channel in ("webhook:chat", "webhook:inside"):
                wait(lambda channel=channel: states("busy", channel) == ["failed"],
                     f"{channel} did not record a permanent failure")
            sql("UPDATE seikika.notification_deliveries SET due = now() WHERE state = 'pending'")
            wait(finished, "the retries were left waiting")
            assert len(posted("/chat-credential", "busy")) == 1
            attempts = posted("/events", "busy")
            assert len(attempts) == 2 and len({h["webhook-id"] for _, h, _ in attempts}) == 1
            assert mailed("busy") == ["alice@acme.example", "dave@acme.example"], mailed("busy")
            assert not [r for r in Receiver.seen if r[0] in ("/redirected", "/inside")]

            print("5. what an operator sees")
            ops = expect(200, call(first, "/v1/views/ops"))["notifications"]
            lines = {line["channel"]: line for line in ops}
            assert "SEIKIKA_NOTIFY_INTERNAL" in lines["webhook:inside"]["problem"], lines
            assert lines["webhook:unset"]["off"] and lines["email"]["sent"] >= 5, lines
            assert "credential" not in json.dumps(ops) and "acme.example" not in json.dumps(ops), ops
            assert call(first, "/v1/views/ops", user="alice")[0] == 403

            print("6. a receiver that does not answer delays no other channel")
            Receiver.hold.clear()
            slow = [notification(f"slow-{n}", ["user:dave"], entity=repo, severity="low") for n in range(20)]
            for url in (first, second):
                expect(202, call(url, "/v1/ingest", slow, connector="github"))
                expect(202, call(url, "/v1/ingest", [notification("meanwhile", ["user:dave"], entity=repo)],
                                 connector="github"))
            wait(lambda: mailed("meanwhile"), "the mail was not sent")
            assert not any("sent" in states(f"slow-{n}", "webhook:events") for n in range(20))
            Receiver.hold.set()
            wait(finished, "messages were left waiting")

            print("7. a stopping instance finishes the message it is sending")
            Receiver.hold.clear()
            for url in (first, second):
                expect(202, call(url, "/v1/ingest", [notification("stop", ["user:dave"], entity=repo)]))
            # A stopping instance starts no other message, so each must have been started.
            wait(lambda: posted("/events", "stop") and posted("/chat-credential", "stop") and mailed("stop"),
                 "nothing was sent")
            for _, proc in running:
                proc.send_signal(signal.SIGTERM)
            time.sleep(1)
            Receiver.hold.set()
            for _, proc in running:
                proc.wait(timeout=15)
            assert states("stop", "webhook:events") == states("stop", "webhook:chat") == ["sent"]
            assert mailed("stop") == ["dave@acme.example"]

        print("8. an instance killed while sending: repeated only where the receiver can tell")
        with instances(binary, portal, work, env, 1) as running:
            Receiver.hold.clear()
            expect(202, call(running[0][0], "/v1/ingest", [notification("killed", ["user:dave"], entity=repo)]))
            wait(lambda: posted("/events", "killed") and posted("/chat-credential", "killed"), "nothing was sent")
            kill(running[0][1])
        Receiver.hold.set()
        sql("UPDATE seikika.notification_deliveries SET due = now() WHERE state = 'sending'")
        with instances(binary, portal, work, env, 2):
            wait(finished, "the interrupted messages were left waiting")
        attempts = posted("/events", "killed")
        assert len(attempts) == 2 and len({h["webhook-id"] for _, h, _ in attempts}) == 1
        assert len(posted("/chat-credential", "killed")) == 1
        assert states("killed", "webhook:chat") == ["unknown"]
        assert mailed("killed") in ([], ["dave@acme.example"])
        logs = "".join(log.read_text() for log in work.glob("server-*.log"))
        assert PASSWORD not in logs and "chat-credential" not in logs
    print("notification delivery acceptance: PASS")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
