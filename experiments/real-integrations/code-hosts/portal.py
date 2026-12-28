"""Move a portal from local checkouts to GitLab as the guide says, and see an edit arrive.

    scripts/gitlab/harness.sh up
    python3 experiments/real-integrations/code-hosts/portal.py target/debug/seikika

Needs SEIKIKA_OPENFGA_BIN, and seikika-connector-git-files beside the CLI. The portal keeps nothing
in a database and signs readers in by name.
"""

import json
import os
import pathlib
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request

import yaml
from gitlab import KINDS, ROOT, GitLab, World, component
from wire import check

ADMIN = "grace@acme.example"


def settings(portal, change):
    file = portal / "seikika.yaml"
    manifest = yaml.safe_load(file.read_text())
    change(manifest, manifest["connectors"][0])
    file.write_text(yaml.safe_dump(manifest, sort_keys=False))


class Portal:
    """A served portal."""

    def __init__(self, seikika, folder, env):
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            address = "127.0.0.1:%d" % free.getsockname()[1]
        self.url, self.log = f"http://{address}", folder / "serve.log"
        command = [seikika, "serve", str(folder), "--listen", address]
        self.server = subprocess.Popen(
            command, env=env, stdout=self.log.open("w"), stderr=subprocess.STDOUT
        )

    def get(self, path):
        request = urllib.request.Request(
            self.url + path, headers={"X-Seikika-User": ADMIN}
        )
        with urllib.request.urlopen(request, timeout=20) as answer:
            return json.load(answer)

    def components(self):
        try:
            items = self.get("/v1/entities?kind=Component&limit=200")["items"]
        except (OSError, urllib.error.URLError):
            return {}
        # A checkout and a host name the place of a file differently.
        for item in items:
            annotations = item["fields"].get("annotations") or {}
            annotations.pop("backstage.io/managed-by-location", None)
        return {item["id"]: item["fields"] for item in items}

    def until(self, wanted, seconds=60):
        """Seconds until `wanted` holds of the components, or None."""
        start = time.monotonic()
        while time.monotonic() - start < seconds:
            if wanted(self.components()):
                return time.monotonic() - start
            time.sleep(0.5)
        return None

    def stop(self):
        self.server.terminate()
        self.server.wait(20)


def seen(portal, name, wanted, seconds=60):
    took = portal.until(wanted, seconds)
    check(
        f"{name}, after {took or 0:.0f} s",
        took is not None,
        portal.log.read_text()[-3000:],
    )


def main():
    seikika = os.path.abspath(sys.argv[1])
    gitlab = GitLab()
    world = World(gitlab)
    work = pathlib.Path(tempfile.mkdtemp())
    env = {**os.environ, "SEIKIKA_AUTH_MODE": "dev"}
    env.pop("DATABASE_URL", None)
    portal = work / "portal"
    try:
        for name, (_, checkout) in world.repos.items():
            shutil.copytree(checkout.dir, work / "catalog" / name.replace("/", "%2F"))
        init = [
            seikika,
            "init",
            str(portal),
            "--name",
            "acme",
            "--from-catalog",
            str(work / "catalog"),
        ]
        subprocess.run(
            [*init, "--org-from", "org", "--admin", ADMIN],
            check=True,
            cwd=work,
            env=env,
        )

        def ours(manifest, connector):
            manifest["include"] = [{"package": str(ROOT / "packages/backstage")}]
            connector["config"]["paths"].append("services/*/catalog-info.yaml")

        settings(portal, ours)
        served = Portal(seikika, portal, env)
        seen(served, "the portal serves local checkouts", lambda c: len(c) > 3)
        here = served.components()
        served.stop()

        def host(_, connector):
            config = connector["config"]
            del config["root"]
            config.update(
                host="gitlab",
                url=gitlab.url,
                org=world.name,
                token="${env:GITLAB_TOKEN}",
            )
            connector["freshness"] = {kind: "5s" for kind in KINDS}

        settings(portal, host)
        token = gitlab.member_token(world.top, 20, ["read_api"])
        env["GITLAB_TOKEN"] = token["token"]
        served = Portal(seikika, portal, env)
        seen(served, "the same portal serves GitLab", lambda c: c.keys() == here.keys())
        differ = {
            k: (v, here[k]) for k, v in served.components().items() if v != here[k]
        }
        check(f"all {len(here)} components have the same fields", not differ, differ)

        project, web = world.repos["web"]
        web.commit(
            {
                "new.yaml": component("not-listed"),
                "catalog-info.yaml": component("arrived"),
            }
        )
        seen(served, "a push arrives", lambda c: "component:default/arrived" in c)
        kept = served.components().keys()
        gitlab.api("DELETE", f"/projects/{world.repos['platform/tools/services'][0]}")
        seen(served, "a deleted project leaves", lambda c: c and c.keys() < kept)
        kept = served.components().keys()
        gitlab.api("DELETE", f"/groups/{world.top}/access_tokens/{token['id']}")
        time.sleep(15)
        check("a revoked token removes nothing", served.components().keys() == kept)
        said = json.dumps(served.get("/v1/connectors"))
        served.stop()
        check("an administrator sees why", "the token was refused" in said, said)
    finally:
        gitlab.api("DELETE", f"/groups/{world.top}")
        shutil.rmtree(work)
    print("PASS")


if __name__ == "__main__":
    main()
