"""Move a reviewed repository publication to a different producer at parity."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil

import yaml
from federate import encode, external_path, publish as snapshot, subject


def export(workspace, repository, dest, owner):
    """Copy one trusted, generated leaf. Leave the parent's inputs untouched."""
    if not re.fullmatch(r"group:[a-z0-9][a-z0-9._-]*", owner):
        raise ValueError("Expected a repository owner group")
    artifact = workspace/external_path(repository)
    if not artifact.resolve().is_relative_to((workspace/"repositories").resolve()):
        raise ValueError("Export from the original external workspace")
    label = subject(json.loads(artifact.read_bytes()))
    folder = artifact.parent
    portal = yaml.safe_load((folder/"seikika.yaml").read_bytes())
    if portal["portal"]["title"] != repository:
        raise ValueError("Wrong repository")
    dest.mkdir()
    for item in portal["include"]:
        name = Path(item["package"]).name
        if not re.fullmatch("[a-z][a-z0-9-]*", name) or item["package"] != "../../packages/"+name:
            raise ValueError("Expected a vendored package")
        item["package"] = "packages/"+name
        shutil.copytree(workspace/item["package"], dest/item["package"])
    portal["portal"].update(name="maintained-"+label, owner=owner)
    for name in ("repository.json", "language.json"):
        shutil.copyfile(folder/name, dest/name)
    (dest/"seikika.yaml").write_text(yaml.safe_dump(portal, sort_keys=False))


def publish(folder, dest):
    """Run only in the producer's trusted checkout. The parent consumes data."""
    report = snapshot(folder)
    if report["portalName"] != "maintained-"+subject(report):
        raise ValueError("Expected a repository publication")
    raw = encode(report)
    path = dest/(sha256(raw).hexdigest()+".json")
    with path.open("xb") as target:
        target.write(raw)
    return path


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    modes = cli.add_subparsers(dest="mode", required=True)
    take = modes.add_parser("export")
    take.add_argument("workspace", type=Path)
    take.add_argument("repository")
    take.add_argument("dest", type=Path)
    take.add_argument("--owner", required=True)
    send = modes.add_parser("publish")
    send.add_argument("folder", type=Path)
    send.add_argument("dest", type=Path)
    args = cli.parse_args()
    if args.mode == "export":
        export(args.workspace, args.repository, args.dest, args.owner)
    else:
        print(publish(args.folder, args.dest))
