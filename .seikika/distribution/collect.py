"""Emit discovery evidence from the checkout and the built documentation channels."""

import json
import re
import subprocess
import sys
import tomllib
from dataclasses import dataclass
from html.parser import HTMLParser
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
SITE = "https://seikika.com"
REPO = "https://github.com/seikika/seikika"
TREE = REPO + "/tree/main/"
DIST = ROOT / "npm/site/dist"


@dataclass
class Artifact:
    name: str
    channel: str
    path: Path
    url: str
    metadata: dict
    instructions: str = "README.md"


def cargo_metadata(path, workspace):
    package = tomllib.loads(path.read_text())["package"]
    for key, value in package.items():
        if isinstance(value, dict) and value.get("workspace"):
            package[key] = workspace[key]
    return package


def inventory():
    """Discover subjects independently of the site's outbound link list."""
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]
    for path in sorted(ROOT.glob("crates/*/Cargo.toml")):
        pkg = cargo_metadata(path, workspace)
        publish = pkg.get("publish", True)
        if publish is True or (publish and "crates-io" in publish):
            yield Artifact(pkg["name"], "cargo", path, "https://crates.io/crates/" + pkg["name"], pkg)

    # The verifier ships independently and both crates publish the same registry guide.
    for directory, readme in [("verification", "REGISTRY.md"), ("verification/core", "../REGISTRY.md")]:
        path = ROOT / directory / "Cargo.toml"
        pkg = cargo_metadata(path, {})
        yield Artifact(pkg["name"], "cargo", path, "https://crates.io/crates/" + pkg["name"], pkg, readme)

    settings = json.loads((ROOT / ".changeset/config.json").read_text())
    npm = {ROOT / glob for inc in settings["includes"] if inc["kind"] == "npm" for glob in inc["globs"]}
    candidates = set(ROOT.glob("npm/*/package.json")) | set(
        ROOT.glob("extensions/connectors/*/package.json")
    )
    for path in sorted(npm | candidates):
        pkg = json.loads(path.read_text())
        if path in npm or not pkg.get("private"):
            yield Artifact(pkg["name"], "npm", path, "https://www.npmjs.com/package/" + pkg["name"], pkg)

    for key, spec in settings["registry"].items():
        if spec["kind"] == "pypi":
            path = ROOT / spec["path"]
            pkg = tomllib.loads(path.read_text())["project"]
            yield Artifact(key, "pypi", path, f"https://pypi.org/project/{key}/", pkg)

    for pattern, channel in [
        ("actions/*/action.yml", "action"),
        ("packages/*/seikika-package.yaml", "package"),
    ]:
        for path in sorted(ROOT.glob(pattern)):
            name = path.parent.relative_to(ROOT).as_posix()
            yield Artifact(name, channel, path, TREE + name, yaml.safe_load(path.read_text()))

    for path in sorted(ROOT.glob("plugins/*/plugin.json")):
        name = path.parent.name
        yield Artifact(name, "plugin", path, TREE + "plugins/" + name, json.loads(path.read_text()))
    for path in sorted(ROOT.glob("plugins/*/skills/*/SKILL.md")):
        # Skills already distributed inside a plugin share its listing and README.
        if not (path.parents[2] / "plugin.json").exists():
            yield Artifact(
                path.parent.name,
                "skill",
                path,
                TREE + path.parent.relative_to(ROOT).as_posix(),
                {},
                "SKILL.md",
            )

    go = ROOT / "extensions/connectors/go/go.mod"
    yield Artifact("Go SDK", "go", go, TREE + "extensions/connectors/go", {})
    docker = ROOT / "image/Dockerfile"
    yield Artifact("ghcr.io/seikika/seikika", "image", docker, REPO + "/pkgs/container/seikika", {})
    yield Artifact("GitHub Releases", "release", ROOT / "dist-workspace.toml", REPO + "/releases", {})
    yield Artifact("Seikika on GitHub", "repository", ROOT / "Cargo.toml", REPO, workspace)


def metadata_gaps(item, homepage):
    data = item.metadata
    path = item.path
    directory = path.parent.relative_to(ROOT).as_posix()
    expected = {}
    gaps = []
    if item.channel == "cargo":
        expected = {"homepage": homepage, "repository": REPO}
        if (path.parent / "src/lib.rs").exists() or "lib" in data:
            expected["documentation"] = "https://docs.rs/" + item.name
        if data.get("readme", "README.md") != item.instructions:
            gaps.append("check the published README path")
    elif item.channel == "npm":
        expected = {
            "homepage": homepage,
            "repository": {"type": "git", "url": REPO + ".git", "directory": directory},
        }
        if data.get("private") or data.get("publishConfig", {}).get("access") != "public":
            gaps.append("expected a public npm distribution")
    elif item.channel == "pypi":
        if data.get("name") != item.name or data.get("readme") != "README.md":
            gaps.append("check project name and readme")
        data = data.get("urls", {})
        expected = {"Homepage": homepage, "Documentation": homepage, "Repository": TREE + directory}
    elif item.channel == "plugin":
        expected = {"homepage": homepage, "repository": REPO, "name": item.name}
        for host in (".claude-plugin", ".cursor-plugin"):
            listing = json.loads((path.parent / host / "plugin.json").read_text())
            market = json.loads((ROOT / host / "marketplace.json").read_text())
            if any(listing.get(k) != v for k, v in expected.items()) or not any(
                p["name"] == item.name and p["source"].removeprefix("./") == directory
                for p in market["plugins"]
            ):
                gaps.append(f"check {host} listing and marketplace source")
    elif item.channel == "image":
        data = dict(
            re.findall(r'^LABEL org\.opencontainers\.image\.(\w+)="([^"]+)"$', path.read_text(), re.M)
        )
        expected = {"documentation": homepage, "source": REPO, "url": SITE + "/"}
    elif item.channel == "go":
        if not path.read_text().startswith("module github.com/seikika/seikika/" + directory + "\n"):
            gaps.append("module path does not identify the SDK source")
    elif item.channel == "package":
        expected = {"name": path.parent.name}
    elif item.channel == "action":
        if not data.get("name") or not data.get("description") or not data.get("runs"):
            gaps.append("missing action name, description or implementation")
    elif item.channel == "repository":
        expected = {"repository": REPO}
    elif item.channel == "release":
        if "github" not in tomllib.loads(path.read_text())["dist"]["hosting"]:
            gaps.append("GitHub release hosting missing")
    elif item.channel == "skill":
        data = yaml.safe_load(path.read_text().split("---", 2)[1])
        expected = {"name": item.name}
    for key, value in expected.items():
        if data.get(key) != value:
            gaps.append(f"expected {key} = {value}")
    return gaps


class Guide(HTMLParser):
    def __init__(self, html):
        super().__init__()
        self.in_main = False
        self.links = set()
        self.canonical = []
        self.feed(html)
        self.close()

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "main":
            self.in_main = True
        if tag == "a" and self.in_main and attrs.get("href"):
            self.links.add(attrs["href"])
        if tag == "link" and attrs.get("rel") == "canonical":
            self.canonical.append(attrs.get("href"))

    def handle_endtag(self, tag):
        if tag == "main":
            self.in_main = False


def readme_links(markdown):
    # The supported form is a visible inline Markdown link, outside examples.
    text = re.sub(r"<!--.*?-->", "", markdown, flags=re.S)
    fence = None
    for line in text.splitlines():
        marker = re.match(r"^ {0,3}(`{3,}|~{3,})", line)
        if marker:
            if not fence:
                fence = marker[1]
            elif marker[1].startswith(fence):
                fence = None
        elif not fence and not line.startswith(("    ", "\t")):
            yield from re.findall(
                r"(?<!!)\[([^\]]+)\]\((https://seikika\.com/[^\s)]*)\)", re.sub(r"`[^`]*`", "", line)
            )


def readme_gap(item, url):
    source = item.path.parent / item.instructions
    links = list(readme_links(source.read_text())) if source.is_file() else []
    if any(target == url for label, target in links):
        return links, None
    return links, f"link {source.relative_to(ROOT)} to {url}"


def checkout_gaps(item, entry):
    """What is missing before the documentation is built: metadata, the listing and the links to the
    guide. Whether the guide exists and links back needs the built site."""
    url = SITE + entry["guide"]
    gaps = metadata_gaps(item, url)
    if item.url != entry["url"]:
        gaps.append(f"expected distribution URL {item.url}")
    links, gap = readme_gap(item, url)
    # The built release list decides which one a package needs: Next until its first release.
    urls = [url, SITE + "/next" + entry["guide"]] if item.channel == "package" else [url]
    if gap and not any(target in urls for _, target in links):
        gaps.append(gap + (" (under /next until its first release)" if len(urls) > 1 else ""))
    elif len(entry["task"].split()) < 3 or not any((entry["task"], u) in links for u in urls):
        gaps.append(f"give readers this first step: {entry['task']}")
    if notes := release_notes_gap(item, entry, url):
        gaps.append(notes)
    return gaps


def release_notes_gap(item, entry, url):
    link = f"[{entry['task']}]({url})"
    if item.channel == "release" and link not in (ROOT / "scripts/release/apply.ts").read_text():
        return "restore the installation link in generated release notes"
    return None


def measure(item, entry, dist, release, revision):
    route = entry["guide"]
    if not re.fullmatch(r"/(?:[a-z0-9-]+/)+", route):
        raise ValueError(f"{item.name}: invalid guide path {route}")
    # Select from the release inventory. A missing Stable page must never trigger a fallback.
    target = item.url
    if item.channel == "package":
        if item.path.parent.name in release["packages"]:
            ref = "v" + release["version"]
        else:
            route = "/next" + route
            ref = revision
        target = target.replace("/tree/main/", f"/tree/{ref}/")
    url = SITE + route
    # A connector's registry page appears with its first release, and so does its Stable guide. Its
    # README names the Stable guide from the start; until that release, check the Next guide.
    if item.channel == "cargo" and route.startswith("/connectors/") and item.name not in release["binaries"]:
        route = "/next" + route
    metadata = metadata_gaps(item, url)
    if item.url != entry["url"]:
        metadata.append(f"expected distribution URL {item.url}")
    links, gap = readme_gap(item, url)
    outbound = []
    if notes := release_notes_gap(item, entry, url):
        outbound.append(notes)
    if gap:
        outbound.append(gap)
    page = dist / route[1:] / "index.html"
    guide = Guide(page.read_text()) if page.is_file() else Guide("")
    if guide.canonical != [SITE + route]:
        outbound.append(f"missing guide or wrong canonical at {route}")
    adoption = []
    task = entry["task"]
    if len(task.split()) < 3 or (task, url) not in links:
        adoption.append(f"give readers this first step: {task}")
    if target not in guide.links:
        adoption.append(f"add a return link from {route} to {target}")
    return {
        "name": item.name,
        "channel": item.channel,
        "path": str(item.path.relative_to(ROOT)),
        "guide": url,
        "listing": target,
        "metadataGaps": metadata,
        "guideGaps": outbound,
        "adoptionGaps": adoption,
    }


def subjects():
    items = list(inventory())
    entries = json.loads((ROOT / "npm/site/src/data/distribution.json").read_text())
    names = {item.name for item in items}
    if len(names) != len(items) or names != entries.keys():
        raise ValueError(
            "duplicate or mismatched public distributions in npm/site/src/data/distribution.json: "
            f"missing {sorted(names - entries.keys())}, stale {sorted(entries.keys() - names)}"
        )
    return items, entries


if __name__ == "__main__":
    if sys.argv[1:] == ["--checkout"]:
        try:
            items, entries = subjects()
        except ValueError as error:
            sys.exit(str(error))
        found = [f"{item.name}: {gap}" for item in items for gap in checkout_gaps(item, entries[item.name])]
        sys.exit("\n".join(found) or None)
    items, entries = subjects()
    release = json.loads((DIST / "docs-release.json").read_text())
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    for item in items:
        print(
            json.dumps(
                {
                    "type": "record",
                    "kind": "artifact",
                    "externalId": "artifact:" + item.name,
                    "data": measure(item, entries[item.name], DIST, release, revision),
                }
            )
        )
