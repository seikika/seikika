"""Read only regular text files from pinned source archives. Never run upstream code."""
import concurrent.futures
import hashlib
import json
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent


def fetch(row):
    name, sha = row["repo"], row["sha"]
    folder = Path(sys.argv[1]).resolve() / name
    folder.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=folder.parent) as tmp:
        archive = Path(tmp) / "source.tar.gz"
        source = Path(tmp) / "files"
        source.mkdir()
        subprocess.run(["curl", "-fsSL", "--max-time", "180", "--retry", "2",
                        f"https://codeload.github.com/{name}/tar.gz/{sha}", "-o", archive],
                       check=True)
        with tarfile.open(archive, "r|gz") as bundle:
            for member in bundle:
                path = Path(member.name)
                if not member.isfile() or member.size > 1048576:
                    continue
                if path.is_absolute() or ".." in path.parts or len(path.parts) < 2:
                    raise ValueError(path)
                data = bundle.extractfile(member).read()
                if b"\0" in data:
                    continue
                target = source.joinpath(*path.parts[1:])
                target.parent.mkdir(exist_ok=True, parents=True)
                target.write_bytes(data)
        digest = hashlib.sha256()
        for path in sorted(p for p in source.rglob("*") if p.is_file()):
            digest.update(path.relative_to(source).as_posix().encode() + b"\0")
            digest.update(hashlib.sha256(path.read_bytes()).digest())
        source.rename(folder)
        print(name, digest.hexdigest(), flush=True)


if __name__ == "__main__":
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        list(pool.map(fetch, json.loads((HERE / "sample.json").read_text())))
