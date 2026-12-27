"""Read catalog files and documents from a real GitLab, and compare with local checkouts.

    scripts/gitlab/harness.sh up
    python3 experiments/real-integrations/code-hosts/gitlab.py CONNECTOR

CONNECTOR is a build of seikika-connector-git-files. The run creates a group of its own in the
harness's GitLab and removes it at the end.
"""

import json
import os
import pathlib
import secrets
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request

from wire import Connector, Counter, check

ROOT = pathlib.Path(__file__).resolve().parents[3]
KINDS = [
    f"backstage-{kind}"
    for kind in ("api", "component", "domain", "group", "resource", "system", "user")
]
PNG = b"\x89PNG\r\n\x1a\n not much of a picture"


class GitLab:
    """The harness's GitLab, as its administrator."""

    def __init__(self):
        harness = [str(ROOT / "scripts/gitlab/harness.sh"), "env"]
        env = subprocess.run(
            harness, check=True, capture_output=True, text=True
        ).stdout.strip()
        lines = pathlib.Path(env).read_text().splitlines()
        settings = dict(line.split("=", 1) for line in lines)
        self.url, self.token = settings["GITLAB_URL"], settings["GITLAB_ROOT_TOKEN"]

    def api(self, method, where, **body):
        request = urllib.request.Request(
            f"{self.url}/api/v4{where}",
            method=method,
            data=json.dumps(body).encode() if body else None,
            headers={"PRIVATE-TOKEN": self.token, "Content-Type": "application/json"},
        )
        with urllib.request.urlopen(request, timeout=60) as answer:
            text = answer.read()
        return json.loads(text) if text else None

    def group(self, path, parent=None):
        extra = {"parent_id": parent} if parent else {}
        return self.api(
            "POST", "/groups", name=path, path=path, visibility="private", **extra
        )["id"]

    def push(self, group, name, files):
        """A project with `files`, pushed with git as people do. Returns its id and checkout."""
        project = self.api(
            "POST", "/projects", name=name, path=name, namespace_id=group
        )
        checkout = Checkout(self, project["path_with_namespace"], files)
        return project["id"], checkout

    def member_token(self, group, level, scopes):
        ends = time.strftime("%Y-%m-%d", time.gmtime(time.time() + 86400 * 5))
        path = f"/groups/{group}/access_tokens"
        return self.api(
            "POST",
            path,
            name="read",
            scopes=scopes,
            access_level=level,
            expires_at=ends,
        )


class Checkout:
    def __init__(self, gitlab, path, files):
        self.dir = pathlib.Path(tempfile.mkdtemp())
        self.git("init", "-q", "-b", "main")
        url = urllib.parse.urlsplit(gitlab.url)
        remote = f"{url.scheme}://root:{gitlab.token}@{url.netloc}/{path}.git"
        self.git("remote", "add", "origin", remote)
        self.commit(files)

    def git(self, *args):
        identity = ["-c", "user.name=Test", "-c", "user.email=test@acme.example"]
        subprocess.run(
            ["git", *identity, *args], cwd=self.dir, check=True, capture_output=True
        )

    def commit(self, files):
        """Write files, or remove those given as None, or link those given as a path."""
        for path, content in files.items():
            file = self.dir / path
            file.parent.mkdir(parents=True, exist_ok=True)
            if content is None:
                file.unlink()
            elif isinstance(content, pathlib.PurePath):
                file.symlink_to(content)
            else:
                file.write_bytes(
                    content if isinstance(content, bytes) else content.encode()
                )
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "change")
        self.git("push", "-q", "-u", "origin", "main")


def example(name):
    """The files of a repository of examples/backstage-files."""
    root = ROOT / "examples/backstage-files/repos" / name
    files = (f for f in root.rglob("*") if f.is_file())
    return {str(f.relative_to(root)): f.read_bytes() for f in files}


def component(name, more="", owner="payments"):
    return (
        "apiVersion: backstage.io/v1alpha1\nkind: Component\n"
        f"metadata:\n  name: {name}\n{more}"
        f"spec: {{type: service, lifecycle: production, owner: {owner}}}\n"
    )


def handbook():
    """Documents that are easy to read wrongly: equal files, odd names, a link, a picture."""
    notes = "  annotations: {backstage.io/techdocs-ref: 'dir:.', backstage.io/adr-location: 'LOCATION'}\n"
    files = {
        "catalog-info.yaml": component("handbook", notes),
        "README.md": "# Handbook\n",
        "mkdocs.yml": "nav:\n  - Home: index.md\n  - Guides:\n    - Odd: 'guides/ä b#1?.md'\n",
        "docs/index.md": "# Home\n",
        "docs/guides/ä b#1?.md": "# Odd name\n",
        "docs/logo.png": PNG,
        "docs/linked.md": pathlib.PurePosixPath("../README.md"),
        "adr/0001-use-gitlab.md": "# Use GitLab\n",
    }
    # Over two pages of files, all with the same content and so the same id.
    files.update({f"docs/same/{n:03}.md": "# Same\n" for n in range(230)})
    return files


def monorepo():
    services = [f"services/s{n}/catalog-info.yaml" for n in range(5)]
    files = {path: component(path.split("/")[1]) for path in services}
    files["services/s0/deep/catalog-info.yaml"] = component("too-deep")
    return files


class World:
    """The same repositories in GitLab and as local checkouts."""

    def __init__(self, gitlab):
        self.gitlab = gitlab
        self.name = f"acme-{secrets.token_hex(3)}"
        self.top = gitlab.group(self.name)
        payments = gitlab.group("payments", self.top)
        tools = gitlab.group("tools", gitlab.group("platform", self.top))
        docs = handbook()
        address = f"{gitlab.url}/{self.name}/platform/tools/handbook/-/tree/main/adr"
        docs["catalog-info.yaml"] = docs["catalog-info.yaml"].replace(
            "LOCATION", address
        )
        self.repos = {
            "org": gitlab.push(self.top, "org", example("org")),
            "payments/payments": gitlab.push(payments, "payments", example("payments")),
            "web": gitlab.push(self.top, "web", example("web")),
            "platform/tools/handbook": gitlab.push(tools, "handbook", docs),
            "platform/tools/services": gitlab.push(tools, "services", monorepo()),
        }
        gitlab.api(
            "POST", "/projects", name="empty", path="empty", namespace_id=self.top
        )
        issues = gitlab.api(
            "POST", "/projects", name="issues", path="issues", namespace_id=self.top
        )
        # What needs a repository has to go with it.
        parts = ("repository", "merge_requests", "builds", "forking")
        off = {f"{part}_access_level": "disabled" for part in parts}
        gitlab.api("PUT", f"/projects/{issues['id']}", **off)

    def config(self, url, token, **more):
        backstage = {"deployment": "default", "orgFrom": ["org"]}
        paths = ["catalog-info.yaml", "services/*/catalog-info.yaml"]
        config = {
            "host": "gitlab",
            "url": url,
            "org": self.name,
            "token": token,
            "paths": paths,
        }
        return {
            **config,
            "backstage": backstage,
            "documents": True,
            "readmes": True,
            **more,
        }

    def local(self, binary):
        """What the connector reads from checkouts of the same repositories, by id."""
        root = pathlib.Path(tempfile.mkdtemp())
        for name, (_, checkout) in self.repos.items():
            shutil.copytree(
                checkout.dir, root / name.replace("/", "%2F"), symlinks=True
            )
        config = self.config("", "")
        for key in ("host", "url", "token"):
            del config[key]
        connector = Connector(binary, {**config, "root": str(root)})
        answers = [connector.resync(*KINDS), connector.resync("document")]
        connector.close()
        shutil.rmtree(root)
        return [plain(a["records"]) for a in answers]


def plain(records):
    """Records without what a host adds or names differently: its links, and `/` in names."""
    text = json.dumps(records, sort_keys=True).replace("%2F", "/")
    records = json.loads(text)
    for data in records.values():
        data.pop("source", None)
        annotations = data.get("metadata", {}).get("annotations", {})
        annotations.pop("backstage.io/managed-by-location", None)
    return records


def reads_the_same(world, binary, counter, token, ca):
    connector = Connector(
        binary, world.config(counter.url, token), {"SSL_CERT_FILE": ca}
    )
    catalog, documents = connector.resync(*KINDS), connector.resync("document")
    first = counter.take()
    here = world.local(binary)
    for answer in (catalog, documents):
        check(
            f"a read succeeds: {len(answer['records'])} records",
            answer["status"] == "succeeded",
            answer["errors"],
        )
    check(
        "entities equal those of local checkouts",
        plain(catalog["records"]) == here[0],
        catalog["logs"],
    )
    location = "adr-location is an address, which only the host knows"
    got = {
        k: v for k, v in plain(documents["records"]).items() if "decisions/" not in k
    }
    check(
        "documents equal those of local checkouts",
        got == here[1],
        (set(got) ^ set(here[1]), documents["logs"]),
    )
    records = documents["records"]
    check(
        location,
        any(k.endswith("decisions/0001-use-gitlab.md") for k in records),
        documents["logs"],
    )
    print(
        f"     requests for the first read of {len(world.repos) + 2} projects: {len(first)}"
    )
    links = {
        r["source"] for k, r in records.items() if k.endswith(("index.md", "1?.md"))
    }
    check(
        f"links open the file: {len(links)}",
        len(links) == 2 and all(opens(world, u, counter) for u in links),
        links,
    )
    return connector


def opens(world, link, _):
    """Whether GitLab shows the file at `link` to somebody who may see it."""
    path = urllib.parse.urlsplit(link).path.replace("/-/blob/", "/-/raw/")
    project, file = path.split("/-/raw/HEAD/")
    quoted = urllib.parse.quote(urllib.parse.unquote(project).strip("/"), safe="")
    file = urllib.parse.quote(urllib.parse.unquote(file), safe="")
    world.gitlab.api("GET", f"/projects/{quoted}/repository/files/{file}?ref=HEAD")
    return True


def follows_changes(world, connector, counter):
    connector.resync(*KINDS)
    seen = counter.take()
    check(f"an unchanged group costs {len(seen)} requests", len(seen) == 2, seen)
    _, payments = world.repos["payments/payments"]
    text = (payments.dir / "catalog-info.yaml").read_text()
    payments.commit({"catalog-info.yaml": text.replace("Takes and refunds", "Moves")})
    answer = connector.resync(*KINDS)
    said = json.dumps(answer["records"])
    check(
        f"a push arrives, for {len(counter.take())} requests",
        "Moves payments." in said,
        answer["errors"],
    )
    _, docs = world.repos["platform/tools/handbook"]
    docs.commit({"docs/index.md": "# New home\n"})
    counter.take()
    answer = connector.resync("document")
    seen = counter.take()
    files = [s for s in seen if "/files/" in s]
    check(
        "a changed page arrives",
        "# New home" in json.dumps(answer["records"]),
        answer["errors"],
    )
    print(f"     requests: {len(seen)}, of which files: {len(files)}")
    # `mkdocs.yml` and the descriptor have no known id until their folder is listed.
    check("unchanged pages are not read again", len(files) <= 6, files)


def follows_removals(world, connector, gitlab):
    def names():
        answer = connector.resync(*KINDS)
        check("  the read succeeds", answer["status"] == "succeeded", answer["errors"])
        return {r["metadata"]["name"] for r in answer["records"].values()}

    services, checkout = world.repos["platform/tools/services"]
    checkout.commit({"services/s1/catalog-info.yaml": None})
    found = names()
    check("a removed file's entity goes", "s1" not in found and "s2" in found, found)
    gitlab.api("POST", f"/projects/{services}/archive")
    check("an archived project's entities go", "s2" not in names())
    gitlab.api("POST", f"/projects/{services}/unarchive")
    check("and come back", "s2" in names())
    gitlab.api("PUT", f"/projects/{services}", name="renamed", path="renamed")
    check("a renamed project keeps its entities", "s2" in names())
    gitlab.api("DELETE", f"/projects/{services}")
    check("a deleted project's entities go", "s2" not in names())
    web, _ = world.repos["web"]
    answer = connector.ask(
        command="refresh", kind="document", external_ids=["git:x/../y/z"]
    )
    check("a made-up id is not found", answer["missing"] == ["git:x/../y/z"], answer)
    return web


def keeps_what_a_misspelled_location_named(world, binary, connector, url, token, ca):
    """A `Location` that names no file removes nothing, also in a connector that starts then."""
    web = world.repos["web"][1]
    index = "kind: Location\nspec: {targets: [./more.yaml]}\n---\n" + component("web")
    web.commit({"catalog-info.yaml": index, "more.yaml": component("more")})
    answer = connector.resync(*KINDS)
    check(
        "a file that a Location names is read", "component:default/more" in refs(answer)
    )
    web.commit({"catalog-info.yaml": index.replace("more.yaml", "mroe.yaml")})
    answer = connector.resync(*KINDS)
    check(
        "it stays when the name is misspelled", "component:default/more" in refs(answer)
    )
    said = [e["message"] for e in answer["errors"]]
    check(
        f"and the read says so: {said}",
        any("mroe.yaml: no such file" in m for m in said),
    )
    again = Connector(
        binary, world.config(url, token), {"SSL_CERT_FILE": ca}, answer["state"]
    )
    answer = again.resync(*KINDS)
    again.close()
    check(
        "a restart changes nothing",
        "component:default/more" in refs(answer),
        answer["errors"],
    )
    web.commit({"catalog-info.yaml": component("web"), "more.yaml": None})
    gone = "component:default/more" not in refs(connector.resync(*KINDS))
    check("it goes when nothing names it", gone)


def refs(answer):
    return {record["ref"] for record in answer["records"].values()}


def refuses(world, binary, gitlab, url):
    def failure(token, **more):
        connector = Connector(binary, world.config(url, token, **more))
        answer = connector.resync(*KINDS)
        connector.close()
        said = answer["errors"][0]["message"] if answer["errors"] else ""
        nothing = (
            answer["status"] == "failed"
            and not answer["closed"]
            and not answer["records"]
        )
        return nothing, said

    guest = gitlab.member_token(world.top, 10, ["read_api"])["token"]
    files = gitlab.member_token(world.top, 20, ["read_repository"])["token"]
    tries = {
        "a guest's token": failure(guest),
        "a token without read_api": failure(files),
        "a made-up token": failure("glpat-nothing"),
        "no token": failure(""),
        "a wrong group": failure(guest, org="no-such-group"),
    }
    for what, (failed, said) in tries.items():
        check(f"{what} fails and removes nothing: {said}", failed, said)


def survives_revocation(world, connector, gitlab, token_id):
    gitlab.api("DELETE", f"/groups/{world.top}/access_tokens/{token_id}")
    answer = connector.resync(*KINDS)
    said = answer["errors"][0]["message"] if answer["errors"] else ""
    check(
        f"a revoked token fails: {said}",
        answer["status"] == "failed" and not answer["closed"],
        answer,
    )


def waits(world, binary, gitlab, url, token):
    """GitLab's own limit, set low: ten requests every ten seconds."""
    prefix = "throttle_authenticated_api"
    limit = {f"{prefix}_requests_per_period": 10, f"{prefix}_period_in_seconds": 10}
    # A limited service must still let the administrator lift the limit again.
    gitlab.api("PUT", "/application/settings", **{f"{prefix}_enabled": True}, **limit)
    try:
        time.sleep(61)  # GitLab keeps its settings in memory for up to a minute.
        connector = Connector(binary, world.config(url, token))
        started = time.time()
        answer = connector.resync(*KINDS)
        took = time.time() - started
        connector.close()
    finally:
        lift(gitlab, prefix)
    check(
        f"a limited read waits and succeeds, in {took:.0f} s",
        answer["status"] == "succeeded",
        answer["errors"],
    )
    return took


def lift(gitlab, prefix):
    for _ in range(30):
        try:
            gitlab.api("PUT", "/application/settings", **{f"{prefix}_enabled": False})
            return
        except urllib.error.HTTPError as error:
            if error.code != 429:
                raise
            time.sleep(2)
    raise SystemExit(f"{prefix}_enabled is still set in GitLab")


def certificate():
    """A certificate for localhost that only its own authority vouches for."""
    folder = pathlib.Path(tempfile.mkdtemp())
    new = ["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2"]
    made = [
        [*new, "-subj", "/CN=Acme authority", "-keyout", "ca.key", "-out", "ca"],
        [*new, "-subj", "/CN=localhost", "-CA", "ca", "-CAkey", "ca.key"]
        + [
            "-addext",
            "subjectAltName=DNS:localhost",
            "-addext",
            "basicConstraints=critical,CA:FALSE",
        ]
        + ["-keyout", "key", "-out", "leaf"],
    ]
    for command in made:
        subprocess.run(command, cwd=folder, check=True, capture_output=True)
    both = folder / "both.pem"
    both.write_text((folder / "key").read_text() + (folder / "leaf").read_text())
    return str(both), str(folder / "ca")


def main():
    binary = os.path.abspath(sys.argv[1])
    gitlab = GitLab()
    world = World(gitlab)
    try:
        # The least that works: read_api, as a Reporter of the group.
        token = gitlab.member_token(world.top, 20, ["read_api"])
        both, ca = certificate()
        counter = Counter(gitlab.url, "/gitlab", both)
        connector = reads_the_same(world, binary, counter, token["token"], ca)
        follows_changes(world, connector, counter)
        follows_removals(world, connector, gitlab)
        keeps_what_a_misspelled_location_named(
            world, binary, connector, counter.url, token["token"], ca
        )
        refuses(world, binary, gitlab, gitlab.url)
        if "--quick" not in sys.argv:
            waits(world, binary, gitlab, gitlab.url, token["token"])
        survives_revocation(world, connector, gitlab, token["id"])
    finally:
        gitlab.api("DELETE", f"/groups/{world.top}")
    print("PASS")


if __name__ == "__main__":
    main()
