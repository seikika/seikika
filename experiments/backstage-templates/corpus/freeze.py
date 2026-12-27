"""Choose the corpus and split it: at most three templates from a repository, whole repositories to a half.

Both choices are hashes, so nobody picks. The held half stays unread until the runner is frozen.
With --fresh, no template or repository of an earlier list counts, and all of the rest is held.
Usage: python3 -I freeze.py DATA_DIR LIST.tsv [--fresh EARLIER.tsv]
"""

import collections
import hashlib
import json
import pathlib
import sys


def order(template):
    return hashlib.sha256(("seikika-templates-1" + template["h"]).encode()).hexdigest()


def used(path):
    """The repositories, in lower case, and the hashes of the templates in an earlier list."""
    lines = [line.split("\t") for line in pathlib.Path(path).read_text().splitlines()[1:]]
    return {line[2].lower() for line in lines}, {line[6] for line in lines}


def main():
    data = pathlib.Path(sys.argv[1])
    fresh = sys.argv[3:4] == ["--fresh"]
    repos, hashes = used(sys.argv[4]) if fresh else (set(), set())
    by_repo = collections.defaultdict(list)
    for template in json.loads((data / "templates.json").read_text()):
        if template["repo"].lower() in repos or template["h"] in hashes:
            continue
        spec = template["t"].get("spec")
        if isinstance(spec, dict) and isinstance(spec.get("steps"), list) and spec["steps"]:
            by_repo[template["repo"]].append(template)
    corpus = []
    for repo in sorted(by_repo):
        half = "held" if fresh or hashlib.sha256(("half-1" + repo).encode()).digest()[0] & 1 else "dev"
        for template in sorted(by_repo[repo], key=order)[:3]:
            identity = hashlib.sha1((repo + template["path"] + str(template["doc"])).encode()).hexdigest()[:12]
            corpus.append({"id": identity, "half": half, **template})
    (data / "corpus.json").write_text(json.dumps(corpus))
    columns = ["id", "half", "repo", "ref", "path", "doc", "h"]
    lines = ["\t".join(columns)] + ["\t".join(str(t[c]) for c in columns) for t in corpus]
    pathlib.Path(sys.argv[2]).write_text("\n".join(lines) + "\n")
    print(len(by_repo), "repositories", len(corpus), "templates", dict(collections.Counter(t["half"] for t in corpus)))


if __name__ == "__main__":
    main()
