"""Project local inventories. No scanners, credentials or network calls on replay."""

from collections import defaultdict
import hashlib
import json
import os
from pathlib import Path
import time

PROVIDER = "software"
OPTIONS = ("format", "source")
KINDS = ("components", "links")
RESOURCES = ("components",)
AI = {
    "USES_MODEL": "usesModel",
    "USES_TOOL": "usesTool",
    "EXPOSES_TOOL": "exposesTool",
    "CUSTOM": "custom",
}


def check(ok):
    if not ok:
        raise ValueError("incomplete or inconsistent software inventory")


def text(value):
    check(isinstance(value, str) and value.strip() and value.isprintable())
    return value


def extra_kinds(target):
    opts = target["options"]
    check(opts["format"] in ("syft", "trivy", "aibom"))
    text(opts["source"])
    return ()


def project(doc, format, source):
    """Resolve scanner-local IDs before publishing. Reject ambiguous or missing endpoints."""
    nodes = {}
    links = []

    def node(ident, uid, title):
        check(text(ident) not in nodes)
        nodes[ident] = dict(uid=text(uid), title=text(title))

    if format == "syft":
        check(doc["descriptor"]["name"] == "syft" and doc["source"]["name"] == source)
        for row in doc["artifacts"]:
            node(row["id"], row["purl"], row["name"])
        for edge in doc["artifactRelationships"]:
            if edge["type"] == "dependency-of":
                links.append((edge["child"], "dependencies", edge["parent"]))
    elif format == "trivy":
        check(
            doc["SchemaVersion"] == 2
            and doc["ArtifactName"] == source
            and len(doc["Results"]) == 1
        )
        for row in doc["Results"][0]["Packages"]:
            node(row["ID"], row["Identifier"]["PURL"], row["Name"])
            for dep in row.get("DependsOn", []):
                links.append((row["ID"], "dependencies", dep))
    elif format == "aibom":
        sources = doc["aibom_analysis"]["sources"]
        check(list(sources) == [source])
        item = sources[source]
        for group in item["components"].values():
            for row in group:
                node(row["instance_id"], row["instance_id"], row["name"])
        for rel in item["relationships"]:
            links.append(
                (
                    rel["source_instance_id"],
                    AI[rel["relationship_type"]],
                    rel["target_instance_id"],
                )
            )
    else:
        raise ValueError("unknown software format")
    pairs = [[nodes[a]["uid"], kind, nodes[b]["uid"]] for a, kind, b in links]
    return dict(
        format=format, source=source, components=list(nodes.values()), links=pairs
    )


def unique(pairs):
    obj = dict(pairs)
    check(len(obj) == len(pairs))
    return obj


def fetch(run, scope, format, source):
    path = Path(os.environ["SEIKIKA_SOFTWARE_DIR"]) / (scope + ".json")
    check(path.is_absolute() and path.is_file() and not path.is_symlink())
    with path.open("rb") as stream:
        stat = os.fstat(stream.fileno())
        check(stat.st_size <= 64 * 1024 * 1024)
        data = stream.read(stat.st_size + 1)
        after = os.fstat(stream.fileno())
        check(
            len(data) == stat.st_size
            and stat.st_mtime_ns == after.st_mtime_ns
            and stat.st_size == after.st_size
        )
    doc = json.loads(data, object_pairs_hook=unique)
    return dict(
        project(doc, format, source),
        generated=stat.st_mtime,
        sha256=hashlib.sha256(data).hexdigest(),
    )


def counts(raw, format, source):
    check(raw["format"] == format and raw["source"] == source)
    check(0 <= time.time() - raw["generated"] <= 900)
    check(
        len(raw["sha256"]) == 64 and all(c in "0123456789abcdef" for c in raw["sha256"])
    )
    check(raw["components"])
    return {kind: len(raw[kind]) for kind in KINDS}


def normalize(scope, raw, owners):
    def ident(uid):
        return "software-item:" + scope + "/" + hashlib.sha256(uid.encode()).hexdigest()

    nodes = {text(row["uid"]): text(row["title"]) for row in raw["components"]}
    check(len(nodes) == len(raw["components"]))
    ai = raw["format"] == "aibom"
    edges = defaultdict(lambda: defaultdict(set))
    for a, kind, b in raw["links"]:
        check(
            a in nodes
            and b in nodes
            and (kind in AI.values() if ai else kind == "dependencies")
        )
        check(b not in edges[a][kind])
        edges[a][kind].add(b)
    for uid, name in sorted(nodes.items()):
        check(ai or uid.startswith("pkg:"))
        yield "component", uid, name, "local"
        links = {
            k: sorted(ident(t) for t in edges[uid][k])
            for k in ["dependencies", *AI.values()]
        }
        data = dict(
            id=ident(uid),
            format=raw["format"],
            title=name,
            nativeId=uid,
            expected=len(links["dependencies"]),
            resource=f"cloud-resource:software/{scope}/component/{uid}",
            **links,
        )
        yield dict(
            type="record", kind="software-item", externalId=data["id"], data=data
        )
