"""Choose the corpus and split it: at most three templates from a repository, whole repositories to a half.

Both choices are hashes, so nobody picks. The held half stays unread until the runner is frozen.
Usage: python3 -I freeze.py DATA_DIR LIST.tsv
"""

import collections
import hashlib
import json
import pathlib
import sys


def order(template):
    return hashlib.sha256(("seikika-templates-1" + template["h"]).encode()).hexdigest()


def main():
    data = pathlib.Path(sys.argv[1])
    by_repo = collections.defaultdict(list)
    for template in json.loads((data / "templates.json").read_text()):
        spec = template["t"].get("spec")
        if isinstance(spec, dict) and isinstance(spec.get("steps"), list) and spec["steps"]:
            by_repo[template["repo"]].append(template)
    corpus = []
    for repo in sorted(by_repo):
        half = "held" if hashlib.sha256(("half-1" + repo).encode()).digest()[0] & 1 else "dev"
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
