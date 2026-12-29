#!/usr/bin/env python3
"""Send portal notifications through a real mail server and to a real chat server.

Docker runs Postfix and Dovecot (docker-mailserver) and Mattermost, whose incoming webhooks take
Slack's format. The certificate authority is made for the run and everything stays on this machine.
Needs root (the portal gets its own /etc/hosts), docker, openssl, psql and SEIKIKA_OPENFGA_BIN.
Usage: run.py SEIKIKA_BINARY
"""

from email import message_from_string, policy
import importlib.util
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile
from urllib.request import Request, urlopen

import yaml

ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location(
    "delivery", ROOT / "scripts/notification-delivery-acceptance.py"
)
delivery = importlib.util.module_from_spec(spec)
spec.loader.exec_module(delivery)

MAIL_IMAGE = "mailserver/docker-mailserver:15.1.0"
CHAT_IMAGE = "mattermost/mattermost-team-edition:11.2"
DATABASE_IMAGE = "postgres:16-alpine"
HOST = "mail.acme.example"
PEOPLE = ("portal", "alice", "bob")
TITLE = "Déploiement <!channel> & <https://evil.example|here> 完了"
REPO = "repository:payments-api"


def docker(*args):
    return subprocess.run(
        ["docker", *args], check=True, capture_output=True, text=True
    ).stdout.strip()


def start(name, *args):
    docker("run", "-d", "--rm", "--name", name, *args)
    return docker(
        "inspect",
        "-f",
        "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}",
        name,
    )


def succeeds(*args):
    return (
        subprocess.run(["docker", *args], capture_output=True, check=False).returncode
        == 0
    )


def start_mail(name, work):
    """Postfix and Dovecot with TLS, one mailbox a person, and senders tied to their account."""
    config = work / "mail"
    config.mkdir()
    hashed = docker(
        "run",
        "--rm",
        "--entrypoint",
        "doveadm",
        MAIL_IMAGE,
        "pw",
        "-s",
        "SHA512-CRYPT",
        "-p",
        delivery.PASSWORD,
    ).splitlines()[-1]
    (config / "postfix-accounts.cf").write_text(
        "".join(f"{person}@acme.example|{hashed}\n" for person in PEOPLE)
    )
    settings = {
        "SSL_TYPE": "manual",
        "SSL_CERT_PATH": "/tls/mail.pem",
        "SSL_KEY_PATH": "/tls/mail.key",
        "SPOOF_PROTECTION": "1",
        "ENABLE_AMAVIS": "0",
        "ENABLE_CLAMAV": "0",
        "POSTFIX_INET_PROTOCOLS": "ipv4",
        "DOVECOT_INET_PROTOCOLS": "ipv4",
    }
    address = start(
        name,
        "--hostname",
        HOST,
        "-v",
        f"{config}:/tmp/docker-mailserver",
        "-v",
        f"{work}:/tls:ro",
        *[part for key, value in settings.items() for part in ("-e", f"{key}={value}")],
        MAIL_IMAGE,
    )
    delivery.wait(
        lambda: "is up and running"
        in subprocess.run(
            ["docker", "logs", name], capture_output=True, text=True, check=True
        ).stdout,
        "the mail server did not start",
        90,
    )
    return address


def start_chat(name, database):
    address = start(
        name,
        "-e",
        f"MM_SQLSETTINGS_DATASOURCE=postgres://postgres:run@{database}/chat?sslmode=disable",
        "-e",
        "MM_SQLSETTINGS_DRIVERNAME=postgres",
        "-e",
        "MM_SERVICESETTINGS_ENABLELOCALMODE=true",
        "-e",
        "MM_SERVICESETTINGS_SITEURL=http://chat.acme.example",
        CHAT_IMAGE,
    )
    delivery.wait(
        lambda: succeeds("exec", name, "mmctl", "--local", "system", "status"),
        "the chat server did not start",
        90,
    )

    def mmctl(*args):
        return docker("exec", name, "mmctl", "--local", "--json", *args)

    mmctl(
        "user",
        "create",
        "--email",
        "ops@acme.example",
        "--username",
        "ops",
        "--password",
        delivery.PASSWORD,
        "--system-admin",
    )
    mmctl("team", "create", "--name", "acme", "--display-name", "Acme")
    mmctl("team", "users", "add", "acme", "ops")
    mmctl(
        "channel",
        "create",
        "--team",
        "acme",
        "--name",
        "alerts",
        "--display-name",
        "Alerts",
    )
    made = json.loads(
        mmctl(
            "webhook",
            "create-incoming",
            "--channel",
            "acme:alerts",
            "--user",
            "ops",
            "--display-name",
            "portal",
        )
    )
    hook = (made[0] if isinstance(made, list) else made)["id"]
    return f"http://{address}:8065", hook


def chat_api(base, path, token=None, body=None):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    data = None if body is None else json.dumps(body).encode()
    with urlopen(
        Request(base + "/api/v4" + path, data=data, headers=headers), timeout=20
    ) as answer:
        return json.load(answer), answer.headers


def certificate(work):
    """A certificate for HOST, by the authority that `delivery.certificate` made."""

    def run(*args):
        subprocess.run(["openssl", *args], check=True, cwd=work, capture_output=True)

    delivery.certificate(work)
    run(
        "req",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-keyout",
        "mail.key",
        "-out",
        "mail.csr",
        "-subj",
        f"/CN={HOST}",
    )
    (work / "mail-san").write_text(
        f"subjectAltName=DNS:{HOST}\nextendedKeyUsage=serverAuth\n"
    )
    run(
        "x509",
        "-req",
        "-in",
        "mail.csr",
        "-CA",
        "ca.pem",
        "-CAkey",
        "ca.key",
        "-CAcreateserial",
        "-days",
        "2",
        "-extfile",
        "mail-san",
        "-out",
        "mail.pem",
    )


def write_portal(work, email, name):
    source = work / name
    source.mkdir()
    portal = delivery.write_portal(source, 1)
    path = portal / "seikika.yaml"
    manifest = yaml.safe_load(path.read_text())
    outside = manifest["notifications"]
    outside["email"] |= email
    outside["webhooks"] = [
        hook for hook in outside["webhooks"] if hook["name"] == "chat"
    ]
    path.write_text(yaml.safe_dump(manifest, sort_keys=False))
    return portal


def main(binary):
    run = f"seikika-real-{os.getpid()}"
    names = [f"{run}-{part}" for part in ("db", "mail", "chat")]
    try:
        with tempfile.TemporaryDirectory(prefix=run) as directory:
            work = Path(directory)
            work.chmod(0o755)
            certificate(work)
            database = start(
                names[0],
                "-e",
                "POSTGRES_PASSWORD=run",
                "-p",
                "127.0.0.1::5432",
                DATABASE_IMAGE,
            )
            local = docker("port", names[0], "5432").splitlines()[0]
            delivery.wait(
                lambda: succeeds(
                    "exec",
                    "-e",
                    "PGPASSWORD=run",
                    names[0],
                    "psql",
                    "-U",
                    "postgres",
                    "-h",
                    database,
                    "-c",
                    "select 1",
                ),
                "the database did not start",
                60,
            )
            for made in ("chat", "good", "tls", "password", "sender"):
                docker("exec", names[0], "createdb", "-U", "postgres", made)
            mail = start_mail(names[1], work)
            chat, hook = start_chat(names[2], database)
            check(binary, work, names, local, mail, chat, hook)
    except BaseException:
        subprocess.run(
            ["docker", "exec", names[1], "tail", "-n", "60", "/var/log/mail/mail.log"],
            check=False,
        )
        raise
    finally:
        subprocess.run(["docker", "rm", "-f", *names], capture_output=True, check=False)


def check(binary, work, names, local, mail, chat, hook):
    hosts = work / "hosts"
    hosts.write_text(f"127.0.0.1 localhost\n{mail} {HOST}\n")
    wrapped = work / "seikika"
    wrapped.write_text(
        "#!/bin/sh\nexec unshare -m sh -c "
        + shlex.quote(
            f'mount --bind {hosts} /etc/hosts && exec {shlex.quote(binary)} "$@"'
        )
        + ' seikika "$@"\n'
    )
    wrapped.chmod(0o755)

    def mailbox(person):
        found = docker(
            "exec",
            names[1],
            "doveadm",
            "fetch",
            "-u",
            f"{person}@acme.example",
            "text",
            "ALL",
        )
        return [part for part in f"\n{found}".split("\ntext:\n") if part.strip()]

    def portal(name, email, title=TITLE, password=delivery.PASSWORD):
        """Serve a portal with these mail settings, send one message, and return what operators see."""
        url = f"postgres://postgres:run@{local}/{name}"
        env = {
            **os.environ,
            "DATABASE_URL": url,
            "SEIKIKA_AUTH_MODE": "dev",
            "SEIKIKA_CONNECTORS": "off",
            "SEIKIKA_STATE_DIR": str(work / name / "state"),
            "SSL_CERT_FILE": str(work / "ca.pem"),
            "SEIKIKA_PUBLIC_URL": "https://portal.acme.example",
            "SEIKIKA_NOTIFY_INTERNAL": chat.removeprefix("http://"),
            "SEIKIKA_SECRET_MAIL_PASSWORD": password,
            "SEIKIKA_SECRET_CHAT_URL": f"{chat}/hooks/{hook}",
        }
        folder = write_portal(work, email, name)
        with delivery.instances(str(wrapped), folder, work, env, 1) as running:
            base = running[0][0]
            subprocess.run(
                [binary, "push", str(folder), "--url", base],
                check=True,
                stdout=subprocess.DEVNULL,
            )
            delivery.wait(
                lambda: (
                    delivery.call(base, f"/v1/entities/{REPO}")[1].get("fields") or {}
                )
                .get("ownership", {})
                .get("owner"),
                "the catalog was not published",
            )
            started = "SELECT count(*) FROM seikika.notification_channels"

            def sql(query):
                return subprocess.run(
                    ["psql", url, "-qAtc", query],
                    check=True,
                    capture_output=True,
                    text=True,
                ).stdout.strip()

            delivery.wait(lambda: sql(started) == "2", "the channels did not start")
            delivery.expect(
                202,
                delivery.call(
                    base,
                    "/v1/ingest",
                    [
                        delivery.notification(
                            "one",
                            ["group:payments", "user:dave"],
                            entity=REPO,
                            title=title,
                        )
                    ],
                ),
            )
            tried = (
                "SELECT count(*) FROM seikika.notification_deliveries WHERE channel = 'email' "
                "AND (state IN ('sent', 'failed', 'unknown') OR (state = 'pending' AND attempts > 0))"
            )
            delivery.wait(lambda: sql(tried) == "3", "the emails were not tried", 60)
            operations = delivery.expect(200, delivery.call(base, "/v1/views/ops"))[
                "notifications"
            ]
            return {line["channel"]: line for line in operations}

    account = {"username": "portal@acme.example"}
    print("1. STARTTLS on port 587, then TLS on port 465")
    lines = portal("good", {**account, "server": f"smtp://{HOST}"})
    portal("tls", {**account, "server": f"smtps://{HOST}"}, title="over TLS")
    delivery.wait(
        lambda: len(mailbox("alice")) == 2 and len(mailbox("bob")) == 2,
        "mail did not arrive",
    )
    assert lines["email"]["sent"] == 3 and lines["webhook:chat"]["sent"] == 1, lines
    # dave has no mailbox here. The server took the message and wrote back, so "sent" means taken.
    assert any(
        "User doesn't exist: dave@acme.example" in text for text in mailbox("portal")
    )
    log = docker("exec", names[1], "cat", "/var/log/mail/mail.log")
    for service in ("submission", "submissions"):
        assert f"postfix/{service}/smtpd" in log, service
    assert (
        log.count("TLS connection established from") >= 6
        and "helo=<acme.example>" in log
    ), log
    raw = next(text for text in mailbox("alice") if "over TLS" not in text)
    message = message_from_string(raw, policy=policy.default)
    assert message["subject"] == f"[Acme developer portal] {TITLE}", message["subject"]
    assert (
        message["to"] == "alice@acme.example"
        and message["auto-submitted"] == "auto-generated"
    )
    assert "https://portal.acme.example/#notifications" in message.get_content()
    assert all(message[name] for name in ("date", "message-id", "from"))

    print("2. a wrong password, and a sender the account may not use")
    lines = portal(
        "password", {**account, "server": f"smtp://{HOST}"}, password="wrong"
    )
    assert lines["email"]["sent"] == 0 and "535" in lines["email"]["problem"], lines
    lines = portal(
        "sender", {**account, "server": f"smtp://{HOST}", "from": "ceo@acme.example"}
    )
    assert lines["email"]["sent"] == 0 and "553" in lines["email"]["problem"], lines
    assert len(mailbox("alice")) == 2

    print("3. what the chat server made of the Slack format")
    session = chat_api(
        chat, "/users/login", body={"login_id": "ops", "password": delivery.PASSWORD}
    )[1]["Token"]
    team = chat_api(chat, "/teams/name/acme", session)[0]["id"]
    channel = chat_api(chat, f"/teams/{team}/channels/name/alerts", session)[0]["id"]

    def posts():
        found = chat_api(chat, f"/channels/{channel}/posts", session)[0][
            "posts"
        ].values()
        return [post["message"] for post in found if post["props"].get("from_webhook")]

    shown = posts()
    assert len(shown) == 4, shown
    assert all(
        "[Open in the portal](https://portal.acme.example/#notifications)" in text
        for text in shown
    ), shown
    assert not any(
        "@channel" in text or "](https://evil.example)" in text for text in shown
    ), shown
    # The control: written without escapes, the same title notifies everyone and shows a link.
    plain = json.dumps({"text": TITLE}).encode()
    with urlopen(
        Request(
            f"{chat}/hooks/{hook}",
            data=plain,
            headers={"Content-Type": "application/json"},
        ),
        timeout=20,
    ) as answer:
        assert answer.read() == b"ok"
    raw = next(text for text in posts() if text not in shown)
    assert "@channel" in raw and "[here](https://evil.example)" in raw, raw
    print("messages through real servers: PASS")


if __name__ == "__main__":
    main(str(Path(sys.argv[1]).resolve()))
